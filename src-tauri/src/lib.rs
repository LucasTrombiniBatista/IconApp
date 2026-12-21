mod agent;
mod ai;
mod autostart;
mod cli;
mod desktop;
mod dock;
mod games;
mod hand;
mod installed;
mod library;
mod mcp;
mod media;
mod ocr;
mod screen;
mod shell;
mod shortcuts;
mod suggest;
mod translate;
mod tray;
mod uia;

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}},
};

use autostart::Autostart;
use desktop::Side;
use games::{Game, Played};
use library::{Category, Library, Sort};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

struct Inner {
    library: Library,
    icons: HashMap<PathBuf, Option<String>>,
    /// Tempo de jogo na Steam, por id do jogo.
    played: HashMap<u32, Played>,
}

struct Shared(Mutex<Inner>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ItemView {
    id: String,
    name: String,
    category: String,
    opens: u32,
    last_opened: u64,
    /// Só para jogos da Steam.
    minutes: Option<u32>,
    gone: bool,
    favorite: bool,
    folder: Option<String>,
    icon: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    items: Vec<ItemView>,
    categories: Vec<Category>,
    colors: BTreeMap<String, String>,
    sort: Sort,
    still: bool,
    pinned: bool,
    steam_hours: bool,
    mode: Option<String>,
    suggestions: bool,
    shortcut: Option<&'static str>,
}

#[derive(Serialize, Deserialize)]
struct Draft {
    path: PathBuf,
    name: String,
    category: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

impl Inner {
    fn icon(&mut self, path: &Path) -> Option<String> {
        self.icons
            .entry(path.to_path_buf())
            .or_insert_with(|| shell::icon_data_url(path).ok())
            .clone()
    }

    fn snapshot(&mut self) -> Snapshot {
        let items = self.library.items().to_vec();
        Snapshot {
            items: items
                .into_iter()
                .map(|item| {
                    let played = match Game::from_shortcut(&item.target) {
                        Some(Game::Steam(id)) => self.played.get(&id).copied(),
                        _ => None,
                    };
                    ItemView {
                    icon: self.icon(&item.target),
                    id: item.id,
                    name: item.name,
                    category: item.category,
                    opens: item.opens,
                    last_opened: item.last_opened.max(played.map_or(0, |p| p.last)),
                    minutes: played.map(|p| p.minutes),
                    gone: item.gone,
                    favorite: item.favorite,
                    folder: item.folder,
                }})
                .collect(),
            categories: self.library.categories().to_vec(),
            colors: self.library.colors().clone(),
            sort: self.library.sort(),
            still: self.library.still(),
            pinned: self.library.pinned(),
            steam_hours: self.library.steam_hours(),
            mode: self.library.mode().map(Into::into),
            suggestions: !self.library.quiet(),
            shortcut: dock::shortcut(),
        }
    }
}

#[tauri::command(async)]
fn snapshot(state: State<'_, Shared>) -> Snapshot {
    state.lock().snapshot()
}

/// Confere o que foi desinstalado ou voltou. Os discos são lidos fora da trava.
#[tauri::command(async)]
fn refresh(state: State<'_, Shared>) -> Result<Snapshot, String> {
    let (ids, targets): (Vec<_>, Vec<_>) = state
        .lock()
        .library
        .items()
        .iter()
        .map(|item| (item.id.clone(), item.target.clone()))
        .unzip();
    let gone = installed::gone(targets)?;
    let allowed = state.lock().library.steam_hours();
    let played = if allowed { games::playtime() } else { HashMap::new() };
    let mut inner = state.lock();
    inner.played = played;
    let found: Vec<_> = ids.into_iter().zip(gone).collect();
    inner.library.set_gone(&found)?;
    Ok(inner.snapshot())
}

/// Prepara os arquivos escolhidos para revisão, sem gravar nada.
#[tauri::command(async)]
fn inspect(state: State<'_, Shared>, paths: Vec<PathBuf>) -> Vec<Draft> {
    let gone = installed::gone(paths.clone()).unwrap_or_default();
    let mut inner = state.lock();
    paths
        .into_iter()
        .enumerate()
        .map(|(index, path)| {
            let error = library::check_source(&path).err().or_else(|| {
                let gone = gone.get(index).copied().unwrap_or_default();
                gone.then(|| "Esse atalho abre algo que não está instalado".into())
            });
            let valid = error.is_none();
            Draft {
                name: path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .trim_end_matches(" - Atalho")
                    .into(),
                category: if valid {
                    inner.library.home(library::suggest_category(&path))
                } else {
                    String::new()
                },
                icon: if valid { inner.icon(&path) } else { None },
                path,
                error,
            }
        })
        .collect()
}

#[derive(Serialize)]
struct Added {
    snapshot: Snapshot,
    /// Os que não entraram, com o motivo, para a pessoa corrigir.
    failed: Vec<Draft>,
}

#[tauri::command(async)]
fn add_items(state: State<'_, Shared>, drafts: Vec<Draft>) -> Added {
    let mut inner = state.lock();
    let mut failed = Vec::new();
    for mut draft in drafts {
        if let Err(error) = inner
            .library
            .add(&draft.path, &draft.name, &draft.category)
        {
            draft.error = Some(error);
            failed.push(draft);
        }
    }
    Added {
        snapshot: inner.snapshot(),
        failed,
    }
}

#[tauri::command(async)]
fn update_item(
    state: State<'_, Shared>,
    id: String,
    name: String,
    category: String,
    folder: Option<String>,
    favorite: bool,
) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    inner
        .library
        .update(&id, &name, &category, folder.as_deref(), favorite)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn rename_folder(
    state: State<'_, Shared>,
    category: String,
    from: String,
    to: String,
) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    inner.library.rename_folder(&category, &from, &to)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn set_categories(
    state: State<'_, Shared>,
    categories: Vec<Category>,
) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    inner.library.set_categories(categories)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn remove_item(state: State<'_, Shared>, id: String) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    inner.library.remove(&id)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn open_item(state: State<'_, Shared>, id: String) -> Result<Snapshot, String> {
    let item = state.lock().library.find(&id)?.clone();
    if installed::gone(vec![item.target.clone()])? == [true] {
        return Err(format!("{} não está mais instalado", item.name));
    }
    // Fora da trava: o Windows pode demorar ou pedir permissão de administrador.
    shell::open(&item.target).map_err(|e| format!("Não consegui abrir {}: {e}", item.name))?;
    let mut inner = state.lock();
    inner.library.mark_opened(&id)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn set_sort(state: State<'_, Shared>, sort: Sort) -> Result<(), String> {
    state.lock().library.set_sort(sort)
}

#[tauri::command(async)]
fn set_still(state: State<'_, Shared>, still: bool) -> Result<(), String> {
    state.lock().library.set_still(still)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiStatus {
    provider: Option<ai::Provider>,
    model: Option<String>,
    has_key: bool,
}

#[tauri::command(async)]
fn ai_status(state: State<'_, Shared>) -> AiStatus {
    let (provider, model) = state.lock().library.ai();
    AiStatus { provider, model, has_key: provider.and_then(ai::read_key).is_some() }
}

/// Testa a chave listando os modelos; só guarda se o serviço aceitar.
#[tauri::command]
async fn ai_save_key(state: State<'_, Shared>, provider: ai::Provider, key: String) -> Result<Vec<String>, String> {
    let key = ai::clean_key(&key)?;
    let models = ai::models(provider, &key).await?;
    ai::save_key(provider, &key)?;
    let model = provider.default_model().filter(|m| models.iter().any(|id| id == m)).map(String::from);
    state.lock().library.set_ai(Some(provider), model)?;
    Ok(models)
}

#[tauri::command]
async fn ai_models(provider: ai::Provider) -> Result<Vec<String>, String> {
    let key = ai::read_key(provider).ok_or("Guarde a chave primeiro")?;
    ai::models(provider, &key).await
}

#[tauri::command(async)]
fn ai_choose(state: State<'_, Shared>, provider: ai::Provider, model: Option<String>) -> Result<(), String> {
    let model = model.map(|m| m.trim().chars().take(120).collect::<String>()).filter(|m| !m.is_empty());
    state.lock().library.set_ai(Some(provider), model)
}

/// Quais programas com login (Claude Code, Codex) estão instalados.
#[tauri::command(async)]
fn ai_accounts() -> Vec<ai::Provider> {
    [ai::Provider::ClaudeCode, ai::Provider::Codex].into_iter().filter(|p| cli::find(*p).is_some()).collect()
}

/// Começa uma tarefa aprovada: acha (ou abre) a janela do app e roda o ciclo.
#[tauri::command(async)]
fn agent_start(app: AppHandle, state: State<'_, Shared>, id: String, goal: String) -> Result<(), String> {
    static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    let (item, provider, model) = {
        let inner = state.lock();
        let (provider, model) = inner.library.ai();
        (inner.library.find(&id)?.clone(), provider, model)
    };
    let provider = provider.ok_or("Configure a Conversa primeiro")?;
    let key = ai::read_key(provider).ok_or("Configure a Conversa primeiro")?;
    let model = model.or(provider.default_model().map(String::from)).ok_or("Escolha um modelo na Conversa")?;
    let program = item.target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let look = || uia::find(&item.name).or_else(|| (!program.is_empty()).then(|| uia::find(&program)).flatten());
    let window = match look() {
        Some(window) => window,
        None => {
            shell::open(&item.target).map_err(|e| format!("Não consegui abrir {}: {e}", item.name))?;
            let start = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if let Some(window) = look() {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    break window;
                }
                if start.elapsed().as_secs() > 20 {
                    return Err(format!("Abri o {}, mas não achei a janela dele", item.name));
                }
            }
        }
    };
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Já estou fazendo outra tarefa: pare ela primeiro".into());
    }
    let _ = app.emit("agent", agent::Update::Start { text: item.name.clone() });
    std::thread::spawn(move || {
        let system = "Você controla um app no Windows para a pessoa. Responda só com o JSON do próximo passo.";
        agent::run(
            window,
            &goal,
            |prompt| tauri::async_runtime::block_on(ai::complete(provider, &model, &key, system, prompt)),
            |update| {
                let _ = app.emit("agent", update);
            },
        );
        RUNNING.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command(async)]
fn media_now(known: String) -> Option<media::Playing> {
    media::now(&known)
}

#[tauri::command(async)]
fn media_control(action: String) -> Result<(), String> {
    media::control(&action)
}

#[tauri::command]
fn agent_stop() {
    hand::stop();
}

#[tauri::command(async)]
fn ai_forget(state: State<'_, Shared>, provider: ai::Provider) -> Result<(), String> {
    ai::forget_key(provider);
    let mut inner = state.lock();
    if inner.library.ai().0 == Some(provider) {
        inner.library.set_ai(None, None)?;
    }
    Ok(())
}

// ---------- traduzir a tela ----------

#[tauri::command]
fn translate_screen(app: tauri::AppHandle) {
    translate::toggle(&app);
}

/// O Windows aceitou o atalho de traduzir?
#[tauri::command]
fn translate_shortcut_ok() -> bool {
    dock::TRANSLATE_OK.load(Relaxed)
}

#[tauri::command]
fn overlay_shot() -> Option<translate::Shot> {
    translate::shot()
}

#[tauri::command]
fn close_overlay(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window(translate::OVERLAY) {
        let _ = window.close();
    }
}

#[tauri::command]
fn translation_settings(state: State<'_, Shared>) -> library::Translation {
    state.lock().library.translation()
}

#[tauri::command(async)]
fn set_translation(state: State<'_, Shared>, translation: library::Translation) -> Result<library::Translation, String> {
    let mut translation = translation;
    translation.target = translation.target.chars().filter(char::is_ascii_lowercase).take(3).collect();
    if translation.target.len() < 2 {
        translation.target = "pt".into();
    }
    if translation.engine != "ia" {
        translation.engine = "offline".into();
    }
    dock::set_translate_key(translation.modifiers, translation.key);
    state.lock().library.set_translation(translation.clone())?;
    Ok(translation)
}

#[tauri::command]
async fn translate_ai(state: State<'_, Shared>, texts: Vec<String>, target: String) -> Result<Vec<String>, String> {
    let (provider, model) = state.lock().library.ai();
    let provider = provider.ok_or("Configure a Conversa com uma chave para traduzir com IA")?;
    let key = ai::read_key(provider).ok_or("Configure a Conversa com uma chave para traduzir com IA")?;
    let model = model.or(provider.default_model().map(String::from)).ok_or("Escolha um modelo na Conversa")?;
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let texts: Vec<String> = texts.into_iter().take(200).map(|t| t.chars().take(2000).collect()).collect();
    let user = serde_json::to_string(&texts).map_err(|e| e.to_string())?;
    let reply = ai::complete(provider, &model, &key, &translate::ai_prompt(&target), &user).await?;
    translate::read_ai(&reply, texts.len())
}

#[tauri::command]
fn offline_installed() -> Vec<translate::Pair> {
    translate::installed()
}

#[tauri::command]
async fn offline_available() -> Result<Vec<translate::Pair>, String> {
    translate::available().await
}

#[tauri::command]
async fn offline_download(from: String, to: String) -> Result<translate::Pair, String> {
    translate::download(&from, &to).await
}

#[tauri::command(async)]
fn offline_remove(from: String, to: String) -> Result<(), String> {
    translate::remove(&from, &to)
}

/// Um arquivo do modelo, em bytes, para o tradutor da camada.
#[tauri::command(async)]
fn offline_file(from: String, to: String, part: String) -> Result<tauri::ipc::Response, String> {
    let mut files = translate::files(&from, &to)?;
    let bytes = files.remove(&part).ok_or("Arquivo do idioma não encontrado")?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Partes do modelo baixado.
#[tauri::command(async)]
fn offline_parts(from: String, to: String) -> Result<Vec<String>, String> {
    Ok(translate::files(&from, &to)?.into_keys().collect())
}

#[tauri::command]
async fn ai_chat(state: State<'_, Shared>, history: Vec<ai::Turn>, clock: String) -> Result<ai::Reply, String> {
    let (provider, model, servers, mut context) = {
        let inner = state.lock();
        let library = &inner.library;
        let (provider, model) = library.ai();
        let apps = library
            .items()
            .iter()
            .filter(|item| !item.gone)
            .map(|item| ai::App {
                id: item.id.clone(),
                name: item.name.clone(),
                category: item.category.clone(),
                folder: item.folder.clone(),
                favorite: item.favorite,
            })
            .collect();
        let categories = library.categories().iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        let clock = clock.chars().take(60).collect();
        let mode = library.mode().map(Into::into);
        (provider, model, library.mcp().to_vec(), ai::Context { apps, categories, mode, clock, tools: Vec::new() })
    };
    let provider = provider.ok_or("Escolha um serviço e guarde a chave primeiro")?;
    let model = model.ok_or("Escolha um modelo primeiro")?;
    let key = ai::read_key(provider).ok_or("A chave não está mais no cofre do Windows: guarde de novo")?;
    // Um servidor que não abre fica de fora, sem travar a conversa.
    context.tools = tauri::async_runtime::spawn_blocking(move || {
        servers.iter().filter_map(|server| mcp::tools(server).ok()).flatten().collect()
    })
    .await
    .unwrap_or_default();
    let history: Vec<_> = history.into_iter().rev().take(60).rev().collect();
    ai::chat(provider, &model, &key, &history, &context).await
}

#[derive(Serialize)]
struct McpView {
    name: String,
    command: String,
}

fn mcp_view(server: &mcp::Server) -> McpView {
    let quote = |part: &String| if part.contains(' ') { format!("\"{part}\"") } else { part.clone() };
    let command = std::iter::once(&server.command).chain(&server.args).map(quote).collect::<Vec<_>>().join(" ");
    McpView { name: server.name.clone(), command }
}

#[tauri::command(async)]
fn mcp_servers(state: State<'_, Shared>) -> Vec<McpView> {
    state.lock().library.mcp().iter().map(mcp_view).collect()
}

/// Abre o servidor para conferir que responde; devolve quantas ferramentas ele tem.
#[tauri::command(async)]
fn mcp_add(state: State<'_, Shared>, name: String, command: String) -> Result<usize, String> {
    let name = mcp::clean_name(&name)?;
    let (command, args) = mcp::split_command(&command)?;
    let server = mcp::Server { name, command, args };
    if state.lock().library.mcp().iter().any(|s| s.name == server.name) {
        return Err("Já existe um servidor com esse nome".into());
    }
    let count = mcp::tools(&server)?.len();
    state.lock().library.add_mcp(server)?;
    Ok(count)
}

#[tauri::command(async)]
fn mcp_remove(state: State<'_, Shared>, name: String) -> Result<(), String> {
    mcp::close(&name);
    state.lock().library.remove_mcp(&name)
}

/// Só depois do clique em "Permitir".
#[tauri::command(async)]
fn mcp_call(state: State<'_, Shared>, server: String, tool: String, input: serde_json::Value) -> Result<String, String> {
    let server = state.lock().library.mcp().iter().find(|s| s.name == server).cloned().ok_or("Esse servidor foi removido")?;
    mcp::call(&server, &tool, &input)
}

#[tauri::command(async)]
fn apply_changes(state: State<'_, Shared>, changes: Vec<ai::Change>) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    for change in &changes {
        inner
            .library
            .update(&change.id, &change.name, &change.category, change.folder.as_deref(), change.favorite)?;
    }
    Ok(inner.snapshot())
}

/// Confere de novo aqui: o botão só abre site ou pasta.
#[tauri::command(async)]
fn open_link(target: String) -> Result<(), String> {
    let lower = target.trim().to_lowercase();
    let site = (lower.starts_with("https://") || lower.starts_with("http://")) && !target.trim().contains(char::is_whitespace);
    let folder = std::path::Path::new(target.trim()).is_absolute() && std::path::Path::new(target.trim()).is_dir();
    if !site && !folder {
        return Err("Só abro sites e pastas".into());
    }
    shell::open(std::path::Path::new(target.trim())).map_err(|e| format!("Não consegui abrir: {e}"))
}

/// Esconde a janela, fotografa o monitor dela e volta.
#[tauri::command]
async fn look_screen(window: WebviewWindow) -> Result<String, String> {
    let monitor = window.current_monitor().map_err(|e| e.to_string())?.ok_or("Monitor não encontrado")?;
    let (position, size) = (*monitor.position(), *monitor.size());
    window.hide().map_err(|e| e.to_string())?;
    tokio_sleep(300).await;
    let shot = tauri::async_runtime::spawn_blocking(move || screen::capture(position.x, position.y, size.width, size.height))
        .await
        .map_err(|e| e.to_string());
    let _ = window.show();
    shot?
}

async fn tokio_sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

/// Nada aparece em tela cheia, em jogos nem em apresentações.
#[tauri::command(async)]
fn suggestion(state: State<'_, Shared>, offset: i64) -> Option<suggest::Suggestion> {
    if dock::FULL.load(Relaxed) {
        return None;
    }
    state.lock().library.suggestion(offset)
}

#[tauri::command(async)]
fn snooze(state: State<'_, Shared>, key: String, minutes: u64) -> Result<(), String> {
    state.lock().library.snooze(&key, minutes)
}

#[tauri::command(async)]
fn set_mode(state: State<'_, Shared>, mode: Option<String>) -> Result<Snapshot, String> {
    let mut inner = state.lock();
    inner.library.set_mode(mode)?;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn set_suggestions(state: State<'_, Shared>, enabled: bool) -> Result<(), String> {
    state.lock().library.set_quiet(!enabled)
}

/// Só lê o perfil da Steam depois que a pessoa liga a opção.
#[tauri::command(async)]
fn set_steam_hours(state: State<'_, Shared>, enabled: bool) -> Result<Snapshot, String> {
    state.lock().library.set_steam_hours(enabled)?;
    let played = if enabled { games::playtime() } else { HashMap::new() };
    let mut inner = state.lock();
    inner.played = played;
    Ok(inner.snapshot())
}

#[tauri::command(async)]
fn set_pinned(state: State<'_, Shared>, pinned: bool) -> Result<(), String> {
    state.lock().library.set_pinned(pinned)?;
    dock::PINNED.store(pinned, Relaxed);
    Ok(())
}

#[tauri::command]
fn set_busy(busy: bool) {
    dock::BUSY.store(busy, Relaxed);
}

#[tauri::command(async)]
fn set_colors(state: State<'_, Shared>, colors: BTreeMap<String, String>) -> Result<(), String> {
    state.lock().library.set_colors(colors)
}

#[tauri::command(async)]
fn pick_files(window: WebviewWindow) -> Result<Vec<PathBuf>, String> {
    desktop::pick_files(&window)
}

#[tauri::command(async)]
fn layout(window: WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    desktop::resize(&window, width, height)
}

#[derive(Serialize)]
struct MonitorView {
    id: String,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    side: Side,
    monitor: Option<String>,
    monitors: Vec<MonitorView>,
    autostart: bool,
    icons_hidden: bool,
}

#[tauri::command(async)]
fn settings(
    window: WebviewWindow,
    state: State<'_, Shared>,
    autostart: State<'_, Autostart>,
) -> Result<Settings, String> {
    let (side, monitor) = state.lock().library.place();
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let monitors = monitors
        .iter()
        .enumerate()
        .filter_map(|(index, monitor)| {
            let size = monitor.size();
            Some(MonitorView {
                id: monitor.name()?.clone(),
                label: format!("Monitor {} ({}×{})", index + 1, size.width, size.height),
            })
        })
        .collect();
    Ok(Settings {
        side,
        monitor,
        monitors,
        autostart: autostart.enabled(),
        icons_hidden: icons_visible().is_ok_and(|visible| !visible),
    })
}

#[tauri::command(async)]
fn set_place(
    window: WebviewWindow,
    state: State<'_, Shared>,
    side: Side,
    monitor: Option<String>,
) -> Result<(), String> {
    state.lock().library.set_place(side, monitor.clone())?;
    desktop::relocate(&window, side, monitor)
}

#[tauri::command(async)]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    tray::set_autostart(&app, enabled)
}

#[tauri::command(async)]
fn desktop_icons_visible() -> Result<bool, String> {
    icons_visible()
}

#[tauri::command(async)]
fn set_desktop_icons_visible(app: AppHandle, visible: bool) -> Result<(), String> {
    show_icons(&app, visible)
}

/// Com dados de teste, só finge: a área de trabalho de verdade não muda.
static TEST_HIDDEN: AtomicBool = AtomicBool::new(false);

fn icons_visible() -> Result<bool, String> {
    if testing() {
        return Ok(!TEST_HIDDEN.load(Relaxed));
    }
    shell::desktop_icons_visible()
}

/// Guarda quem escondeu, para a desinstalação devolver os ícones, e avisa a tela.
fn show_icons(app: &AppHandle, visible: bool) -> Result<(), String> {
    if testing() {
        TEST_HIDDEN.store(!visible, Relaxed);
    } else {
        shell::set_desktop_icons_visible(visible)?;
    }
    let _ = app.emit("icons", !visible);
    app.state::<Shared>().lock().library.set_hid_icons(!visible)
}

#[derive(Serialize)]
struct DesktopScan {
    /// Ainda não cadastrados.
    shortcuts: Vec<PathBuf>,
    /// O resto, que também some ao esconder os ícones.
    folders: usize,
    files: usize,
}

#[tauri::command(async)]
fn desktop_scan(state: State<'_, Shared>) -> Result<DesktopScan, String> {
    let (folders, files): (Vec<_>, Vec<_>) = desktop::desktop_files()?
        .into_iter()
        .partition(|path| path.is_dir());
    let (mut shortcuts, files): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|path| library::check_source(path).is_ok());
    let inner = state.lock();
    shortcuts.retain(|path| {
        path.file_stem().is_none_or(|name| name != "IconApp")
            && !inner.library.knows(path)
    });
    Ok(DesktopScan {
        shortcuts,
        folders: folders.len(),
        files: files.len(),
    })
}

/// Jogos instalados que ainda não estão aqui, prontos para revisão.
#[tauri::command(async)]
fn find_games(state: State<'_, Shared>) -> Result<Vec<Draft>, String> {
    let found = games::find();
    let mut inner = state.lock();
    let dir = inner.library.found_dir();
    let mut drafts = Vec::new();
    for game in found {
        let path = game.write_shortcut(&dir).map_err(|e| e.to_string())?;
        if inner.library.knows(&path) {
            continue;
        }
        let category = library::known_category(&game.name).unwrap_or("jogos");
        drafts.push(Draft {
            category: inner.library.home(category),
            icon: inner.icon(&path),
            name: game.name.chars().take(60).collect(),
            path,
            error: None,
        });
    }
    Ok(drafts)
}

#[tauri::command(async)]
fn open_place(place: &str) -> Result<(), String> {
    shell::open(Path::new(match place {
        "desktop" => "shell:Desktop",
        "trash" => "shell:RecycleBinFolder",
        _ => return Err("Lugar desconhecido".into()),
    }))
}

/// Devolve `false` se a pessoa cancelar.
#[tauri::command(async)]
fn save_backup(
    window: WebviewWindow,
    state: State<'_, Shared>,
    name: String,
) -> Result<bool, String> {
    let Some(file) = desktop::place_backup(&window, &name)? else {
        return Ok(false);
    };
    state.lock().library.export(&file)?;
    Ok(true)
}

#[tauri::command(async)]
fn restore_backup(
    window: WebviewWindow,
    state: State<'_, Shared>,
) -> Result<Option<Snapshot>, String> {
    let Some(file) = desktop::pick_backup(&window)? else {
        return Ok(None);
    };
    let mut inner = state.lock();
    inner.library.restore(&file)?;
    inner.icons.clear();
    dock::PINNED.store(inner.library.pinned(), Relaxed);
    let (side, monitor) = inner.library.place();
    desktop::relocate(&window, side, monitor)?;
    Ok(Some(inner.snapshot()))
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn data_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    // Só em desenvolvimento: permite testar sem tocar nos dados reais.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("ICONAPP_DATA_DIR") {
        return Ok(dir.into());
    }
    app.path().app_local_data_dir()
}

pub(crate) fn testing() -> bool {
    cfg!(debug_assertions) && std::env::var_os("ICONAPP_DATA_DIR").is_some()
}

/// Chamado pelo desinstalador: devolve os ícones se foram escondidos por aqui.
fn give_icons_back() {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = PathBuf::from(base).join("com.iconapp.desktop");
    if let Ok(mut library) = Library::load(dir)
        && library.hid_icons()
        && shell::set_desktop_icons_visible(true).is_ok()
    {
        let _ = library.set_hid_icons(false);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if std::env::args().any(|arg| arg == "--devolver-icones") {
        return give_icons_back();
    }
    // Com dados de teste, convive com o app aberto de verdade.
    let testing = testing();
    let signal = if testing { None } else { dock::claim() };
    if signal.is_none() && !testing {
        return;
    }
    let mut builder = tauri::Builder::default();
    // Só uma cópia: abrir de novo mostra a que já está aberta (os testes convivem).
    if !testing {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .setup(move |app| {
            let library = Library::load(data_dir(app)?)?;
            dock::PINNED.store(library.pinned(), Relaxed);
            let library_place = library.place();
            let played = if library.steam_hours() {
                games::playtime()
            } else {
                HashMap::new()
            };
            translate::init(data_dir(app)?);
            {
                let t = library.translation();
                dock::set_translate_key(t.modifiers, t.key);
            }
            app.manage(Shared(Mutex::new(Inner {
                library,
                icons: HashMap::new(),
                played,
            })));
            let window = app
                .get_webview_window("main")
                .ok_or("janela principal ausente")?;
            let (side, monitor) = library_place;
            desktop::relocate(&window, side, monitor)?;
            app.manage(Autostart::new(if testing { "IconApp (teste)" } else { "IconApp" }));
            tray::create(app.handle())?;
            window.show()?;
            dock::watch(window, signal)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            refresh,
            inspect,
            add_items,
            update_item,
            rename_folder,
            set_categories,
            remove_item,
            open_item,
            set_sort,
            set_colors,
            set_still,
            set_pinned,
            set_steam_hours,
            suggestion,
            snooze,
            set_mode,
            set_suggestions,
            ai_status,
            ai_save_key,
            ai_models,
            ai_choose,
            ai_forget,
            ai_accounts,
            agent_start,
            agent_stop,
            media_now,
            media_control,
            ai_chat,
            mcp_servers,
            mcp_add,
            mcp_remove,
            mcp_call,
            apply_changes,
            open_link,
            look_screen,
            set_busy,
            pick_files,
            layout,
            settings,
            set_place,
            set_autostart,
            desktop_icons_visible,
            set_desktop_icons_visible,
            desktop_scan,
            find_games,
            open_place,
            save_backup,
            restore_backup,
            quit,
            translate_screen,
            translate_shortcut_ok,
            overlay_shot,
            close_overlay,
            translation_settings,
            set_translation,
            translate_ai,
            offline_installed,
            offline_available,
            offline_download,
            offline_remove,
            offline_file,
            offline_parts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
