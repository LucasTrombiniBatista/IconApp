//! Conversa com o personagem, usando a chave de API da própria pessoa.
//! A chave fica no Gerenciador de Credenciais do Windows, nunca no library.json.
//! A IA não executa nada: ela só propõe ações, que viram botões, e pede
//! permissão para cada ferramenta MCP.

use std::path::Path;

use anthropic::{
    Client,
    types::beta::messages::{
        BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason,
        BetaTool, BetaToolInputSchema, MessageCreateParams,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use windows::{
    Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    },
    core::{PCWSTR, PWSTR},
};

use crate::{mcp, suggest::MODES};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Claude,
    Openai,
    Opencode,
    /// O login do Claude Code instalado no PC.
    ClaudeCode,
    /// O login do Codex instalado no PC.
    Codex,
}

impl Provider {
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Openai => "openai",
            Self::Opencode => "opencode",
            Self::ClaudeCode => "claudeCode",
            Self::Codex => "codex",
        }
    }

    /// Usa o programa instalado no PC, sem chave.
    pub fn is_cli(self) -> bool {
        matches!(self, Self::ClaudeCode | Self::Codex)
    }

    /// Endereço dos serviços no formato da OpenAI.
    fn base(self) -> String {
        if crate::testing() {
            if let Ok(base) = std::env::var("ICONAPP_AI_BASE") {
                return base;
            }
        }
        match self {
            Self::Claude => "https://api.anthropic.com/v1",
            Self::Openai => "https://api.openai.com/v1",
            _ => "https://opencode.ai/inference/go/v1",
        }
        .into()
    }

    pub fn default_model(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("claude-opus-5-5"),
            Self::ClaudeCode | Self::Codex => Some(crate::cli::DEFAULT),
            _ => None,
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ToolResult {
    pub id: String,
    pub text: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Turn {
    /// "user", "assistant" ou "tool" (resultado de ferramenta).
    pub role: String,
    #[serde(default)]
    pub text: String,
    /// PNG em base64, quando a pessoa mandou a tela.
    #[serde(default)]
    pub image: Option<String>,
    /// A resposta como o serviço mandou, para continuar depois de uma ferramenta.
    #[serde(default)]
    pub raw: Option<Value>,
    #[serde(default)]
    pub results: Vec<ToolResult>,
}

/// Estado final de um app depois de organizar.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Change {
    pub id: String,
    pub name: String,
    pub category: String,
    pub folder: Option<String>,
    pub favorite: bool,
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Open { id: String, name: String },
    OpenMany { ids: Vec<String>, names: Vec<String> },
    Mode { mode: Option<String> },
    Link { target: String, label: String },
    Organize { changes: Vec<Change>, lines: Vec<String> },
    /// A Pílula usa o app clicando por você, depois de aprovar.
    Task { id: String, name: String, goal: String },
}

/// Ferramenta MCP que espera a permissão da pessoa.
#[derive(Serialize, PartialEq, Debug)]
pub struct Call {
    pub id: String,
    pub server: String,
    pub tool: String,
    pub input: Value,
}

#[derive(Serialize, Debug, Default)]
pub struct Reply {
    pub text: String,
    pub actions: Vec<Action>,
    pub call: Option<Call>,
    /// Só vem quando há ferramenta MCP: é o que volta junto com o resultado.
    pub raw: Option<Value>,
    /// Todas as ferramentas pedidas nesta resposta, que precisam de resultado.
    pub pending: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    pub category: String,
    pub folder: Option<String>,
    pub favorite: bool,
}

/// O que a IA sabe: nomes, categorias e pastas dos apps, o modo, a hora e as ferramentas MCP.
pub struct Context {
    pub apps: Vec<App>,
    /// (id, nome)
    pub categories: Vec<(String, String)>,
    pub mode: Option<String>,
    pub clock: String,
    pub tools: Vec<mcp::Tool>,
}

impl Context {
    fn category_name(&self, id: &str) -> String {
        self.categories.iter().find(|(c, _)| c == id).map_or(id.into(), |(_, name)| name.clone())
    }

    fn category_id(&self, given: &str) -> Option<String> {
        let given = given.trim();
        self.categories
            .iter()
            .find(|(id, name)| id == given || name.eq_ignore_ascii_case(given))
            .map(|(id, _)| id.clone())
    }
}

// ---------- chave no cofre do Windows ----------

fn target(provider: Provider) -> Vec<u16> {
    let prefix = if crate::testing() { "IconApp (teste)" } else { "IconApp" };
    format!("{prefix}/{}\0", provider.id()).encode_utf16().collect()
}

pub fn save_key(provider: Provider, key: &str) -> Result<(), String> {
    let mut name = target(provider);
    let mut user: Vec<u16> = "IconApp\0".encode_utf16().collect();
    let blob = key.as_bytes();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.map_err(|e| format!("Não consegui guardar a chave: {e}"))
}

/// Para quem usa o programa instalado, a "chave" é onde ele está.
pub fn read_key(provider: Provider) -> Option<String> {
    if provider.is_cli() {
        return crate::cli::find(provider).map(|path| path.to_string_lossy().into_owned());
    }
    let name = target(provider);
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe { CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut found) }.ok()?;
    let key = unsafe {
        let credential = &*found;
        let bytes = std::slice::from_raw_parts(credential.CredentialBlob, credential.CredentialBlobSize as usize);
        let key = String::from_utf8(bytes.to_vec()).ok();
        CredFree(found as *const _);
        key
    };
    key.filter(|key| !key.is_empty())
}

pub fn forget_key(provider: Provider) {
    if provider.is_cli() {
        return;
    }
    let name = target(provider);
    let _ = unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) };
}

/// Só confere o formato: a chave é testada de verdade ao listar os modelos.
pub fn clean_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    let ok = (10..=500).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic());
    ok.then(|| key.to_string()).ok_or_else(|| "Essa chave não parece certa: confira se copiou inteira".into())
}

// ---------- modelos ----------

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .unwrap_or_default()
}

fn friendly(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 | 403 => "A chave foi recusada pelo serviço".into(),
        402 | 429 => "O serviço recusou por limite ou falta de crédito na sua conta".into(),
        404 => "O serviço não reconheceu esse endereço ou modelo".into(),
        code => format!("O serviço respondeu com erro {code}"),
    }
}

pub async fn models(provider: Provider, key: &str) -> Result<Vec<String>, String> {
    if provider.is_cli() {
        return Ok(crate::cli::models(provider));
    }
    let mut ids = match provider {
        Provider::Claude => {
            let client = Client::new(key).map_err(|e| e.to_string())?;
            let page = client.models().list(anthropic::types::models::ModelListParams::default()).await.map_err(claude_error)?;
            page.data.iter().map(|model| model.id.to_string()).collect::<Vec<_>>()
        }
        _ => {
            let response = http()
                .get(format!("{}/models", provider.base()))
                .bearer_auth(key)
                .send()
                .await
                .map_err(|_| "Sem conexão com o serviço".to_string())?;
            if !response.status().is_success() {
                return Err(friendly(response.status()));
            }
            let body: Value = response.json().await.map_err(|e| e.to_string())?;
            body["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|model| model["id"].as_str().map(String::from))
                .collect()
        }
    };
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn claude_error(error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    let lower = text.to_lowercase();
    if lower.contains("401") || lower.contains("authentication") {
        "A chave foi recusada pelo serviço".into()
    } else if lower.contains("credit") || lower.contains("429") || lower.contains("rate") {
        "O serviço recusou por limite ou falta de crédito na sua conta".into()
    } else {
        format!("O serviço respondeu com erro: {}", text.chars().take(200).collect::<String>())
    }
}


// ---------- conversa ----------

pub(crate) fn system(context: &Context) -> String {
    let modes: Vec<_> = MODES.iter().map(|(id, _)| *id).collect();
    let mut apps = String::new();
    for app in &context.apps {
        let mut line = format!("- {} (id {}, categoria {}", app.name, app.id, context.category_name(&app.category));
        if let Some(folder) = &app.folder {
            line.push_str(&format!(", pasta {folder}"));
        }
        if app.favorite {
            line.push_str(", favorito");
        }
        apps.push_str(&line);
        apps.push_str(")\n");
    }
    let categories: Vec<_> = context.categories.iter().map(|(_, name)| name.as_str()).collect();
    let extra = if context.tools.is_empty() {
        String::new()
    } else {
        "\nAs ferramentas com nome mcp__ vêm de programas que a pessoa instalou. Cada uma pede permissão: \
use só quando ajudar no pedido, uma por vez, e espere o resultado. Se a pessoa recusar, aceite e siga sem ela.\n"
            .into()
    };
    format!(
        "Você é a Pílula viva, o personagem do IconApp, um lançador de apps no topo da tela do Windows. \
Responda em português do Brasil, em poucas frases, com um tom simpático e direto. \
Você só sabe o que está abaixo e o que a pessoa contar ou mostrar. Não invente apps.\n\
Suas ferramentas só mostram botões: a pessoa decide se clica. Nunca diga que já fez algo.\n\
- open_app abre um app; open_apps abre vários juntos, para preparar uma atividade.\n\
- set_mode troca o modo da pílula.\n\
- open_link abre um site (https://) ou uma pasta do computador (caminho completo).\n\
- organize muda categoria, pasta, favorito ou nome dos apps. Explique as mudanças em poucas linhas antes.\n\
- use_app faz uma tarefa dentro de um app, clicando e escrevendo por ela (como buscar e tocar uma música), \
depois que a pessoa aprovar. Nunca para senhas, compras, pagamentos ou mensagens a outras pessoas.\n\
{extra}\
Agora: {}. Modo atual: {}. Modos possíveis: {} ou livre. Categorias: {}.\n\nApps:\n{apps}",
        context.clock,
        context.mode.as_deref().unwrap_or("livre"),
        modes.join(", "),
        categories.join(", "),
    )
}

/// Nome da ferramenta MCP para a IA: só letras, números, _ e -, até 64.
fn mcp_name(tool: &mcp::Tool) -> String {
    let clean = |s: &str| -> String {
        s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
    };
    format!("mcp__{}__{}", clean(&tool.server), clean(&tool.name)).chars().take(64).collect()
}

pub(crate) fn tools(context: &Context) -> Vec<(String, String, Value)> {
    let modes: Vec<_> = MODES.iter().map(|(id, _)| *id).chain(["livre"]).collect();
    let id = json!({"type": "string", "description": "O id do app, da lista"});
    let mut list = vec![
        (
            "open_app".into(),
            "Mostra um botão para abrir um dos apps cadastrados.".into(),
            json!({"type": "object", "properties": {"id": id}, "required": ["id"], "additionalProperties": false}),
        ),
        (
            "open_apps".into(),
            "Mostra um botão que abre vários apps cadastrados de uma vez.".into(),
            json!({"type": "object", "properties": {"ids": {"type": "array", "items": id, "minItems": 2, "maxItems": 8}}, "required": ["ids"], "additionalProperties": false}),
        ),
        (
            "set_mode".into(),
            "Mostra um botão para trocar o modo da pílula.".into(),
            json!({"type": "object", "properties": {"mode": {"type": "string", "enum": modes}}, "required": ["mode"], "additionalProperties": false}),
        ),
        (
            "open_link".into(),
            "Mostra um botão para abrir um site ou uma pasta.".into(),
            json!({"type": "object", "properties": {"target": {"type": "string", "description": "Endereço https:// ou caminho completo de uma pasta, como C:\\Users\\Nome\\Documents"}}, "required": ["target"], "additionalProperties": false}),
        ),
        (
            "organize".into(),
            "Mostra um resumo de mudanças nos apps e um botão para aplicar. Mande só os campos que mudam.".into(),
            json!({"type": "object", "properties": {"changes": {"type": "array", "maxItems": 60, "items": {
                "type": "object",
                "properties": {
                    "id": id,
                    "category": {"type": "string", "description": "Nome da categoria"},
                    "folder": {"type": "string", "description": "Nome da pasta dentro da categoria; vazio tira da pasta"},
                    "favorite": {"type": "boolean"},
                    "name": {"type": "string", "description": "Novo nome do app"}
                },
                "required": ["id"], "additionalProperties": false
            }}}, "required": ["changes"], "additionalProperties": false}),
        ),
        (
            "use_app".into(),
            "Mostra um botão para a Pílula fazer uma tarefa dentro de um app cadastrado, clicando e escrevendo nele. A pessoa aprova antes.".into(),
            json!({"type": "object", "properties": {"id": id, "goal": {"type": "string", "description": "O que fazer, em uma frase, como: buscar Bohemian Rhapsody e tocar"}}, "required": ["id", "goal"], "additionalProperties": false}),
        ),
    ];
    for tool in context.tools.iter().take(40) {
        let mut schema = tool.schema.clone();
        if schema.get("type").is_none() {
            schema["type"] = json!("object");
        }
        list.push((mcp_name(tool), tool.description.clone(), schema));
    }
    list
}

fn link(target: &str) -> Option<Action> {
    let target = target.trim();
    if target.len() > 2000 || target.chars().any(char::is_whitespace) && !Path::new(target).is_dir() {
        return None;
    }
    let lower = target.to_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let host = target.split('/').nth(2).unwrap_or(target);
        return (!host.is_empty()).then(|| Action::Link { target: target.into(), label: host.into() });
    }
    let path = Path::new(target);
    if path.is_absolute() && path.is_dir() {
        let label = path.file_name().map_or(target.into(), |n| n.to_string_lossy().to_string());
        return Some(Action::Link { target: target.into(), label });
    }
    None
}

fn organize(input: &Value, context: &Context) -> Option<Action> {
    let mut changes: Vec<Change> = Vec::new();
    let mut lines = Vec::new();
    for asked in input["changes"].as_array()?.iter().take(60) {
        let Some(app) = context.apps.iter().find(|a| Some(a.id.as_str()) == asked["id"].as_str()) else { continue };
        let before = changes.iter().position(|c| c.id == app.id);
        let mut change = before.map(|at| changes[at].clone()).unwrap_or(Change {
            id: app.id.clone(),
            name: app.name.clone(),
            category: app.category.clone(),
            folder: app.folder.clone(),
            favorite: app.favorite,
        });
        if let Some(name) = asked["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
            change.name = name.chars().take(80).collect();
        }
        if let Some(category) = asked["category"].as_str().and_then(|c| context.category_id(c)) {
            if category != change.category {
                change.folder = None;
            }
            change.category = category;
        }
        if let Some(folder) = asked["folder"].as_str() {
            let folder: String = folder.trim().chars().take(30).collect();
            change.folder = (!folder.is_empty()).then_some(folder);
        }
        if let Some(favorite) = asked["favorite"].as_bool() {
            change.favorite = favorite;
        }
        match before {
            Some(at) => changes[at] = change,
            None => changes.push(change),
        }
    }
    changes.retain(|c| {
        let app = context.apps.iter().find(|a| a.id == c.id).expect("veio da lista");
        let mut said = Vec::new();
        if c.name != app.name {
            said.push(format!("passa a se chamar {}", c.name));
        }
        if c.category != app.category {
            said.push(format!("vai para {}", context.category_name(&c.category)));
        }
        if c.folder != app.folder {
            said.push(match &c.folder {
                Some(folder) => format!("entra na pasta {folder}"),
                None => "sai da pasta".into(),
            });
        }
        if c.favorite != app.favorite {
            said.push(if c.favorite { "vira favorito".into() } else { "deixa de ser favorito".into() });
        }
        if !said.is_empty() {
            lines.push(format!("{} {}", app.name, said.join(", ")));
        }
        !said.is_empty()
    });
    (!changes.is_empty()).then_some(Action::Organize { changes, lines })
}

/// Só vira botão o que existe de verdade.
fn action(name: &str, input: &Value, context: &Context) -> Option<Action> {
    let app = |id: &str| context.apps.iter().find(|a| a.id == id);
    match name {
        "open_app" => {
            let app = app(input["id"].as_str()?)?;
            Some(Action::Open { id: app.id.clone(), name: app.name.clone() })
        }
        "open_apps" => {
            let mut found: Vec<&App> = input["ids"].as_array()?.iter().filter_map(|id| app(id.as_str()?)).collect();
            found.dedup_by(|a, b| a.id == b.id);
            found.truncate(8);
            match found.as_slice() {
                [] => None,
                [one] => Some(Action::Open { id: one.id.clone(), name: one.name.clone() }),
                many => Some(Action::OpenMany {
                    ids: many.iter().map(|a| a.id.clone()).collect(),
                    names: many.iter().map(|a| a.name.clone()).collect(),
                }),
            }
        }
        "set_mode" => {
            let mode = input["mode"].as_str()?;
            if mode == "livre" {
                return Some(Action::Mode { mode: None });
            }
            MODES.iter().any(|(id, _)| *id == mode).then(|| Action::Mode { mode: Some(mode.into()) })
        }
        "open_link" => link(input["target"].as_str()?),
        "organize" => organize(input, context),
        "use_app" => {
            let app = app(input["id"].as_str()?)?;
            let goal: String = input["goal"].as_str()?.trim().chars().take(200).collect();
            (!goal.is_empty()).then(|| Action::Task { id: app.id.clone(), name: app.name.clone(), goal })
        }
        _ => None,
    }
}

/// Junta o que a IA pediu: botões, no máximo uma ferramenta MCP e os ids que pedem resultado.
pub(crate) fn read_calls(calls: Vec<(String, String, Value)>, context: &Context, reply: &mut Reply) {
    for (id, name, input) in calls {
        reply.pending.push(id.clone());
        if let Some(tool) = context.tools.iter().find(|t| mcp_name(t) == name) {
            if reply.call.is_none() {
                let input = if input.is_object() { input } else { json!({}) };
                reply.call = Some(Call { id, server: tool.server.clone(), tool: tool.name.clone(), input });
            }
        } else if let Some(action) = action(&name, &input, context) {
            if !reply.actions.contains(&action) {
                reply.actions.push(action);
            }
        }
    }
}

pub(crate) fn finish(mut reply: Reply) -> Reply {
    reply.text = match reply.text.trim() {
        "" if reply.actions.is_empty() && reply.call.is_none() => "Não consegui responder agora. Tente de novo?".into(),
        "" if reply.call.is_some() => "Preciso da sua permissão:".into(),
        "" => "Deixei aqui embaixo:".into(),
        text => text.into(),
    };
    if reply.call.is_none() {
        // Sem ferramenta esperando, a próxima mensagem vai só como texto.
        reply.raw = None;
        reply.pending.clear();
    }
    reply
}

/// Até 24 mensagens, começando sempre por uma mensagem da pessoa.
fn recent(history: &[Turn]) -> &[Turn] {
    let mut start = history.len().saturating_sub(24);
    while history.get(start).is_some_and(|turn| turn.role != "user") {
        start += 1;
    }
    &history[start..]
}

/// A imagem só vai na última mensagem da pessoa: nas antigas ela já foi respondida.
fn last_user(history: &[Turn]) -> Option<usize> {
    history.iter().rposition(|turn| turn.role == "user")
}

fn raw_for(turn: &Turn, provider: Provider) -> Option<&Value> {
    let raw = turn.raw.as_ref()?;
    (raw["provider"].as_str() == Some(provider.id())).then(|| &raw["message"])
}

pub async fn chat(
    provider: Provider,
    model: &str,
    key: &str,
    history: &[Turn],
    context: &Context,
) -> Result<Reply, String> {
    let history = recent(history);
    if history.is_empty() {
        return Err("Escreva alguma coisa primeiro".into());
    }
    match provider {
        Provider::Claude => chat_claude(model, key, history, context).await,
        p if p.is_cli() => crate::cli::chat(p, key, model, history, context).await,
        _ => chat_openai(provider, model, key, history, context).await,
    }
}

/// Um pedido simples, sem ferramentas e sem histórico: usado para traduzir a tela.
pub async fn complete(provider: Provider, model: &str, key: &str, system: &str, user: &str) -> Result<String, String> {
    match provider {
        p if p.is_cli() => crate::cli::complete(p, key, model, system, user).await,
        Provider::Claude => {
            let client = Client::new(key).map_err(|e| e.to_string())?;
            let message = BetaMessageParam::from_raw(json!({"role": "user", "content": user}));
            let mut params = MessageCreateParams::new(model, vec![message], 16000)
                .system(system.to_string())
                .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low));
            if model.starts_with("claude-opus-5") || model.starts_with("claude-sonnet-5-5") || model.starts_with("claude-fable") {
                params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
            }
            let reply = client.beta().messages().create(params).await.map_err(claude_error)?;
            if reply.stop_reason == Some(BetaStopReason::Refusal) {
                return Err("O serviço recusou traduzir esse texto".into());
            }
            let start = reply.content.iter().rposition(|block| block.kind() == "fallback").map_or(0, |at| at + 1);
            let mut text = String::new();
            for block in &reply.content[start..] {
                if block.kind() == "text" {
                    let value = serde_json::to_value(block).unwrap_or_default();
                    text.push_str(value["text"].as_str().unwrap_or_default());
                }
            }
            Ok(text)
        }
        _ => {
            let response = http()
                .post(format!("{}/chat/completions", provider.base()))
                .bearer_auth(key)
                .json(&json!({"model": model, "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": user}
                ]}))
                .send()
                .await
                .map_err(|_| "Sem conexão com o serviço".to_string())?;
            if !response.status().is_success() {
                return Err(friendly(response.status()));
            }
            let body: Value = response.json().await.map_err(|e| e.to_string())?;
            Ok(body["choices"][0]["message"]["content"].as_str().unwrap_or_default().to_string())
        }
    }
}

fn claude_messages(history: &[Turn]) -> Vec<Value> {
    let last = last_user(history);
    let mut messages = Vec::new();
    // Resultados sem a chamada guardada viram texto.
    let mut matched = false;
    for (at, turn) in history.iter().enumerate() {
        match turn.role.as_str() {
            "assistant" => {
                if let Some(content) = raw_for(turn, Provider::Claude) {
                    messages.push(json!({"role": "assistant", "content": content}));
                    matched = true;
                } else if !turn.text.trim().is_empty() {
                    messages.push(json!({"role": "assistant", "content": turn.text}));
                    matched = false;
                }
            }
            "tool" if matched => {
                let results: Vec<_> = turn
                    .results
                    .iter()
                    .map(|r| json!({"type": "tool_result", "tool_use_id": r.id, "content": r.text}))
                    .collect();
                messages.push(json!({"role": "user", "content": results}));
                matched = false;
            }
            "tool" => {
                let text: Vec<_> = turn.results.iter().map(|r| r.text.as_str()).collect();
                messages.push(json!({"role": "user", "content": format!("Resultado: {}", text.join("\n"))}));
            }
            _ => {
                let mut content = Vec::new();
                if let Some(image) = turn.image.as_ref().filter(|_| Some(at) == last) {
                    content.push(json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": image}}));
                }
                let text = if turn.text.trim().is_empty() { "Veja a minha tela." } else { turn.text.as_str() };
                content.push(json!({"type": "text", "text": text}));
                messages.push(json!({"role": "user", "content": content}));
                matched = false;
            }
        }
    }
    messages
}

async fn chat_claude(model: &str, key: &str, history: &[Turn], context: &Context) -> Result<Reply, String> {
    let client = Client::new(key).map_err(|e| e.to_string())?;
    let messages: Vec<_> = claude_messages(history).into_iter().map(BetaMessageParam::from_raw).collect();
    let mut params = MessageCreateParams::new(model, messages, 16000)
        .system(system(context))
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low));
    // Se o modelo recusar, o próprio serviço tenta outro.
    if model.starts_with("claude-opus-5") || model.starts_with("claude-sonnet-5-5") || model.starts_with("claude-fable") {
        params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
    }
    for (name, description, schema) in tools(context) {
        let Ok(schema) = BetaToolInputSchema::try_from(schema) else { continue };
        params = params.add_tool(BetaTool::new(name, schema).description(description));
    }
    let reply = client.beta().messages().create(params).await.map_err(claude_error)?;
    if reply.stop_reason == Some(BetaStopReason::Refusal) {
        return Ok(finish(Reply { text: "Prefiro não responder a isso. Posso ajudar com seus apps?".into(), ..Default::default() }));
    }
    // O que veio antes de uma troca de modelo é de quem recusou.
    let start = reply.content.iter().rposition(|block| block.kind() == "fallback").map_or(0, |at| at + 1);
    let mut out = Reply::default();
    let mut kept = Vec::new();
    let mut calls = Vec::new();
    for block in &reply.content[start..] {
        let value = serde_json::to_value(block).unwrap_or_default();
        match block.kind() {
            "text" => {
                let text = value["text"].as_str().unwrap_or_default();
                out.text.push_str(text);
                if !text.trim().is_empty() {
                    kept.push(value);
                }
            }
            "tool_use" => {
                calls.push((
                    value["id"].as_str().unwrap_or_default().to_string(),
                    value["name"].as_str().unwrap_or_default().to_string(),
                    value["input"].clone(),
                ));
                kept.push(value);
            }
            "thinking" | "redacted_thinking" => kept.push(value),
            _ => {}
        }
    }
    read_calls(calls, context, &mut out);
    out.raw = Some(json!({"provider": "claude", "message": kept}));
    Ok(finish(out))
}

fn openai_messages(history: &[Turn], context: &Context) -> Vec<Value> {
    let last = last_user(history);
    let mut messages = vec![json!({"role": "system", "content": system(context)})];
    let mut matched = false;
    for (at, turn) in history.iter().enumerate() {
        match turn.role.as_str() {
            "assistant" => {
                if let Some(message) = raw_for(turn, Provider::Openai).or_else(|| raw_for(turn, Provider::Opencode)) {
                    messages.push(message.clone());
                    matched = true;
                } else if !turn.text.trim().is_empty() {
                    messages.push(json!({"role": "assistant", "content": turn.text}));
                    matched = false;
                }
            }
            "tool" if matched => {
                for result in &turn.results {
                    messages.push(json!({"role": "tool", "tool_call_id": result.id, "content": result.text}));
                }
                matched = false;
            }
            "tool" => {
                let text: Vec<_> = turn.results.iter().map(|r| r.text.as_str()).collect();
                messages.push(json!({"role": "user", "content": format!("Resultado: {}", text.join("\n"))}));
            }
            _ => {
                let text = if turn.text.trim().is_empty() { "Veja a minha tela." } else { turn.text.as_str() };
                match turn.image.as_ref().filter(|_| Some(at) == last) {
                    Some(image) => messages.push(json!({"role": "user", "content": [
                        {"type": "text", "text": text},
                        {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image}")}}
                    ]})),
                    None => messages.push(json!({"role": "user", "content": text})),
                }
                matched = false;
            }
        }
    }
    messages
}

async fn chat_openai(
    provider: Provider,
    model: &str,
    key: &str,
    history: &[Turn],
    context: &Context,
) -> Result<Reply, String> {
    let tools: Vec<_> = tools(context)
        .into_iter()
        .map(|(name, description, parameters)| {
            json!({"type": "function", "function": {"name": name, "description": description, "parameters": parameters}})
        })
        .collect();
    let response = http()
        .post(format!("{}/chat/completions", provider.base()))
        .bearer_auth(key)
        .json(&json!({"model": model, "messages": openai_messages(history, context), "tools": tools}))
        .send()
        .await
        .map_err(|_| "Sem conexão com o serviço".to_string())?;
    if !response.status().is_success() {
        let status = response.status();
        let has_image = last_user(history).and_then(|at| history[at].image.as_ref()).is_some();
        if has_image && status.as_u16() == 400 {
            return Err("Esse modelo não aceitou a imagem: tente outro modelo".into());
        }
        return Err(friendly(status));
    }
    let body: Value = response.json().await.map_err(|e| e.to_string())?;
    Ok(read_openai(&body, provider, context))
}

fn read_openai(body: &Value, provider: Provider, context: &Context) -> Reply {
    let message = &body["choices"][0]["message"];
    let mut out = Reply { text: message["content"].as_str().unwrap_or_default().to_string(), ..Default::default() };
    let calls = message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|call| {
            let function = &call["function"];
            let input = function["arguments"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
            (
                call["id"].as_str().unwrap_or_default().to_string(),
                function["name"].as_str().unwrap_or_default().to_string(),
                input,
            )
        })
        .collect();
    read_calls(calls, context, &mut out);
    let mut kept = message.clone();
    kept["role"] = json!("assistant");
    out.raw = Some(json!({"provider": provider.id(), "message": kept}));
    finish(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            apps: vec![
                App { id: "a1".into(), name: "Factorio".into(), category: "jogos".into(), folder: None, favorite: false },
                App { id: "a2".into(), name: "Brave".into(), category: "jogos".into(), folder: Some("Velhos".into()), favorite: true },
            ],
            categories: vec![("jogos".into(), "Jogos".into()), ("trabalho".into(), "Trabalho".into())],
            mode: None,
            clock: "sábado, 20:00".into(),
            tools: vec![mcp::Tool {
                server: "agenda".into(),
                name: "criar evento".into(),
                description: "Cria um evento".into(),
                schema: json!({"type": "object"}),
            }],
        }
    }

    #[test]
    fn only_real_apps_and_modes_become_buttons() {
        let c = context();
        assert_eq!(
            action("open_app", &json!({"id": "a1"}), &c),
            Some(Action::Open { id: "a1".into(), name: "Factorio".into() })
        );
        assert_eq!(action("open_app", &json!({"id": "x"}), &c), None);
        assert_eq!(action("set_mode", &json!({"mode": "jogar"}), &c), Some(Action::Mode { mode: Some("jogar".into()) }));
        assert_eq!(action("set_mode", &json!({"mode": "livre"}), &c), Some(Action::Mode { mode: None }));
        assert_eq!(action("set_mode", &json!({"mode": "dormir"}), &c), None);
        assert_eq!(action("apagar_tudo", &json!({}), &c), None);
        assert_eq!(
            action("use_app", &json!({"id": "a2", "goal": " buscar gatos "}), &c),
            Some(Action::Task { id: "a2".into(), name: "Brave".into(), goal: "buscar gatos".into() })
        );
        assert_eq!(action("use_app", &json!({"id": "a2", "goal": " "}), &c), None);
        assert_eq!(action("use_app", &json!({"id": "x", "goal": "algo"}), &c), None);
        assert_eq!(
            action("open_apps", &json!({"ids": ["a1", "x", "a2"]}), &c),
            Some(Action::OpenMany { ids: vec!["a1".into(), "a2".into()], names: vec!["Factorio".into(), "Brave".into()] })
        );
    }

    #[test]
    fn links_must_be_sites_or_real_folders() {
        let c = context();
        let temp = std::env::temp_dir();
        assert!(matches!(action("open_link", &json!({"target": "https://opencode.ai/docs"}), &c), Some(Action::Link { label, .. }) if label == "opencode.ai"));
        assert!(action("open_link", &json!({"target": temp.to_string_lossy()}), &c).is_some());
        for bad in ["file:///C:/Windows/System32/cmd.exe", "C:\\Windows\\System32\\cmd.exe", "javascript:alert(1)", "pasta-relativa", "C:\\nao\\existe\\mesmo"] {
            assert_eq!(action("open_link", &json!({"target": bad}), &c), None, "{bad}");
        }
    }

    #[test]
    fn organizing_lists_only_real_changes() {
        let c = context();
        let input = json!({"changes": [
            {"id": "a1", "folder": "Fábricas", "favorite": true},
            {"id": "a2", "category": "trabalho"},
            {"id": "a2", "favorite": true},
            {"id": "inventado", "favorite": true},
            {"id": "a1", "category": "Categoria que não existe"}
        ]});
        let Some(Action::Organize { changes, lines }) = action("organize", &input, &c) else { panic!() };
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[1], Change { id: "a2".into(), name: "Brave".into(), category: "trabalho".into(), folder: None, favorite: true });
        assert_eq!(lines, ["Factorio entra na pasta Fábricas, vira favorito", "Brave vai para Trabalho, sai da pasta"]);
        assert_eq!(action("organize", &json!({"changes": [{"id": "a1", "favorite": false}]}), &c), None);
    }

    #[test]
    fn mcp_tools_wait_for_permission_and_come_back() {
        let c = context();
        let body = json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
            {"id": "c1", "type": "function", "function": {"name": "mcp__agenda__criar_evento", "arguments": "{\"titulo\":\"x\"}"}},
            {"id": "c2", "type": "function", "function": {"name": "open_app", "arguments": "{\"id\":\"a1\"}"}},
            {"id": "c3", "type": "function", "function": {"name": "open_app", "arguments": "não é json"}}
        ]}}]});
        let reply = read_openai(&body, Provider::Openai, &c);
        assert_eq!(reply.call.as_ref().map(|c| (c.server.as_str(), c.tool.as_str())), Some(("agenda", "criar evento")));
        assert_eq!(reply.pending, ["c1", "c2", "c3"]);
        assert_eq!(reply.actions.len(), 1);
        assert_eq!(reply.text, "Preciso da sua permissão:");

        let history = vec![
            Turn { role: "user".into(), text: "marca".into(), image: Some("AAAA".into()), ..Default::default() },
            Turn { role: "assistant".into(), raw: reply.raw.clone(), ..Default::default() },
            Turn {
                role: "tool".into(),
                results: reply.pending.iter().map(|id| ToolResult { id: id.clone(), text: "ok".into() }).collect(),
                ..Default::default()
            },
        ];
        let sent = openai_messages(&history, &c);
        assert_eq!(sent.len(), 6);
        assert_eq!(sent[1]["content"][1]["type"], "image_url");
        assert_eq!(sent[2]["tool_calls"][0]["id"], "c1");
        assert_eq!(sent[3]["tool_call_id"], "c1");
        // O Claude não recebe a resposta guardada de outro serviço: vira texto.
        let claude = claude_messages(&history);
        assert_eq!(claude.len(), 2);
        assert_eq!(claude[0]["content"][0]["type"], "image");
        assert_eq!(claude[1]["content"], "Resultado: ok\nok\nok");
    }

    #[test]
    fn claude_gets_tool_results_after_its_own_call() {
        let raw = json!({"provider": "claude", "message": [
            {"type": "thinking", "thinking": "", "signature": "s"},
            {"type": "tool_use", "id": "t1", "name": "mcp__agenda__criar_evento", "input": {}}
        ]});
        let history = vec![
            Turn { role: "user".into(), text: "antiga".into(), image: Some("AAAA".into()), ..Default::default() },
            Turn { role: "assistant".into(), text: "certo".into(), ..Default::default() },
            Turn { role: "user".into(), text: "marca".into(), ..Default::default() },
            Turn { role: "assistant".into(), raw: Some(raw), ..Default::default() },
            Turn { role: "tool".into(), results: vec![ToolResult { id: "t1".into(), text: "feito".into() }], ..Default::default() },
        ];
        let sent = claude_messages(&history);
        assert_eq!(sent.len(), 5);
        assert_eq!(sent[0]["content"].as_array().unwrap().len(), 1, "imagem antiga não volta");
        assert_eq!(sent[3]["content"][1]["id"], "t1");
        assert_eq!(sent[4]["content"][0]["tool_use_id"], "t1");
    }

    #[test]
    fn history_starts_with_the_person_and_is_short() {
        let turns: Vec<Turn> = (0..30)
            .map(|i| Turn { role: if i % 2 == 0 { "user".into() } else { "assistant".into() }, text: i.to_string(), ..Default::default() })
            .collect();
        let kept = recent(&turns);
        assert!(kept.len() <= 24 && kept[0].role == "user");
        assert!(clean_key("  sk-abc123456789  ").is_ok());
        assert!(clean_key("curta").is_err() && clean_key("com espaço no meio 123").is_err());
        assert_eq!(mcp_name(&context().tools[0]), "mcp__agenda__criar_evento");
    }

    #[test]
    fn keeps_the_key_in_the_windows_vault() {
        // Em modo de teste, o nome no cofre é separado do app de verdade.
        unsafe { std::env::set_var("ICONAPP_DATA_DIR", std::env::temp_dir()) };
        let provider = Provider::Opencode;
        save_key(provider, "chave-de-teste-123").unwrap();
        assert_eq!(read_key(provider).as_deref(), Some("chave-de-teste-123"));
        forget_key(provider);
        assert_eq!(read_key(provider), None);
    }
}
