//! Integração com o shell do Windows: ícones, abertura de atalhos e área de trabalho.

use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR},
    Win32::{
        Foundation::SIZE,
        System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW},
        Graphics::Gdi::{
            DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, IServiceProvider, CLSCTX_ALL,
                COINIT_APARTMENTTHREADED,
            },
            Variant::VARIANT,
        },
        UI::{
            Shell::{
                IFolderView2, IShellBrowser, IShellItemImageFactory, IShellWindows,
                SHCreateItemFromParsingName, SID_STopLevelBrowser, ShellExecuteExW, ShellWindows,
                CSIDL_DESKTOP, FWF_NOICONS, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SIIGBF_ICONONLY,
                SWC_DESKTOP, SWFO_NEEDDISPATCH,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

type Result<T> = std::result::Result<T, String>;

/// Executa `f` numa thread própria com COM em modo apartment, exigido pelo shell.
pub fn with_com<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(|e| e.to_string())?;
        let result = f();
        unsafe { CoUninitialize() };
        result
    })
    .join()
    .map_err(|_| "falha interna ao falar com o Windows".to_string())?
}

pub fn icon_data_url(path: &Path) -> Result<String> {
    let path = HSTRING::from(path);
    with_com(move || {
        let bitmap = unsafe {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&path, None).map_err(|e| e.to_string())?;
            factory
                .GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY)
                .map_err(|e| e.to_string())?
        };
        let png = bitmap_to_png(bitmap);
        let _ = unsafe { DeleteObject(bitmap.into()) };
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(png?)))
    })
}

fn bitmap_to_png(bitmap: HBITMAP) -> Result<Vec<u8>> {
    let mut info = BITMAP::default();
    let read = unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut info).cast()),
        )
    };
    if read == 0 {
        return Err("ícone inválido".into());
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // negativo: linhas de cima para baixo
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        lines
    };
    if lines == 0 {
        return Err("não foi possível ler o ícone".into());
    }
    bgra_to_rgba(&mut pixels);

    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&pixels).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// O Windows entrega BGRA com alfa pré-multiplicado; PNG espera RGBA comum.
fn bgra_to_rgba(pixels: &mut [u8]) {
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        let alpha = px[3] as u32;
        if alpha > 0 && alpha < 255 {
            for channel in &mut px[..3] {
                *channel = (*channel as u32 * 255 / alpha).min(255) as u8;
            }
        }
    }
}

pub fn open(path: &Path) -> Result<()> {
    let path = HSTRING::from(path);
    with_com(move || {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // A thread termina logo em seguida, então o shell precisa concluir antes.
            fMask: SEE_MASK_NOASYNC,
            lpVerb: w!("open"),
            lpFile: PCWSTR(path.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.to_string())
    })
}

fn desktop_view() -> windows::core::Result<IFolderView2> {
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut hwnd = 0;
        let desktop = windows.FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut hwnd,
            SWFO_NEEDDISPATCH,
        )?;
        let provider: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}

pub fn desktop_icons_visible() -> Result<bool> {
    with_com(|| {
        let flags = desktop_view()
            .and_then(|view| unsafe { view.GetCurrentFolderFlags() })
            .map_err(|e| e.to_string())?;
        Ok(flags & FWF_NOICONS.0 as u32 == 0)
    })
}

/// Só muda a exibição; nenhum arquivo da área de trabalho é tocado.
pub fn set_desktop_icons_visible(visible: bool) -> Result<()> {
    with_com(move || {
        let mask = FWF_NOICONS.0 as u32;
        let flags = if visible { 0 } else { mask };
        desktop_view()
            .and_then(|view| unsafe { view.SetCurrentFolderFlags(mask, flags) })
            .map_err(|e| e.to_string())?;
        // A mesma opção do menu Exibir do Windows, para continuar valendo depois de reiniciar.
        let hide = u32::from(!visible);
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"),
                w!("HideIcons"),
                REG_DWORD.0,
                Some((&raw const hide).cast()),
                size_of::<u32>() as u32,
            )
        }
        .ok()
        .map_err(|e| e.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_premultiplied_bgra() {
        let mut px = [10, 20, 30, 255, 0, 0, 64, 128, 0, 0, 0, 0];
        bgra_to_rgba(&mut px);
        assert_eq!(px, [30, 20, 10, 255, 127, 0, 0, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn extracts_icon_from_real_file() {
        let url = icon_data_url(Path::new(r"C:\Windows\explorer.exe")).unwrap();
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
    }

    /// Apenas lê o estado atual, sem alterar a área de trabalho.
    #[test]
    fn reads_desktop_state() {
        desktop_icons_visible().unwrap();
    }
}
