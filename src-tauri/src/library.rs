//! Apps cadastrados, contagem de uso e cores. Os atalhos originais nunca são alterados.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use crate::{desktop::Side, games::Game};

/// Categoria especial: mostra os apps marcados com estrela.
pub const FAVORITES: &str = "favoritos";
const DEFAULT_CATEGORIES: [(&str, &str); 6] = [
    ("estudos", "Estudos"),
    ("trabalho", "Trabalho"),
    ("jogos", "Jogos"),
    ("criacao", "Criação"),
    ("utilitarios", "Utilitários"),
    (FAVORITES, "Favoritos"),
];
const MAX_CATEGORIES: usize = 13;
const MAX_ON_PILL: usize = 5;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Aparece na pílula; as outras ficam só no painel.
    pub on_pill: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub category: String,
    /// O que é aberto: a cópia do atalho ou o próprio .exe.
    pub target: PathBuf,
    /// De onde veio, para avisar quando for repetido.
    pub source: PathBuf,
    #[serde(default)]
    pub opens: u32,
    #[serde(default)]
    pub last_opened: u64,
    /// Desinstalado: some da pílula, mas volta com a contagem se for reinstalado.
    #[serde(default)]
    pub gone: bool,
    #[serde(default)]
    pub favorite: bool,
    /// Pasta dentro da categoria.
    #[serde(default)]
    pub folder: Option<String>,
    /// Últimas aberturas, para o personagem saber o horário de cada app.
    #[serde(default)]
    pub history: Vec<u64>,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    MostUsed,
    Recent,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Data {
    items: Vec<Item>,
    categories: Vec<Category>,
    colors: BTreeMap<String, String>,
    sort: Sort,
    still: bool,
    pinned: bool,
    side: Side,
    monitor: Option<String>,
    /// Os ícones da área de trabalho foram escondidos por aqui.
    hid_icons: bool,
    /// Permissão para ler as horas jogadas no perfil da Steam.
    steam_hours: bool,
    /// Modo escolhido: estudar, trabalhar ou jogar.
    mode: Option<String>,
    /// Sugestões dispensadas, até quando.
    snoozed: BTreeMap<String, u64>,
    /// O personagem não sugere nada.
    quiet: bool,
    /// Serviço e modelo da conversa. A chave fica no cofre do Windows.
    ai_provider: Option<crate::ai::Provider>,
    ai_model: Option<String>,
    /// Servidores MCP que a conversa pode usar, com permissão.
    mcp: Vec<crate::mcp::Server>,
    /// Traduzir a tela: idioma de destino, quem traduz e o atalho.
    translation: Translation,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Translation {
    pub target: String,
    /// "offline" ou "ia".
    pub engine: String,
    /// Como o Windows entende: modificadores (MOD_*) e tecla virtual.
    pub modifiers: u32,
    pub key: u32,
    /// Texto do atalho para mostrar, como "Ctrl+Shift+T".
    pub label: String,
}

impl Default for Translation {
    fn default() -> Self {
        Self { target: "pt".into(), engine: "offline".into(), modifiers: 0x2 | 0x4, key: 0x54, label: "Ctrl+Shift+T".into() }
    }
}

const BACKUP_APP: &str = "iconapp";
const BACKUP_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Backup {
    app: String,
    version: u32,
    data: Data,
    /// Conteúdo dos atalhos copiados, em base64, pelo id do app.
    shortcuts: BTreeMap<String, String>,
}

/// Grava ao lado e troca no fim, para nunca deixar o arquivo pela metade.
fn write_whole(path: &Path, content: &[u8]) -> Result<(), String> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    fs::write(&temp, content)
        .and_then(|()| fs::rename(&temp, path))
        .map_err(|e| format!("Não consegui salvar: {e}"))
}

pub struct Library {
    dir: PathBuf,
    data: Data,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn check_source(path: &Path) -> Result<(), String> {
    if !matches!(extension(path).as_str(), "lnk" | "url" | "exe") {
        return Err("Só aceito atalhos e programas (.lnk, .url ou .exe)".into());
    }
    if !path.is_file() {
        return Err("Esse arquivo não existe mais".into());
    }
    Ok(())
}

/// Programas conhecidos. Vêm antes das lojas: Blender e OBS também são vendidos na Steam.
const KNOWN: [(&str, &[&str]); 4] = [
    (
        "criacao",
        &[
            "blender", "obs", "photoshop", "illustrator", "premiere", "lightroom", "figma", "gimp",
            "krita", "inkscape", "canva", "capcut", "davinci", "audacity", "aseprite", "unity",
            "unreal", "godot",
        ],
    ),
    (
        "trabalho",
        &[
            "word", "excel", "powerpoint", "outlook", "teams", "slack", "zoom", "onenote",
            "notion", "trello", "libreoffice",
        ],
    ),
    (
        "estudos",
        &["obsidian", "anki", "duolingo", "zotero", "kindle", "geogebra"],
    ),
    (
        "jogos",
        &["steam", "epic", "battle", "riot", "gog", "ubisoft", "minecraft", "roblox"],
    ),
];

pub fn known_category(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    let first = words.next()?;
    // "Microsoft Word" e "Adobe Photoshop": a marca não conta.
    let word = match first {
        "microsoft" | "adobe" | "autodesk" => words.next()?,
        _ => first,
    };
    KNOWN
        .iter()
        .find(|(_, words)| words.contains(&word))
        .map(|(category, _)| *category)
}

/// Palpite simples: nomes conhecidos primeiro, depois atalhos de lojas de jogos.
pub fn suggest_category(path: &Path) -> &'static str {
    const GAME_HINTS: [&str; 6] = [
        "steam://rungameid",
        "steamapps",
        "com.epicgames.launcher://apps",
        "epic games",
        "riot games",
        "gog galaxy",
    ];
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    if let Some(category) = known_category(&stem) {
        return category;
    }
    let mut text = path.to_string_lossy().to_lowercase();
    if extension(path) != "exe" {
        // O .lnk guarda caminhos em UTF-16; sem os zeros, dá para procurar como texto.
        let bytes: Vec<u8> = fs::read(path)
            .unwrap_or_default()
            .into_iter()
            .filter(|b| *b != 0)
            .collect();
        text.push_str(&String::from_utf8_lossy(&bytes).to_lowercase());
    }
    if GAME_HINTS.iter().any(|hint| text.contains(hint)) {
        "jogos"
    } else {
        "utilitarios"
    }
}

fn default_categories() -> Vec<Category> {
    DEFAULT_CATEGORIES
        .map(|(id, name)| Category {
            id: id.into(),
            name: name.into(),
            icon: id.into(),
            on_pill: id != FAVORITES,
        })
        .into()
}

fn check_colors(colors: &BTreeMap<String, String>) -> Result<(), String> {
    let valid = |value: &String| {
        value.len() == 7
            && value.starts_with('#')
            && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
    };
    if !colors.values().all(valid) {
        return Err("Cor inválida".into());
    }
    Ok(())
}

fn folder_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(30).collect();
    (!name.is_empty()).then_some(name)
}

impl Library {
    pub fn load(dir: PathBuf) -> Result<Self, String> {
        let file = dir.join("library.json");
        let data = match fs::read(&file) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(data) => data,
                Err(_) => {
                    // Guarda o arquivo ilegível em vez de gravar por cima dele.
                    let backup = dir.join(format!("library.ilegivel-{}.json", now_ms()));
                    fs::rename(&file, backup).map_err(|e| e.to_string())?;
                    Data::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e.to_string()),
        };
        let mut library = Self { dir, data };
        if library.data.categories.is_empty() {
            library.data.categories = default_categories();
        }
        library.rehome();
        Ok(library)
    }

    fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("Não consegui salvar: {e}"))?;
        let content = serde_json::to_vec_pretty(&self.data).map_err(|e| e.to_string())?;
        write_whole(&self.dir.join("library.json"), &content)
    }

    fn shortcuts(&self) -> PathBuf {
        self.dir.join("shortcuts")
    }

    pub fn items(&self) -> &[Item] {
        &self.data.items
    }

    pub fn categories(&self) -> &[Category] {
        &self.data.categories
    }

    /// Categorias que guardam apps, sem a de favoritos.
    fn is_home(&self, category: &str) -> bool {
        category != FAVORITES && self.data.categories.iter().any(|c| c.id == category)
    }

    /// A categoria pedida ou, se ela não existir mais, a primeira que guarda apps.
    pub fn home(&self, category: &str) -> String {
        if self.is_home(category) {
            return category.into();
        }
        let first = self.data.categories.iter().find(|c| c.id != FAVORITES);
        first.map(|c| c.id.clone()).unwrap_or_default()
    }

    /// Nenhum app fica preso a uma categoria apagada.
    fn rehome(&mut self) {
        let home = self.home("");
        for index in 0..self.data.items.len() {
            if !self.is_home(&self.data.items[index].category) {
                self.data.items[index].category = home.clone();
                self.data.items[index].folder = None;
            }
        }
    }

    fn check_categories(categories: &mut [Category]) -> Result<(), String> {
        if categories.len() > MAX_CATEGORIES {
            return Err(format!("O limite é de {MAX_CATEGORIES} categorias"));
        }
        if categories.iter().filter(|c| c.on_pill).count() > MAX_ON_PILL {
            return Err(format!("Cabem {MAX_ON_PILL} na pílula. Tire uma antes"));
        }
        for category in categories.iter_mut() {
            category.name = category.name.trim().chars().take(24).collect();
            let valid = |text: &str| {
                !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric())
            };
            if !valid(&category.id) || !valid(&category.icon) || category.id == "rosto" {
                return Err("Categoria inválida".into());
            }
            if category.name.is_empty() {
                return Err("Dê um nome à categoria".into());
            }
        }
        for (index, category) in categories.iter().enumerate() {
            let name = category.name.to_lowercase();
            if categories[..index]
                .iter()
                .any(|c| c.id == category.id || c.name.to_lowercase() == name)
            {
                return Err(format!("Já existe uma categoria {}", category.name));
            }
        }
        if !categories.iter().any(|c| c.id == FAVORITES) || categories.len() < 2 {
            return Err("Precisa sobrar pelo menos uma categoria".into());
        }
        Ok(())
    }

    /// Troca a lista inteira: nomes, ordem, ícones e o que vai na pílula.
    pub fn set_categories(&mut self, mut categories: Vec<Category>) -> Result<(), String> {
        Self::check_categories(&mut categories)?;
        self.data.categories = categories;
        self.rehome();
        let colors = std::mem::take(&mut self.data.colors);
        self.data.colors = self.known_colors(colors);
        self.save()
    }

    fn known_colors(&self, mut colors: BTreeMap<String, String>) -> BTreeMap<String, String> {
        colors.retain(|key, _| key == "rosto" || self.data.categories.iter().any(|c| c.id == *key));
        colors
    }

    fn check_fields(&self, name: &str, category: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Dê um nome ao app".into());
        }
        if !self.is_home(category) {
            return Err("Categoria desconhecida".into());
        }
        Ok(name.to_string())
    }

    pub fn colors(&self) -> &BTreeMap<String, String> {
        &self.data.colors
    }

    pub fn sort(&self) -> Sort {
        self.data.sort
    }

    pub fn find(&self, id: &str) -> Result<&Item, String> {
        self.data
            .items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| "App não encontrado".into())
    }

    /// Já cadastrado, mesmo que o atalho do jogo tenha vindo de outro lugar.
    pub fn knows(&self, source: &Path) -> bool {
        let game = Game::from_shortcut(source);
        self.data.items.iter().any(|item| {
            item.source == source || (game.is_some() && Game::from_shortcut(&item.target) == game)
        })
    }

    /// Pasta para os atalhos dos jogos encontrados, antes de a pessoa escolher.
    pub fn found_dir(&self) -> PathBuf {
        self.dir.join("found")
    }

    pub fn add(&mut self, source: &Path, name: &str, category: &str) -> Result<(), String> {
        check_source(source)?;
        let name = self.check_fields(name, category)?;
        if self.knows(source) {
            return Err(format!("{name} já está cadastrado"));
        }
        let mut number = now_ms();
        while self.data.items.iter().any(|i| i.id == format!("{number:x}")) {
            number += 1;
        }
        let id = format!("{number:x}");
        let ext = extension(source);
        let target = if ext == "exe" {
            source.to_path_buf()
        } else {
            let copy = self.shortcuts().join(format!("{id}.{ext}"));
            fs::create_dir_all(self.shortcuts())
                .and_then(|()| fs::copy(source, &copy))
                .map_err(|e| format!("Não consegui copiar o atalho: {e}"))?;
            copy
        };
        self.data.items.push(Item {
            id,
            name,
            category: category.into(),
            target,
            source: source.into(),
            opens: 0,
            last_opened: 0,
            gone: false,
            favorite: false,
            folder: None,
            history: Vec::new(),
        });
        self.save()
    }

    pub fn update(
        &mut self,
        id: &str,
        name: &str,
        category: &str,
        folder: Option<&str>,
        favorite: bool,
    ) -> Result<(), String> {
        let name = self.check_fields(name, category)?;
        let folder = folder.and_then(folder_name);
        self.find(id)?;
        for item in self.data.items.iter_mut().filter(|item| item.id == id) {
            item.name = name.clone();
            item.category = category.into();
            item.folder = folder.clone();
            item.favorite = favorite;
        }
        self.save()
    }

    /// Nome vazio desfaz a pasta: os apps voltam para a categoria.
    pub fn rename_folder(&mut self, category: &str, from: &str, to: &str) -> Result<(), String> {
        let to = folder_name(to);
        for item in &mut self.data.items {
            if item.category == category && item.folder.as_deref() == Some(from) {
                item.folder = to.clone();
            }
        }
        self.save()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let target = self.find(id)?.target.clone();
        self.data.items.retain(|item| item.id != id);
        self.save()?;
        // Apaga só a cópia feita por nós, nunca o programa ou o atalho original.
        if target.parent() == Some(self.shortcuts().as_path()) {
            let _ = fs::remove_file(target);
        }
        Ok(())
    }

    pub fn mark_opened(&mut self, id: &str) -> Result<(), String> {
        for item in self.data.items.iter_mut().filter(|item| item.id == id) {
            item.opens += 1;
            item.last_opened = now_ms();
            item.history.push(item.last_opened);
            let extra = item.history.len().saturating_sub(crate::suggest::HISTORY);
            item.history.drain(..extra);
        }
        self.save()
    }

    pub fn set_gone(&mut self, state: &[(String, bool)]) -> Result<(), String> {
        let mut changed = false;
        for item in &mut self.data.items {
            if let Some((_, gone)) = state.iter().find(|(id, _)| *id == item.id) {
                changed |= item.gone != *gone;
                item.gone = *gone;
            }
        }
        if changed { self.save() } else { Ok(()) }
    }

    /// Sem animações.
    pub fn still(&self) -> bool {
        self.data.still
    }

    pub fn set_still(&mut self, still: bool) -> Result<(), String> {
        self.data.still = still;
        self.save()
    }

    /// Sempre visível, sem stand-by.
    pub fn pinned(&self) -> bool {
        self.data.pinned
    }

    pub fn mode(&self) -> Option<&str> {
        self.data.mode.as_deref()
    }

    pub fn set_mode(&mut self, mode: Option<String>) -> Result<(), String> {
        if mode.as_deref().is_some_and(|m| !crate::suggest::MODES.iter().any(|(id, _)| *id == m)) {
            return Err("Modo desconhecido".into());
        }
        self.data.mode = mode;
        self.save()
    }

    pub fn suggestion(&self, offset: i64) -> Option<crate::suggest::Suggestion> {
        if self.data.quiet {
            return None;
        }
        // Categorias renomeadas ou apagadas: o modo usa a categoria que existir.
        let items: Vec<Item> = self
            .data
            .items
            .iter()
            .map(|item| Item { category: self.home(&item.category), ..item.clone() })
            .collect();
        crate::suggest::suggest(&items, self.mode(), &self.data.snoozed, now_ms(), offset)
    }

    pub fn snooze(&mut self, key: &str, minutes: u64) -> Result<(), String> {
        let now = now_ms();
        self.data.snoozed.retain(|_, until| *until > now);
        self.data.snoozed.insert(key.chars().take(120).collect(), now + minutes.min(7 * 24 * 60) * 60_000);
        self.save()
    }

    pub fn ai(&self) -> (Option<crate::ai::Provider>, Option<String>) {
        (self.data.ai_provider, self.data.ai_model.clone())
    }

    pub fn set_ai(&mut self, provider: Option<crate::ai::Provider>, model: Option<String>) -> Result<(), String> {
        self.data.ai_provider = provider;
        self.data.ai_model = model;
        self.save()
    }

    pub fn translation(&self) -> Translation {
        self.data.translation.clone()
    }

    pub fn set_translation(&mut self, translation: Translation) -> Result<(), String> {
        self.data.translation = translation;
        self.save()
    }

    pub fn mcp(&self) -> &[crate::mcp::Server] {
        &self.data.mcp
    }

    pub fn add_mcp(&mut self, server: crate::mcp::Server) -> Result<(), String> {
        self.data.mcp.retain(|s| s.name != server.name);
        self.data.mcp.push(server);
        self.save()
    }

    pub fn remove_mcp(&mut self, name: &str) -> Result<(), String> {
        self.data.mcp.retain(|s| s.name != name);
        self.save()
    }

    pub fn quiet(&self) -> bool {
        self.data.quiet
    }

    pub fn set_quiet(&mut self, quiet: bool) -> Result<(), String> {
        self.data.quiet = quiet;
        self.save()
    }

    pub fn steam_hours(&self) -> bool {
        self.data.steam_hours
    }

    pub fn set_steam_hours(&mut self, enabled: bool) -> Result<(), String> {
        self.data.steam_hours = enabled;
        self.save()
    }

    pub fn set_pinned(&mut self, pinned: bool) -> Result<(), String> {
        self.data.pinned = pinned;
        self.save()
    }

    pub fn place(&self) -> (Side, Option<String>) {
        (self.data.side, self.data.monitor.clone())
    }

    pub fn set_place(&mut self, side: Side, monitor: Option<String>) -> Result<(), String> {
        (self.data.side, self.data.monitor) = (side, monitor);
        self.save()
    }

    pub fn hid_icons(&self) -> bool {
        self.data.hid_icons
    }

    pub fn set_hid_icons(&mut self, hidden: bool) -> Result<(), String> {
        self.data.hid_icons = hidden;
        self.save()
    }

    /// Um arquivo só, com os ajustes e o conteúdo dos atalhos.
    pub fn export(&self, file: &Path) -> Result<(), String> {
        let mut shortcuts = BTreeMap::new();
        for item in &self.data.items {
            if item.target.parent() == Some(self.shortcuts().as_path())
                && let Ok(content) = fs::read(&item.target)
            {
                shortcuts.insert(item.id.clone(), STANDARD.encode(content));
            }
        }
        let backup = Backup {
            app: BACKUP_APP.into(),
            version: BACKUP_VERSION,
            data: self.data.clone(),
            shortcuts,
        };
        write_whole(file, &serde_json::to_vec(&backup).map_err(|e| e.to_string())?)
    }

    /// Troca tudo pelo conteúdo da cópia. O que havia antes fica guardado na pasta de dados.
    pub fn restore(&mut self, file: &Path) -> Result<(), String> {
        const WRONG: &str = "Esse arquivo não é uma cópia do IconApp";
        let content = fs::read(file).map_err(|e| format!("Não consegui ler: {e}"))?;
        let backup: Backup = serde_json::from_slice(&content).map_err(|_| WRONG)?;
        if backup.app != BACKUP_APP {
            return Err(WRONG.into());
        }
        if backup.version != BACKUP_VERSION {
            return Err("Essa cópia é de uma versão mais nova do IconApp".into());
        }
        let mut data = backup.data;
        if data.categories.is_empty() {
            data.categories = default_categories();
        }
        Self::check_categories(&mut data.categories)?;
        check_colors(&data.colors)?;

        // Confere tudo antes de gravar qualquer coisa.
        let folder = self.shortcuts();
        let mut files = Vec::new();
        for index in 0..data.items.len() {
            let (before, rest) = data.items.split_at_mut(index);
            let item = &mut rest[0];
            let valid_id = !item.id.is_empty() && item.id.bytes().all(|b| b.is_ascii_alphanumeric());
            if !valid_id || before.iter().any(|other| other.id == item.id) {
                return Err(WRONG.into());
            }
            match extension(&item.target).as_str() {
                "exe" => {}
                ext @ ("lnk" | "url") => {
                    item.target = folder.join(format!("{}.{ext}", item.id));
                    if let Some(content) = backup.shortcuts.get(&item.id) {
                        let content = STANDARD.decode(content).map_err(|_| WRONG)?;
                        files.push((item.target.clone(), content));
                    }
                }
                _ => return Err(WRONG.into()),
            }
        }

        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        self.export(&self.dir.join(format!("antes-de-restaurar-{}.json", now_ms())))?;
        for (path, content) in files {
            write_whole(&path, &content)?;
        }
        data.hid_icons = self.data.hid_icons;
        let old = std::mem::replace(&mut self.data, data);
        self.rehome();
        let colors = std::mem::take(&mut self.data.colors);
        self.data.colors = self.known_colors(colors);
        self.save().inspect_err(|_| self.data = old)
    }

    pub fn set_sort(&mut self, sort: Sort) -> Result<(), String> {
        self.data.sort = sort;
        self.save()
    }

    pub fn set_colors(&mut self, colors: BTreeMap<String, String>) -> Result<(), String> {
        check_colors(&colors)?;
        self.data.colors = self.known_colors(colors);
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("iconapp-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn file(&self, name: &str, content: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn keeps_items_and_usage_after_reload() {
        let temp = Temp::new("reload");
        let data = temp.0.join("data");
        let source = temp.file("Jogo.url", b"[InternetShortcut]\nURL=steam://rungameid/1");
        let mut lib = Library::load(data.clone()).unwrap();
        lib.add(&source, " Jogo ", "jogos").unwrap();
        let id = lib.items()[0].id.clone();
        lib.mark_opened(&id).unwrap();
        lib.set_gone(&[(id.clone(), true)]).unwrap();
        lib.mark_opened(&id).unwrap();

        // A cópia continua valendo sem o atalho original.
        fs::remove_file(&source).unwrap();
        let lib = Library::load(data).unwrap();
        let item = lib.find(&id).unwrap();
        assert_eq!((item.name.as_str(), item.opens), ("Jogo", 2));
        assert!(item.gone && item.last_opened > 0 && item.target.is_file());
    }

    #[test]
    fn organizes_categories_and_folders() {
        let temp = Temp::new("organize");
        let data = temp.0.join("data");
        let mut lib = Library::load(data.clone()).unwrap();
        lib.add(&temp.file("a.lnk", b"x"), "a", "jogos").unwrap();
        let id = lib.items()[0].id.clone();
        lib.update(&id, "a", "jogos", Some(" RPG "), true).unwrap();
        assert!(lib.update(&id, "a", FAVORITES, None, true).is_err());
        lib.rename_folder("jogos", "RPG", "Clássicos").unwrap();
        assert_eq!(lib.find(&id).unwrap().folder.as_deref(), Some("Clássicos"));

        let mut list = lib.categories().to_vec();
        list[5].on_pill = true;
        assert!(lib.set_categories(list.clone()).is_err(), "seis na pílula");
        list[0].on_pill = false;
        list[1].name = "JOGOS".into();
        assert!(lib.set_categories(list.clone()).is_err(), "nome repetido");
        list[1].name = "Escritório".into();
        list.swap(0, 1);
        lib.set_categories(list.clone()).unwrap();
        assert!(lib.set_categories(list[5..].to_vec()).is_err(), "só favoritos");
        assert!(lib.set_categories(list[..5].to_vec()).is_err(), "sem favoritos");

        // Apagar a categoria não apaga o app nem a estrela dele.
        lib.set_colors(BTreeMap::from([("jogos".into(), "#112233".into())]))
            .unwrap();
        assert_eq!(lib.colors().len(), 1);
        list.retain(|c| c.id != "jogos");
        lib.set_categories(list.clone()).unwrap();
        assert!(lib.colors().is_empty());
        let lib = Library::load(data).unwrap();
        assert_eq!(lib.categories(), list);
        let item = lib.find(&id).unwrap();
        assert_eq!((item.category.as_str(), item.folder.as_ref()), ("trabalho", None));
        assert!(item.favorite && lib.home("jogos") == "trabalho");
    }

    #[test]
    fn opens_data_from_before_categories_were_editable() {
        let temp = Temp::new("old");
        temp.file(
            "library.json",
            br#"{"items":[{"id":"1","name":"a","category":"jogos","target":"a.exe","source":"a.exe","opens":3}]}"#,
        );
        let lib = Library::load(temp.0.clone()).unwrap();
        assert_eq!(lib.categories().len(), 6);
        assert_eq!((lib.items()[0].category.as_str(), lib.items()[0].opens), ("jogos", 3));
    }

    #[test]
    fn backup_survives_a_new_computer() {
        let temp = Temp::new("backup");
        let file = temp.0.join("copia.json");
        let mut old = Library::load(temp.0.join("antigo")).unwrap();
        old.add(&temp.file("a.lnk", b"atalho"), "a", "jogos").unwrap();
        old.add(&temp.file("b.exe", b"x"), "b", "trabalho").unwrap();
        let id = old.items()[0].id.clone();
        old.mark_opened(&id).unwrap();
        old.update(&id, "a", "jogos", Some("RPG"), true).unwrap();
        old.set_pinned(true).unwrap();
        old.export(&file).unwrap();
        fs::remove_dir_all(temp.0.join("antigo")).unwrap();

        let data = temp.0.join("novo");
        let mut new = Library::load(data.clone()).unwrap();
        new.add(&temp.file("c.lnk", b"x"), "c", "jogos").unwrap();
        new.set_hid_icons(true).unwrap();
        new.restore(&file).unwrap();
        let new = Library::load(data.clone()).unwrap();
        assert_eq!(new.items().len(), 2);
        let item = new.find(&id).unwrap();
        assert!(item.target.starts_with(&data));
        assert_eq!(fs::read(&item.target).unwrap(), b"atalho");
        assert_eq!((item.opens, item.favorite, item.folder.as_deref()), (1, true, Some("RPG")));
        assert!(new.pinned() && new.hid_icons());

        // O que havia antes de restaurar também pode ser restaurado.
        let kept = fs::read_dir(&data)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().contains("antes-de-restaurar"))
            .unwrap();
        let mut again = Library::load(data).unwrap();
        again.restore(&kept).unwrap();
        assert_eq!(again.items()[0].name, "c");
    }

    #[test]
    fn bad_backup_changes_nothing() {
        let temp = Temp::new("badbackup");
        let mut lib = Library::load(temp.0.join("data")).unwrap();
        lib.add(&temp.file("a.lnk", b"x"), "a", "jogos").unwrap();
        let item = |id: &str, target: &str| {
            format!(
                r#"{{"app":"iconapp","version":1,"shortcuts":{{}},"data":{{"items":[{{"id":"{id}","name":"x","category":"jogos","target":"{target}","source":"x"}}]}}}}"#
            )
        };
        for bad in [
            "nada".to_string(),
            r#"{"items":[]}"#.into(),
            r#"{"app":"iconapp","version":2,"shortcuts":{},"data":{}}"#.into(),
            item("../fora", "a.lnk"),
            item("1", "a.bat"),
        ] {
            let file = temp.file("ruim.json", bad.as_bytes());
            assert!(lib.restore(&file).is_err(), "{bad}");
        }
        assert_eq!(lib.items()[0].name, "a");
        assert!(lib.items()[0].target.is_file());
    }

    #[test]
    fn same_game_is_not_added_twice() {
        let temp = Temp::new("twice");
        let mut lib = Library::load(temp.0.join("data")).unwrap();
        let first = temp.file("Jogo.url", b"URL=steam://rungameid/570");
        let again = temp.file("steam-570.url", b"URL=steam://rungameid/570");
        let other = temp.file("Outro.url", b"URL=steam://rungameid/571");
        lib.add(&first, "Jogo", "jogos").unwrap();
        assert!(lib.knows(&again) && lib.add(&again, "Jogo", "jogos").is_err());
        assert!(!lib.knows(&other));
    }

    #[test]
    fn rejects_bad_input() {
        let temp = Temp::new("bad");
        let mut lib = Library::load(temp.0.join("data")).unwrap();
        let ok = temp.file("a.lnk", b"x");
        assert!(lib.add(&temp.file("a.txt", b"x"), "a", "jogos").is_err());
        assert!(lib.add(&temp.0.join("nada.lnk"), "a", "jogos").is_err());
        assert!(lib.add(&ok, "a", "inexistente").is_err());
        assert!(lib.add(&ok, "  ", "jogos").is_err());
        lib.add(&ok, "a", "jogos").unwrap();
        assert!(lib.add(&ok, "a", "jogos").is_err(), "repetido");
        for bad in ["red", "#12345", "#12345g", "#é2345"] {
            let colors = BTreeMap::from([("rosto".to_string(), bad.to_string())]);
            assert!(lib.set_colors(colors).is_err(), "{bad}");
        }
    }

    #[test]
    fn removing_never_deletes_the_program() {
        let temp = Temp::new("remove");
        let mut lib = Library::load(temp.0.join("data")).unwrap();
        let exe = temp.file("app.exe", b"x");
        let link = temp.file("app.lnk", b"x");
        lib.add(&exe, "exe", "trabalho").unwrap();
        lib.add(&link, "link", "trabalho").unwrap();
        let copy = lib.items()[1].target.clone();
        for id in lib.items().iter().map(|i| i.id.clone()).collect::<Vec<_>>() {
            lib.remove(&id).unwrap();
        }
        assert!(exe.is_file() && link.is_file() && !copy.exists());
    }

    #[test]
    fn keeps_unreadable_file_as_backup() {
        let temp = Temp::new("corrupt");
        temp.file("library.json", b"{ quebrado");
        assert!(Library::load(temp.0.clone()).unwrap().items().is_empty());
        let backups = fs::read_dir(&temp.0)
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with("library.ilegivel")
            })
            .count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn suggests_games_from_store_shortcuts() {
        let temp = Temp::new("suggest");
        let steam = temp.file("a.url", b"URL=steam://rungameid/570");
        let utf16: Vec<u8> = r"D:\SteamApps\common\x.exe"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(suggest_category(&steam), "jogos");
        assert_eq!(suggest_category(&temp.file("b.lnk", &utf16)), "jogos");
        // Programas vendidos na Steam não são jogos.
        let blender = temp.file("Blender.url", b"URL=steam://rungameid/365670");
        assert_eq!(suggest_category(&blender), "criacao");
        assert_eq!(suggest_category(&temp.file("Microsoft Word.lnk", b"x")), "trabalho");
        assert_eq!(suggest_category(&temp.file("Battle.net.lnk", b"x")), "jogos");
        assert_eq!(suggest_category(&temp.file("c.lnk", b"notas")), "utilitarios");
    }
}
