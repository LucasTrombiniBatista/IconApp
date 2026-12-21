//! Conversa usando o login que a pessoa já tem no Claude Code ou no Codex.
//! O IconApp chama o programa instalado numa pasta vazia, sem ferramentas próprias
//! (o Codex fica em modo só leitura), e pede a resposta num JSON fixo. As ações
//! continuam virando botões, como com a chave de API.

use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::ai::{self, Context, Provider, Reply, Turn};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const DEFAULT: &str = "padrão";

/// Onde o programa está instalado, se estiver.
pub fn find(provider: Provider) -> Option<PathBuf> {
    if crate::testing() {
        let name = if provider == Provider::Codex { "ICONAPP_CLI_CODEX" } else { "ICONAPP_CLI_CLAUDE" };
        if let Ok(path) = std::env::var(name) {
            return Some(PathBuf::from(path));
        }
    }
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let exe = if provider == Provider::Codex { "codex.exe" } else { "claude.exe" };
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        places.extend(std::env::split_paths(&path).map(|dir| dir.join(exe)));
    }
    if provider == Provider::Codex {
        // O app do Codex da Microsoft Store traz o programa dentro dele.
        if let Some(apps) = env("ProgramFiles").map(|p| p.join("WindowsApps")) {
            if let Ok(entries) = std::fs::read_dir(&apps) {
                let mut found: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("OpenAI.Codex_")))
                    .map(|p| p.join("app").join("resources").join(exe))
                    .collect();
                found.sort();
                places.extend(found.into_iter().rev());
            }
        }
        if let Some(npm) = env("APPDATA").map(|p| p.join("npm")) {
            places.push(npm.join("node_modules").join("@openai").join("codex").join("bin").join(exe));
        }
    } else {
        if let Some(home) = env("USERPROFILE") {
            places.push(home.join(".local").join("bin").join(exe));
        }
        if let Some(npm) = env("APPDATA").map(|p| p.join("npm")) {
            places.push(npm.join("node_modules").join("@anthropic-ai").join("claude-code").join("bin").join(exe));
        }
    }
    places.into_iter().find(|p| p.is_file())
}

pub fn models(provider: Provider) -> Vec<String> {
    let list: &[&str] = if provider == Provider::Codex { &[DEFAULT] } else { &[DEFAULT, "opus", "sonnet", "haiku"] };
    list.iter().map(|m| m.to_string()).collect()
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "text": {"type": "string"},
            "calls": {"type": "array", "items": {
                "type": "object",
                "properties": {"name": {"type": "string"}, "input": {"type": "string"}},
                "required": ["name", "input"],
                "additionalProperties": false
            }}
        },
        "required": ["text", "calls"],
        "additionalProperties": false
    })
}

/// Tudo num texto só: as regras, as ferramentas e a conversa até agora.
fn prompt(provider: Provider, history: &[Turn], context: &Context) -> String {
    let mut out = ai::system(context);
    out.push_str(
        "\nVocê está dentro do IconApp e não tem outras ferramentas: não rode comandos nem leia arquivos. \
Responda só com o JSON pedido. Em \"text\" vai o que você diz à pessoa. Em \"calls\" vão as ferramentas \
abaixo que você quer usar, cada uma com \"name\" e \"input\" (o JSON dos parâmetros, como texto). \
Sem ferramenta, mande \"calls\": [].\n\nFerramentas:\n",
    );
    for (name, description, parameters) in ai::tools(context) {
        out.push_str(&format!("- {name}: {description} Parâmetros: {parameters}\n"));
    }
    out.push_str("\nConversa até agora:\n");
    let last = history.iter().rposition(|turn| turn.role == "user");
    for (at, turn) in history.iter().enumerate() {
        match turn.role.as_str() {
            "assistant" => {
                out.push_str(&format!("Você: {}\n", turn.text.trim()));
                let raw = turn.raw.as_ref().filter(|r| r["provider"].as_str() == Some(provider.id()));
                for call in raw.and_then(|r| r["message"]["calls"].as_array()).into_iter().flatten() {
                    out.push_str(&format!("Você chamou {} (id {}) com {}\n", call["name"], call["id"], call["input"]));
                }
            }
            "tool" => {
                for result in &turn.results {
                    out.push_str(&format!("Resultado da ferramenta {}: {}\n", result.id, result.text));
                }
            }
            _ => {
                let text = if turn.text.trim().is_empty() { "Veja a minha tela." } else { turn.text.trim() };
                out.push_str(&format!("Pessoa: {text}\n"));
                if turn.image.is_some() && Some(at) == last && provider != Provider::Codex {
                    out.push_str("(A pessoa mandou uma foto da tela, mas este modo não recebe imagens: diga isso.)\n");
                }
            }
        }
    }
    out
}

/// Pasta vazia onde o programa roda, longe dos arquivos da pessoa.
fn workdir() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("iconapp-conversa");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn run(mut command: Command, input: &str, limit: Duration) -> Result<(bool, String, String), String> {
    use std::os::windows::process::CommandExt;
    let mut child = command
        .current_dir(workdir()?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Não consegui abrir o programa ({e}). Ele ainda está instalado?"))?;
    let mut stdin = child.stdin.take().ok_or("Sem entrada")?;
    let input = input.to_string();
    std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let reader = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = reader(Box::new(child.stdout.take().ok_or("Sem saída")?));
    let err = reader(Box::new(child.stderr.take().ok_or("Sem saída")?));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("O programa demorou demais para responder. Tente de novo?".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    Ok((status.success(), out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}

fn login_error(provider: Provider, text: &str) -> String {
    let lower = text.to_lowercase();
    let name = if provider == Provider::Codex { "Codex" } else { "Claude Code" };
    if lower.contains("login") || lower.contains("log in") || lower.contains("not logged") || lower.contains("auth") {
        format!("O {name} não está logado. Abra o {name} uma vez, entre na sua conta e tente de novo")
    } else if lower.contains("limit") || lower.contains("quota") {
        format!("O seu plano chegou ao limite de uso do {name} por agora")
    } else {
        let line = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("sem detalhes");
        format!("O {name} não respondeu: {}", line.chars().take(160).collect::<String>())
    }
}

/// Manda o texto e devolve a resposta: o JSON pedido, se houver schema.
fn ask(provider: Provider, path: &str, model: &str, text: &str, structured: bool, image: Option<&str>) -> Result<String, String> {
    let limit = Duration::from_secs(if provider == Provider::Codex { 240 } else { 180 });
    let model = (model != DEFAULT && !model.is_empty()).then_some(model);
    match provider {
        Provider::Codex => {
            let dir = workdir()?;
            let id = format!("{}-{}", std::process::id(), rand_part());
            let schema_file = dir.join(format!("schema-{id}.json"));
            let out_file = dir.join(format!("resposta-{id}.txt"));
            let image_file = dir.join(format!("tela-{id}.png"));
            let mut command = Command::new(path);
            command.args(["exec", "--skip-git-repo-check", "--ephemeral", "--sandbox", "read-only", "--ignore-user-config", "--ignore-rules", "--color", "never"]);
            command.arg("-o").arg(&out_file);
            if structured {
                std::fs::write(&schema_file, schema().to_string()).map_err(|e| e.to_string())?;
                command.arg("--output-schema").arg(&schema_file);
            }
            if let Some(model) = model {
                command.args(["-m", model]);
            }
            if let Some(image) = image {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD.decode(image).map_err(|e| e.to_string())?;
                std::fs::write(&image_file, bytes).map_err(|e| e.to_string())?;
                command.arg("-i").arg(&image_file);
            }
            command.arg("-");
            let result = run(command, text, limit);
            let answer = std::fs::read_to_string(&out_file).unwrap_or_default();
            for file in [&schema_file, &out_file, &image_file] {
                let _ = std::fs::remove_file(file);
            }
            let (ok, out, err) = result?;
            if !ok || answer.trim().is_empty() {
                return Err(login_error(provider, &format!("{out}\n{err}")));
            }
            Ok(answer)
        }
        _ => {
            let mut command = Command::new(path);
            command.args(["-p", "--output-format", "json", "--tools", "", "--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands"]);
            if structured {
                command.arg("--json-schema").arg(schema().to_string());
            }
            if let Some(model) = model {
                command.args(["--model", model]);
            }
            let (_, out, err) = run(command, text, limit)?;
            let body: Value = serde_json::from_str(out.trim()).map_err(|_| login_error(provider, &format!("{out}\n{err}")))?;
            if body["is_error"].as_bool() == Some(true) {
                return Err(login_error(provider, body["result"].as_str().unwrap_or(&err)));
            }
            if structured && body["structured_output"].is_object() {
                return Ok(body["structured_output"].to_string());
            }
            Ok(body["result"].as_str().unwrap_or_default().to_string())
        }
    }
}

fn rand_part() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// Lê o JSON da resposta e transforma em texto e botões.
pub fn read(answer: &str, provider: Provider, context: &Context) -> Reply {
    let start = answer.find('{').unwrap_or(0);
    let end = answer.rfind('}').map_or(answer.len(), |at| at + 1);
    let body: Value = serde_json::from_str(answer.get(start..end).unwrap_or_default())
        .unwrap_or_else(|_| json!({"text": answer.trim(), "calls": []}));
    let mut out = Reply { text: body["text"].as_str().unwrap_or_default().to_string(), ..Default::default() };
    let mut kept = Vec::new();
    let calls = body["calls"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(at, call)| {
            let input = match &call["input"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                other => other.clone(),
            };
            let id = format!("cli-{}-{at}", rand_part() % 1_000_000);
            let name = call["name"].as_str().unwrap_or_default().to_string();
            kept.push(json!({"id": id, "name": name, "input": input}));
            (id, name, input)
        })
        .collect();
    ai::read_calls(calls, context, &mut out);
    out.raw = Some(json!({"provider": provider.id(), "message": {"calls": kept}}));
    ai::finish(out)
}

pub async fn chat(provider: Provider, path: &str, model: &str, history: &[Turn], context: &Context) -> Result<Reply, String> {
    let text = prompt(provider, history, context);
    let image = history
        .iter()
        .rposition(|turn| turn.role == "user")
        .and_then(|at| history[at].image.clone())
        .filter(|_| provider == Provider::Codex);
    let (path, model) = (path.to_string(), model.to_string());
    let answer = tauri::async_runtime::spawn_blocking(move || ask(provider, &path, &model, &text, true, image.as_deref()))
        .await
        .map_err(|e| e.to_string())??;
    Ok(read(&answer, provider, context))
}

pub async fn complete(provider: Provider, path: &str, model: &str, system: &str, user: &str) -> Result<String, String> {
    let text = format!("{system}\n\nResponda só com o resultado, sem comentários e sem rodar comandos.\n\n{user}");
    let (path, model) = (path.to_string(), model.to_string());
    tauri::async_runtime::spawn_blocking(move || ask(provider, &path, &model, &text, false, None))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            apps: vec![ai::App { id: "sp".into(), name: "Spotify".into(), category: "musica".into(), folder: None, favorite: false }],
            categories: vec![("musica".into(), "Música".into())],
            mode: None,
            clock: "segunda, 10h".into(),
            tools: Vec::new(),
        }
    }

    #[test]
    fn calls_become_buttons_and_text_stays() {
        let answer = r#"{"text":"Abrindo?","calls":[{"name":"open_app","input":"{\"id\":\"sp\"}"},{"name":"open_app","input":"{\"id\":\"nada\"}"}]}"#;
        let reply = read(answer, Provider::ClaudeCode, &context());
        assert_eq!(reply.text, "Abrindo?");
        assert_eq!(reply.actions, vec![ai::Action::Open { id: "sp".into(), name: "Spotify".into() }]);
        assert!(reply.raw.is_none(), "sem MCP não precisa guardar nada");
    }

    #[test]
    fn plain_text_still_answers() {
        let reply = read("Oi! Tudo bem?", Provider::Codex, &context());
        assert_eq!(reply.text, "Oi! Tudo bem?");
        assert!(reply.actions.is_empty());
    }

    #[test]
    fn prompt_lists_tools_and_history() {
        let history = vec![Turn { role: "user".into(), text: "abre o spotify".into(), ..Default::default() }];
        let text = prompt(Provider::ClaudeCode, &history, &context());
        assert!(text.contains("open_app"));
        assert!(text.contains("Pessoa: abre o spotify"));
        assert!(text.contains("Spotify (id sp"));
    }

    /// Chama os programas de verdade: cargo test --lib real_ -- --ignored
    #[test]
    #[ignore]
    fn real_programs_answer_with_buttons() {
        for (provider, model) in [(Provider::ClaudeCode, "haiku"), (Provider::Codex, DEFAULT)] {
            let path = find(provider).expect("programa instalado");
            let history = vec![Turn { role: "user".into(), text: "abre o spotify".into(), ..Default::default() }];
            let reply = tauri::async_runtime::block_on(chat(provider, path.to_str().unwrap(), model, &history, &context())).unwrap();
            println!("{provider:?}: {} {:?}", reply.text, reply.actions);
            assert_eq!(reply.actions, vec![ai::Action::Open { id: "sp".into(), name: "Spotify".into() }]);
        }
    }
}
