//! Descobre se o que um atalho abre ainda está no computador.
//! Na dúvida (disco desconectado, loja desconhecida, erro de leitura), considera instalado.

use std::{
    fs,
    path::{Path, PathBuf},
};

use windows::{
    core::{w, Interface, HSTRING},
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::{
            Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
};

use crate::{games::Game, shell::with_com};

/// Diz, para cada caminho, se o programa sumiu.
pub fn gone(targets: Vec<PathBuf>) -> Result<Vec<bool>, String> {
    with_com(move || {
        let stores = Stores::from_system();
        Ok(targets.iter().map(|path| is_gone(path, &stores)).collect())
    })
}

pub struct Stores {
    /// Pasta da Steam, quando instalada.
    pub steam: Option<PathBuf>,
    pub epic: PathBuf,
    riot: PathBuf,
}

impl Stores {
    pub fn from_system() -> Self {
        let data = std::env::var_os("ProgramData")
            .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
        Self {
            steam: steam_dir(),
            epic: data.join(r"Epic\EpicGamesLauncher\Data\Manifests"),
            riot: data.join(r"Riot Games\Metadata"),
        }
    }
}

fn is_gone(path: &Path, stores: &Stores) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "url" => Game::from_shortcut(path).is_some_and(|game| game_gone(&game, stores)),
        "lnk" => read_link(path).is_ok_and(|(target, arguments)| {
            file_gone(&target) || riot_gone(&arguments, &stores.riot)
        }),
        _ => file_gone(path),
    }
}

fn game_gone(game: &Game, stores: &Stores) -> bool {
    match game {
        Game::Steam(id) => stores
            .steam
            .as_deref()
            .is_some_and(|dir| steam_gone(&id.to_string(), dir)),
        Game::Epic(app) => epic_gone(app, &stores.epic),
    }
}

/// Só é verdade quando o disco está presente e o Windows confirma que o arquivo não existe.
fn file_gone(path: &Path) -> bool {
    let Some(root) = path.ancestors().last() else {
        return false;
    };
    // Pastas de rede podem só estar fora do ar.
    let local = path.is_absolute() && !path.to_string_lossy().starts_with(r"\\");
    local && root.is_dir() && matches!(path.try_exists(), Ok(false))
}

fn read_link(path: &Path) -> Result<(PathBuf, String), String> {
    let read = || unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(path), STGM_READ)?;
        let (mut target, mut arguments) = ([0u16; 1024], [0u16; 1024]);
        link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
        link.GetArguments(&mut arguments)?;
        windows::core::Result::Ok((text(&target).into(), text(&arguments)))
    };
    read().map_err(|e| e.to_string())
}

fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn steam_dir() -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Valve\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| text(&buffer).into())
}

/// As pastas de jogos da Steam, inclusive em outros discos.
pub fn steam_libraries(steam: &Path) -> Option<Vec<PathBuf>> {
    let list = fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")).ok()?;
    let mut libraries = vec![steam.to_path_buf()];
    libraries.extend(list.lines().filter_map(|line| {
        let value = line.trim().strip_prefix("\"path\"")?.trim().trim_matches('"');
        Some(PathBuf::from(value.replace(r"\\", r"\")))
    }));
    Some(libraries)
}

/// A Steam mantém um `appmanifest_<id>.acf` por jogo instalado, em cada biblioteca.
fn steam_gone(id: &str, steam: &Path) -> bool {
    steam_libraries(steam).is_some_and(|libraries| {
        libraries.iter().all(|library| {
            let apps = library.join("steamapps");
            apps.is_dir()
                && matches!(
                    apps.join(format!("appmanifest_{id}.acf")).try_exists(),
                    Ok(false)
                )
        })
    })
}

/// A Epic mantém um arquivo `.item` (JSON) por jogo instalado.
fn epic_gone(app: &str, manifests: &Path) -> bool {
    let Ok(entries) = fs::read_dir(manifests) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else { return false };
        if entry.path().extension().is_none_or(|ext| ext != "item") {
            continue;
        }
        let manifest = fs::read(entry.path())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        let Some(manifest) = manifest else {
            return false;
        };
        if manifest["AppName"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(app))
        {
            return false;
        }
    }
    true
}

/// Atalhos da Riot abrem o cliente, que continua lá depois que o jogo sai.
fn riot_gone(arguments: &str, metadata: &Path) -> bool {
    let value = |key: &str| {
        arguments
            .split_whitespace()
            .find_map(|part| part.strip_prefix(key))
            .map(|v| v.trim_matches('"'))
    };
    let Some(product) = value("--launch-product=") else {
        return false;
    };
    let name = format!("{product}.{}", value("--launch-patchline=").unwrap_or("live"));
    let file = metadata
        .join(&name)
        .join(format!("{name}.product_settings.yaml"));
    let Ok(settings) = fs::read_to_string(&file) else {
        return metadata.is_dir() && matches!(file.try_exists(), Ok(false));
    };
    settings
        .lines()
        .find_map(|line| line.trim().strip_prefix("product_install_full_path:"))
        .is_some_and(|dir| file_gone(Path::new(&dir.trim().trim_matches('"').replace('/', r"\"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("iconapp-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn file(&self, name: &str, content: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn missing_drive() -> String {
        ('D'..='Z')
            .map(|letter| format!(r"{letter}:\"))
            .find(|root| !Path::new(root).is_dir())
            .unwrap()
    }

    #[test]
    fn file_is_gone_only_when_its_drive_is_present() {
        let temp = Temp::new("file");
        let exe = temp.file("jogo.exe", "x");
        assert!(!file_gone(&exe));
        fs::remove_file(&exe).unwrap();
        assert!(file_gone(&exe));
        assert!(!file_gone(Path::new(&missing_drive()).join("jogo.exe").as_path()));
        assert!(!file_gone(Path::new(r"\\servidor\pasta\jogo.exe")));
        assert!(!file_gone(Path::new("")));
    }

    #[test]
    fn steam_follows_manifests_of_every_library() {
        let temp = Temp::new("steam");
        let second = temp.0.join("segunda");
        let list = |extra: &str| {
            format!(
                "\"0\"\n{{\n\t\"path\"\t\t\"{}\"\n}}\n{extra}",
                second.display().to_string().replace('\\', r"\\")
            )
        };
        temp.file(r"steamapps\libraryfolders.vdf", &list(""));
        let manifest = temp.file(r"segunda\steamapps\appmanifest_570.acf", "x");
        assert!(!steam_gone("570", &temp.0));
        fs::remove_file(manifest).unwrap();
        assert!(steam_gone("570", &temp.0));

        let offline = missing_drive().replace('\\', r"\\");
        temp.file(
            r"steamapps\libraryfolders.vdf",
            &list(&format!("\t\"path\"\t\t\"{offline}SteamLibrary\"\n")),
        );
        assert!(!steam_gone("570", &temp.0), "biblioteca desconectada");
        assert!(!steam_gone("570", &temp.0.join("nada")), "sem lista");
    }

    #[test]
    fn epic_and_riot() {
        let temp = Temp::new("lojas");
        let stores = Stores {
            steam: None,
            epic: temp.0.join("epic"),
            riot: temp.0.join("riot"),
        };
        let url_gone =
            |url: &str, stores: &Stores| Game::from_url(url).is_some_and(|g| game_gone(&g, stores));
        let url = "com.epicgames.launcher://apps/abc%3Adef%3AFortnite?action=launch&silent=true";
        assert!(!url_gone(url, &stores), "Epic ausente");
        let item = temp.file(r"epic\1.item", r#"{"AppName":"Fortnite"}"#);
        assert!(!url_gone(url, &stores));
        fs::remove_file(item).unwrap();
        assert!(url_gone(url, &stores));
        assert!(!url_gone("steam://rungameid/570", &stores), "sem Steam");
        assert!(!url_gone("https://exemplo.com", &stores));

        let arguments = "--launch-product=lol --launch-patchline=live";
        assert!(!riot_gone(arguments, &stores.riot), "Riot ausente");
        let game = temp.file(r"lol\a.txt", "x");
        let dir = game.parent().unwrap();
        temp.file(
            r"riot\lol.live\lol.live.product_settings.yaml",
            &format!(
                "product_install_full_path: \"{}\"",
                dir.display().to_string().replace('\\', "/")
            ),
        );
        assert!(!riot_gone(arguments, &stores.riot));
        fs::remove_dir_all(dir).unwrap();
        assert!(riot_gone(arguments, &stores.riot));
        assert!(!riot_gone("", &stores.riot));
    }
}
