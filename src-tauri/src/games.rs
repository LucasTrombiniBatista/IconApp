//! Jogos instalados e tempo de jogo, lidos dos arquivos da Steam e da Epic.
//! Nada é alterado nas lojas e nada sai do computador.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::installed::{Stores, steam_libraries};

/// Identifica um jogo, não importa de onde veio o atalho.
#[derive(Clone, PartialEq, Debug)]
pub enum Game {
    Steam(u32),
    Epic(String),
}

impl Game {
    pub fn from_url(url: &str) -> Option<Self> {
        let lower = url.trim().to_lowercase();
        if let Some(rest) = lower.strip_prefix("steam://rungameid/") {
            let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
            // Ids maiores que 32 bits são atalhos de fora da loja.
            return id.parse().ok().map(Self::Steam);
        }
        let rest = lower.strip_prefix("com.epicgames.launcher://apps/")?;
        let app = rest.split(['?', '/']).next()?.rsplit("%3a").next()?;
        (!app.is_empty()).then(|| Self::Epic(app.into()))
    }

    /// O jogo que um atalho `.url` abre.
    pub fn from_shortcut(path: &Path) -> Option<Self> {
        if !path.extension()?.eq_ignore_ascii_case("url") {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let url = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("URL="))?;
        Self::from_url(url)
    }
}

pub struct Found {
    pub game: Game,
    pub name: String,
    url: String,
    icon: Option<PathBuf>,
}

impl Found {
    /// Cria um atalho igual ao que a loja criaria.
    pub fn write_shortcut(&self, dir: &Path) -> std::io::Result<PathBuf> {
        let file = match &self.game {
            Game::Steam(id) => format!("steam-{id}.url"),
            Game::Epic(app) => format!("epic-{app}.url"),
        };
        let mut text = format!("[InternetShortcut]\r\nURL={}\r\n", self.url);
        // O Windows lê este arquivo como texto simples, sem acentos.
        let icon = self.icon.as_ref().map(|path| path.to_string_lossy());
        if let Some(icon) = icon.filter(|i| i.is_ascii() && !i.contains(['\r', '\n'])) {
            text.push_str(&format!("IconFile={icon}\r\nIconIndex=0\r\n"));
        }
        fs::create_dir_all(dir)?;
        let path = dir.join(file);
        fs::write(&path, text)?;
        Ok(path)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Played {
    pub minutes: u32,
    /// Em milissegundos, como no resto do app.
    pub last: u64,
}

pub fn find() -> Vec<Found> {
    let stores = Stores::from_system();
    let mut found = stores.steam.as_deref().map(steam_games).unwrap_or_default();
    found.extend(epic_games(&stores.epic));
    found.sort_by_key(|game| game.name.to_lowercase());
    found
}

/// Tempo de jogo por id da Steam, do perfil usado por último neste computador.
pub fn playtime() -> HashMap<u32, Played> {
    let steam = Stores::from_system().steam;
    steam.and_then(|dir| steam_playtime(&dir)).unwrap_or_default()
}

/// Percorre o formato de texto da Steam: `"chave" "valor"` e `"chave" { ... }`.
/// As chaves chegam em minúsculas, porque a Steam varia entre versões.
fn read_vdf(text: &str, mut each: impl FnMut(&[String], &str, &str)) {
    let mut path: Vec<String> = Vec::new();
    let mut key: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => word.extend(chars.next()),
                        _ => word.push(c),
                    }
                }
                match key.take() {
                    Some(key) => each(&path, &key, &word),
                    None => key = Some(word.to_lowercase()),
                }
            }
            '{' => path.push(key.take().unwrap_or_default()),
            '}' => {
                path.pop();
                key = None;
            }
            _ => {}
        }
    }
}

fn steam_games(steam: &Path) -> Vec<Found> {
    const FULLY_INSTALLED: u32 = 4;
    let mut games = Vec::new();
    for library in steam_libraries(steam).unwrap_or_default() {
        let Ok(entries) = fs::read_dir(library.join("steamapps")) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_lowercase();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let (mut id, mut name, mut state) = (None, String::new(), 0);
            read_vdf(&text, |path, key, value| match key {
                _ if path.len() != 1 => {}
                "appid" => id = value.parse::<u32>().ok(),
                "name" => name = value.trim().into(),
                "stateflags" => state = value.parse().unwrap_or(0),
                _ => {}
            });
            let Some(id) = id else { continue };
            if state & FULLY_INSTALLED != 0 && !name.is_empty() && !is_steam_tool(&name) {
                games.push((id, name));
            }
        }
    }
    games.sort();
    games.dedup_by_key(|(id, _)| *id);
    let info = fs::read(steam.join(r"appcache\appinfo.vdf")).unwrap_or_default();
    games
        .into_iter()
        .map(|(id, name)| {
            let icon = client_icon(&info, id)
                .map(|hash| steam.join(format!(r"steam\games\{hash}.ico")))
                .filter(|path| path.is_file());
            Found {
                game: Game::Steam(id),
                name,
                url: format!("steam://rungameid/{id}"),
                icon: Some(icon.unwrap_or_else(|| steam.join("steam.exe"))),
            }
        })
        .collect()
}

/// Componentes que a Steam instala junto com os jogos.
fn is_steam_tool(name: &str) -> bool {
    ["Steamworks Common", "Steam Linux Runtime", "Proton "]
        .iter()
        .any(|tool| name.starts_with(tool))
}

/// O nome do ícone fica em `appinfo.vdf`, um arquivo binário. Só a versão atual é lida;
/// em outra, o jogo aparece com o ícone da Steam.
fn client_icon(info: &[u8], id: u32) -> Option<String> {
    let int = |at: usize| Some(u32::from_le_bytes(info.get(at..at + 4)?.try_into().ok()?));
    if int(0)? != 0x0756_4429 {
        return None;
    }
    let table = u64::from_le_bytes(info.get(8..16)?.try_into().ok()?);
    let table = usize::try_from(table).ok()?;
    let key = info
        .get(table.checked_add(4)?..)?
        .split(|b| *b == 0)
        .position(|word| word == b"clienticon")?;
    let key = u32::try_from(key).ok()?.to_le_bytes();

    let mut at = 16;
    while at < table {
        let (app, size) = (int(at)?, int(at + 4)? as usize);
        let section = info.get(at + 8..(at + 8).checked_add(size)?)?;
        if app == id {
            // Tipo 1 (texto), número da chave e o valor até o zero.
            let wanted = [1, key[0], key[1], key[2], key[3]];
            let start = section.windows(5).position(|w| w == wanted)? + 5;
            let value = section[start..].split(|b| *b == 0).next()?;
            let valid = value.len() == 40 && value.iter().all(u8::is_ascii_hexdigit);
            return valid.then(|| String::from_utf8_lossy(value).into());
        }
        if app == 0 {
            break;
        }
        at += 8 + size;
    }
    None
}

/// O arquivo de contas da Steam não é lido: o perfil certo é o usado por último,
/// cuja configuração a Steam grava ao fechar.
fn steam_playtime(steam: &Path) -> Option<HashMap<u32, Played>> {
    let profiles = fs::read_dir(steam.join("userdata")).ok()?;
    let config = profiles
        .flatten()
        .map(|profile| profile.path().join(r"config\localconfig.vdf"))
        .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file)))
        .max_by_key(|(modified, _)| *modified)?
        .1;
    let config = fs::read(config).ok()?;

    let mut played: HashMap<u32, Played> = HashMap::new();
    read_vdf(&String::from_utf8_lossy(&config), |path, key, value| {
        let [.., steam, apps, id] = path else { return };
        if steam != "steam" || apps != "apps" {
            return;
        }
        let Ok(id) = id.parse() else { return };
        let number = value.parse::<u64>().unwrap_or(0);
        match key {
            "playtime" => {
                played.entry(id).or_default().minutes = number.min(u32::MAX.into()) as u32;
            }
            "lastplayed" => played.entry(id).or_default().last = number.saturating_mul(1000),
            _ => {}
        }
    });
    Some(played)
}

fn epic_games(manifests: &Path) -> Vec<Found> {
    let Ok(entries) = fs::read_dir(manifests) else {
        return Vec::new();
    };
    let items = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "item"));
    items
        .filter_map(|path| {
            let item: serde_json::Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            let text = |key: &str| item[key].as_str().unwrap_or_default();
            let (app, main) = (text("AppName"), text("MainGameAppName"));
            // Conteúdo extra e plugins têm manifesto próprio; só o jogo interessa.
            let game = item["AppCategories"]
                .as_array()
                .is_some_and(|list| list.iter().any(|c| c == "games"));
            let extra = !main.is_empty() && main != app;
            if !game || extra || item["bIsIncompleteInstall"] == true {
                return None;
            }
            let parts = [text("CatalogNamespace"), text("CatalogItemId"), app];
            let safe = |part: &&str| {
                !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            };
            let name = text("DisplayName").trim();
            if !parts.iter().all(safe) || name.is_empty() {
                return None;
            }
            let exe = Path::new(text("InstallLocation")).join(text("LaunchExecutable"));
            Some(Found {
                game: Game::Epic(app.to_lowercase()),
                name: name.into(),
                url: format!(
                    "com.epicgames.launcher://apps/{}?action=launch&silent=true",
                    parts.join("%3A")
                ),
                icon: Some(exe),
            })
        })
        .collect()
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
        fn file(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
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

    fn app_info(id: u32, hash: &str) -> Vec<u8> {
        let mut section = vec![7; 60];
        section.extend([1, 1, 0, 0, 0]);
        section.extend(hash.as_bytes());
        section.push(0);
        let mut info = 0x0756_4429u32.to_le_bytes().to_vec();
        info.extend(1u32.to_le_bytes());
        let table = 16 + 8 + 3 + 8 + section.len() + 4;
        info.extend((table as u64).to_le_bytes());
        for (id, section) in [(9, vec![1, 1, 0]), (id, section)] {
            info.extend(id.to_le_bytes());
            info.extend((section.len() as u32).to_le_bytes());
            info.extend(section);
        }
        info.extend(0u32.to_le_bytes());
        info.extend(2u32.to_le_bytes());
        info.extend(b"name\0clienticon\0");
        info
    }

    #[test]
    fn finds_installed_steam_games() {
        let temp = Temp::new("jogos-steam");
        let manifest = |id: u32, name: &str, state: u32| {
            let text = format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"UserConfig\"\n\t{{\n\t\t\"name\"\t\t\"outro\"\n\t}}\n}}"
            );
            temp.file(&format!(r"steamapps\appmanifest_{id}.acf"), text);
        };
        let path = temp.0.display().to_string().replace('\\', r"\\");
        temp.file(
            r"steamapps\libraryfolders.vdf",
            format!("\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\" \"{path}\"\n}}\n}}"),
        );
        manifest(570, r#"Jogo \"Um\": Edição"#, 4);
        manifest(571, "Baixando", 1026);
        manifest(572, "Atualizando", 6);
        manifest(228980, "Steamworks Common Redistributables", 4);
        let hash = "0123456789abcdef0123456789abcdef01234567";
        temp.file(r"appcache\appinfo.vdf", app_info(570, hash));
        let icon = temp.file(&format!(r"steam\games\{hash}.ico"), "x");

        let games = steam_games(&temp.0);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, [r#"Jogo "Um": Edição"#, "Atualizando"]);
        assert_eq!(games[0].icon.as_ref(), Some(&icon));
        assert_eq!(games[1].icon, Some(temp.0.join("steam.exe")));

        let shortcut = games[0].write_shortcut(&temp.0.join("achados")).unwrap();
        assert_eq!(Game::from_shortcut(&shortcut), Some(Game::Steam(570)));
    }

    #[test]
    fn broken_app_info_is_ignored() {
        let good = app_info(570, "0123456789abcdef0123456789abcdef01234567");
        assert!(client_icon(&good, 570).is_some());
        assert!(client_icon(&good, 571).is_none());
        for size in 0..good.len() {
            let _ = client_icon(&good[..size], 570);
        }
        let mut huge = good.clone();
        huge[8..16].fill(0xff);
        assert!(client_icon(&huge, 570).is_none());
    }

    #[test]
    fn playtime_comes_from_the_last_profile() {
        let temp = Temp::new("tempo");
        let config = |key: &str, minutes: u32| {
            format!(
                "\"UserLocalConfigStore\"\n{{\n\"Software\"\n{{\n\"Valve\"\n{{\n\"Steam\"\n{{\n\"apps\"\n{{\n\"570\"\n{{\n\"LastPlayed\" \"1700000000\"\n\"{key}\" \"{minutes}\"\n\"cloud\"\n{{\n\"playtime\" \"9\"\n}}\n}}\n}}\n}}\n}}\n}}\n}}"
            )
        };
        let old = temp.file(r"userdata\1\config\localconfig.vdf", config("Playtime", 5));
        temp.file(r"userdata\2\config\localconfig.vdf", config("playtime", 90));
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        fs::File::options().write(true).open(old).unwrap().set_modified(past).unwrap();
        let played = steam_playtime(&temp.0).unwrap();
        let expected = Played { minutes: 90, last: 1_700_000_000_000 };
        assert_eq!(played, HashMap::from([(570, expected)]));
        assert!(steam_playtime(&temp.0.join("nada")).is_none());
    }

    #[test]
    fn finds_epic_games_without_extras() {
        let temp = Temp::new("jogos-epic");
        let item = |file: &str, app: &str, main: &str, category: &str, incomplete: bool| {
            temp.file(
                file,
                format!(
                    r#"{{"DisplayName":"Jogo {app}","AppName":"{app}","MainGameAppName":"{main}","CatalogNamespace":"ns","CatalogItemId":"id","AppCategories":["public","{category}"],"InstallLocation":"D:\\Jogos","LaunchExecutable":"a.exe","bIsIncompleteInstall":{incomplete}}}"#
                ),
            );
        };
        item("1.item", "Fortnite", "Fortnite", "games", false);
        item("2.item", "Extra", "Fortnite", "games", false);
        item("3.item", "Editor", "", "engines", false);
        item("4.item", "Metade", "", "games", true);
        item("5.item", "a/../b", "", "games", false);
        temp.file("6.item", "{ quebrado");
        let games = epic_games(&temp.0);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Jogo Fortnite");
        assert_eq!(Game::from_url(&games[0].url), Some(Game::Epic("fortnite".into())));
    }

    #[test]
    fn recognizes_store_links() {
        assert_eq!(Game::from_url("steam://rungameid/570"), Some(Game::Steam(570)));
        assert_eq!(Game::from_url("steam://rungameid/13900000000000000000"), None);
        assert_eq!(Game::from_url("https://exemplo.com"), None);
    }
}
