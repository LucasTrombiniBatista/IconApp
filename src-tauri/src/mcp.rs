//! Servidores MCP que a pessoa cadastra. O IconApp é o cliente: abre o programa,
//! conversa por stdin/stdout (JSON-RPC, uma mensagem por linha) e só chama uma
//! ferramenta depois que a pessoa clica em "Permitir".

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Mutex,
        mpsc::{Receiver, channel},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    },
};
use serde_json::{Value, json};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub server: String,
    pub name: String,
    pub description: String,
    pub schema: Value,
}

struct Connection {
    command: (String, Vec<String>),
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    next: u64,
    tools: Vec<Tool>,
    /// Fechar o grupo fecha o cmd e tudo que ele abriu.
    group: Option<Group>,
}

struct Group(HANDLE);

// O handle só é usado para fechar, de qualquer thread.
unsafe impl Send for Group {}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn group(child: &Child) -> Option<Group> {
    use std::os::windows::io::AsRawHandle;
    unsafe {
        let job = Group(CreateJobObjectW(None, None).ok()?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .ok()?;
        AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())).ok()?;
        Some(job)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.child.kill();
        self.group.take();
    }
}

static OPEN: Mutex<Option<HashMap<String, Connection>>> = Mutex::new(None);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Nome curto e sem símbolos, que serve também no nome da ferramenta para a IA.
pub fn clean_name(name: &str) -> Result<String, String> {
    let name: String = name
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let name = name.trim_matches('-').chars().take(20).collect::<String>();
    (!name.is_empty()).then_some(name).ok_or_else(|| "Dê um nome ao servidor".into())
}

/// Separa o comando como no terminal, respeitando aspas.
pub fn split_command(line: &str) -> Result<(String, Vec<String>), String> {
    let mut parts = Vec::new();
    let (mut part, mut quoted, mut any) = (String::new(), false, false);
    for c in line.trim().chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !part.is_empty() {
                    parts.push(std::mem::take(&mut part));
                }
                any = false;
            }
            c => part.push(c),
        }
    }
    if quoted {
        return Err("Falta fechar as aspas no comando".into());
    }
    if any || !part.is_empty() {
        parts.push(part);
    }
    let mut parts = parts.into_iter();
    let command = parts.next().filter(|c| !c.is_empty()).ok_or("Escreva o comando que abre o servidor")?;
    Ok((command, parts.collect()))
}

fn start(server: &Server) -> Result<Connection, String> {
    // Pelo cmd, para achar npx, uvx e outros scripts como no terminal.
    let mut child = Command::new("cmd")
        .arg("/D")
        .arg("/C")
        .arg(&server.command)
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Não consegui abrir o servidor {}: {e}", server.name))?;
    let group = group(&child);
    let input = child.stdin.take().ok_or("Sem entrada")?;
    let output = child.stdout.take().ok_or("Sem saída")?;
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let mut connection = Connection {
        command: (server.command.clone(), server.args.clone()),
        child,
        input,
        lines,
        next: 1,
        tools: Vec::new(),
        group,
    };
    connection.request(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "IconApp", "version": env!("CARGO_PKG_VERSION")}
        }),
        Duration::from_secs(60),
    )?;
    connection.notify("notifications/initialized")?;
    let mut cursor: Option<String> = None;
    loop {
        let params = cursor.as_ref().map_or(json!({}), |c| json!({"cursor": c}));
        let page = connection.request("tools/list", params, Duration::from_secs(30))?;
        for tool in page["tools"].as_array().into_iter().flatten() {
            let Some(name) = tool["name"].as_str() else { continue };
            connection.tools.push(Tool {
                server: server.name.clone(),
                name: name.into(),
                description: tool["description"].as_str().unwrap_or_default().chars().take(1000).collect(),
                schema: tool.get("inputSchema").cloned().unwrap_or(json!({"type": "object"})),
            });
        }
        cursor = page["nextCursor"].as_str().map(String::from);
        if cursor.is_none() || connection.tools.len() > 200 {
            break;
        }
    }
    Ok(connection)
}

impl Connection {
    fn send(&mut self, message: Value) -> Result<(), String> {
        writeln!(self.input, "{message}")
            .and_then(|_| self.input.flush())
            .map_err(|_| "O servidor fechou".to_string())
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        self.send(json!({"jsonrpc": "2.0", "method": method}))
    }

    fn request(&mut self, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let end = std::time::Instant::now() + wait;
        loop {
            let left = end.saturating_duration_since(std::time::Instant::now());
            let line = self.lines.recv_timeout(left).map_err(|e| match e {
                std::sync::mpsc::RecvTimeoutError::Timeout => "O servidor demorou demais para responder".to_string(),
                _ => "O servidor fechou".to_string(),
            })?;
            let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
            if message["id"].as_u64() != Some(id) {
                continue;
            }
            if let Some(error) = message.get("error") {
                let text = error["message"].as_str().unwrap_or("erro desconhecido");
                return Err(format!("O servidor respondeu com erro: {}", text.chars().take(300).collect::<String>()));
            }
            return Ok(message["result"].clone());
        }
    }
}

fn with<T>(server: &Server, work: impl FnOnce(&mut Connection) -> Result<T, String>) -> Result<T, String> {
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let open = open.get_or_insert_with(HashMap::new);
    let alive = open.get_mut(&server.name).is_some_and(|c| {
        c.command == (server.command.clone(), server.args.clone()) && matches!(c.child.try_wait(), Ok(None))
    });
    if !alive {
        open.remove(&server.name);
        open.insert(server.name.clone(), start(server)?);
    }
    let connection = open.get_mut(&server.name).expect("acabou de entrar");
    let result = work(connection);
    if result.is_err() && !matches!(connection.child.try_wait(), Ok(None)) {
        open.remove(&server.name);
    }
    result
}

pub fn tools(server: &Server) -> Result<Vec<Tool>, String> {
    with(server, |c| Ok(c.tools.clone()))
}

/// Fecha o servidor, por exemplo quando a pessoa o remove.
pub fn close(name: &str) {
    if let Some(open) = OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        open.remove(name);
    }
}

pub fn call(server: &Server, tool: &str, input: &Value) -> Result<String, String> {
    let result = with(server, |c| {
        c.request("tools/call", json!({"name": tool, "arguments": input}), Duration::from_secs(120))
    })?;
    Ok(result_text(&result))
}

fn result_text(result: &Value) -> String {
    let mut text = String::new();
    for block in result["content"].as_array().into_iter().flatten() {
        match block["type"].as_str() {
            Some("text") => text.push_str(block["text"].as_str().unwrap_or_default()),
            Some(other) => text.push_str(&format!("[{other}]")),
            None => {}
        }
        text.push('\n');
    }
    if text.trim().is_empty() {
        if let Some(data) = result.get("structuredContent") {
            text = data.to_string();
        }
    }
    let mut text: String = text.trim().chars().take(8000).collect();
    if result["isError"].as_bool() == Some(true) {
        text = format!("Erro da ferramenta: {text}");
    }
    if text.is_empty() { "(sem conteúdo)".into() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commands_and_names() {
        assert_eq!(
            split_command(r#"npx -y "@exemplo/agenda mcp"  --pasta "C:\Meus Dados""#).unwrap(),
            ("npx".into(), vec!["-y".into(), "@exemplo/agenda mcp".into(), "--pasta".into(), r"C:\Meus Dados".into()])
        );
        assert!(split_command("  ").is_err() && split_command("npx \"aberto").is_err());
        assert_eq!(clean_name(" Minha Agenda! ").unwrap(), "minha-agenda");
        assert!(clean_name("!!!").is_err());
    }

    #[test]
    fn joins_the_text_of_results() {
        let result = json!({"content": [{"type": "text", "text": "ok"}, {"type": "image", "data": "x"}], "isError": true});
        assert_eq!(result_text(&result), "Erro da ferramenta: ok\n[image]");
        assert_eq!(result_text(&json!({"content": []})), "(sem conteúdo)");
    }
}
