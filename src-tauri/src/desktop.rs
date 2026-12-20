//! Janela do app no Windows: posição e seletor de arquivos.

use std::{
    os::windows::fs::MetadataExt,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;
use windows::{
    core::{w, HRESULT, HSTRING},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND, RECT},
        Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN,
        System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FOLDERID_Desktop, FOLDERID_PublicDesktop, FileOpenDialog,
                FileSaveDialog, IFileOpenDialog, IFileSaveDialog,
                IShellItem, SHGetKnownFolderItem,
                FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
                FOS_NODEREFERENCELINKS, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
        },
    },
};

use crate::shell::with_com;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Left,
    #[default]
    Center,
    Right,
}

/// Onde a janela deve estar. `monitor` vazio é o principal.
struct Place {
    width: f64,
    height: f64,
    side: Side,
    monitor: Option<String>,
}

static PLACE: Mutex<Place> = Mutex::new(Place {
    width: 384.0,
    height: 78.0,
    side: Side::Center,
    monitor: None,
});

fn place() -> MutexGuard<'static, Place> {
    PLACE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn resize(window: &WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    let mut place = place();
    (place.width, place.height) = (width, height);
    apply(window, &place)
}

pub fn relocate(window: &WebviewWindow, side: Side, monitor: Option<String>) -> Result<(), String> {
    let mut place = place();
    (place.side, place.monitor) = (side, monitor);
    apply(window, &place)
}

/// Corrige a posição se o monitor, a resolução ou a barra de tarefas mudou.
pub fn settle(window: &WebviewWindow) -> Result<(), String> {
    apply(window, &place())
}

/// Encosta no topo da tela, mudando tamanho e posição de uma vez só.
fn apply(window: &WebviewWindow, place: &Place) -> Result<(), String> {
    let chosen = place.monitor.as_ref().and_then(|name| {
        let monitors = window.available_monitors().ok()?;
        monitors.into_iter().find(|m| m.name() == Some(name))
    });
    let monitor = match chosen {
        Some(monitor) => monitor,
        None => window
            .primary_monitor()
            .map_err(|e| e.to_string())?
            .ok_or("Nenhum monitor encontrado")?,
    };
    let (area, scale) = (monitor.work_area(), monitor.scale_factor());
    let w = ((place.width * scale).round() as i32).min(area.size.width as i32);
    let h = ((place.height * scale).round() as i32).min(area.size.height as i32);
    let free = area.size.width as i32 - w;
    let x = area.position.x
        + match place.side {
            Side::Left => 0,
            Side::Center => free / 2,
            Side::Right => free,
        };
    let y = area.position.y;
    let hwnd = HWND(window.hwnd().map_err(|e| e.to_string())?.0);
    let mut now = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut now) }.map_err(|e| e.to_string())?;
    if (now.left, now.top, now.right - now.left, now.bottom - now.top) == (x, y, w, h) {
        return Ok(());
    }
    unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) }
        .map_err(|e| e.to_string())
}

fn path_of(item: &IShellItem) -> windows::core::Result<PathBuf> {
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(PathBuf::from(path?))
    }
}

/// O que está na área de trabalho do usuário e na pública, sem os arquivos ocultos do Windows.
pub fn desktop_files() -> Result<Vec<PathBuf>, String> {
    let folders = with_com(|| {
        [FOLDERID_Desktop, FOLDERID_PublicDesktop]
            .iter()
            .map(|id| {
                unsafe { SHGetKnownFolderItem::<IShellItem>(id, KF_FLAG_DEFAULT, None) }
                    .and_then(|item| path_of(&item))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()
    })?;
    let mut files = Vec::new();
    for folder in folders {
        let entries = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
        files.extend(entries.flatten().filter_map(|entry| {
            let hidden = entry.metadata().ok()?.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0;
            (!hidden).then(|| entry.path())
        }));
    }
    files.sort_by_key(|path| path.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    Ok(files)
}

/// Abre uma janela do Windows para escolher arquivos. Cancelar devolve uma lista vazia.
fn ask(
    window: &WebviewWindow,
    pick: impl FnOnce(HWND) -> windows::core::Result<Vec<PathBuf>> + Send + 'static,
) -> Result<Vec<PathBuf>, String> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    with_com(move || match pick(HWND(owner as *mut _)) {
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(Vec::new()),
        other => other.map_err(|e| e.to_string()),
    })
}

/// Atalhos ou programas.
pub fn pick_files(window: &WebviewWindow) -> Result<Vec<PathBuf>, String> {
    ask(window, |owner| unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        // NODEREFERENCELINKS devolve o próprio atalho, com argumentos e ícone.
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_ALLOWMULTISELECT
                | FOS_FILEMUSTEXIST
                | FOS_FORCEFILESYSTEM
                | FOS_NODEREFERENCELINKS,
        )?;
        dialog.SetTitle(w!("Escolha atalhos ou programas"))?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Atalhos e programas"),
            pszSpec: w!("*.lnk;*.url;*.exe"),
        }])?;
        if let Ok(desktop) =
            SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
        {
            dialog.SetDefaultFolder(&desktop)?;
        }
        dialog.Show(Some(owner))?;
        let results = dialog.GetResults()?;
        (0..results.GetCount()?)
            .map(|index| path_of(&results.GetItemAt(index)?))
            .collect()
    })
}

const BACKUP_FILTER: COMDLG_FILTERSPEC = COMDLG_FILTERSPEC {
    pszName: w!("Cópia do IconApp"),
    pszSpec: w!("*.json"),
};

pub fn pick_backup(window: &WebviewWindow) -> Result<Option<PathBuf>, String> {
    let picked = ask(window, |owner| unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(w!("Escolha a cópia para restaurar"))?;
        dialog.SetFileTypes(&[BACKUP_FILTER])?;
        dialog.Show(Some(owner))?;
        Ok(vec![path_of(&dialog.GetResult()?)?])
    })?;
    Ok(picked.into_iter().next())
}

/// Onde salvar a cópia. O próprio Windows pergunta antes de trocar um arquivo existente.
pub fn place_backup(window: &WebviewWindow, name: &str) -> Result<Option<PathBuf>, String> {
    let name = HSTRING::from(name);
    let picked = ask(window, move |owner| unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(w!("Salvar cópia do IconApp"))?;
        dialog.SetFileTypes(&[BACKUP_FILTER])?;
        dialog.SetDefaultExtension(w!("json"))?;
        dialog.SetFileName(&name)?;
        dialog.Show(Some(owner))?;
        Ok(vec![path_of(&dialog.GetResult()?)?])
    })?;
    Ok(picked.into_iter().next())
}
