//! Atalhos de cada app: links que abrem direto um lugar (a busca do Spotify, os
//! downloads da Steam), mais rápidos e certeiros que clicar. A IA só pode usar os
//! atalhos do app da tarefa, e só os desta lista.

/// (programa, [(o que faz, modelo)]). TERMO vira o texto pedido.
const LIST: &[(&[&str], &[(&str, &str)])] = &[
    (
        &["spotify.exe"],
        &[
            ("buscar músicas, artistas ou playlists", "spotify:search:TERMO"),
            ("abrir as músicas curtidas", "spotify:collection:tracks"),
        ],
    ),
    (
        &["steam.exe", "steamwebhelper.exe"],
        &[
            ("abrir os downloads", "steam://open/downloads"),
            ("abrir a biblioteca de jogos", "steam://open/games"),
            ("abrir a página de um jogo na loja (ID é o número do jogo)", "steam://store/ID"),
        ],
    ),
    (
        &["brave.exe", "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe"],
        &[
            ("buscar no YouTube", "https://www.youtube.com/results?search_query=TERMO"),
            ("buscar no Google", "https://www.google.com/search?q=TERMO"),
            ("abrir um site", "https://ENDEREÇO"),
        ],
    ),
];

fn of(program: &str) -> &'static [(&'static str, &'static str)] {
    let program = program.to_lowercase();
    LIST.iter().find(|(names, _)| names.contains(&program.as_str())).map_or(&[], |(_, list)| list)
}

/// O texto para a IA, ou vazio se o app não tem atalhos.
pub fn describe(program: &str) -> String {
    of(program).iter().map(|(what, model)| format!("  {model} ({what})\n")).collect()
}

/// Espaços e acentos viram %XX; o resto fica.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.trim().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Confere se o link é um atalho deste app e devolve como abrir.
pub fn check(program: &str, target: &str) -> Result<String, String> {
    let target = target.trim();
    if target.is_empty() || target.chars().any(|c| c.is_control()) || target.len() > 400 {
        return Err("Esse atalho não serve".into());
    }
    for (_, model) in of(program) {
        if let Some((start, _)) = model.split_once("TERMO") {
            if let Some(term) = target.strip_prefix(start).filter(|t| !t.trim().is_empty()) {
                // A IA pode mandar com espaços ou já codificado.
                let term = if term.contains('%') && !term.contains(' ') { term.to_string() } else { encode(term) };
                return Ok(format!("{start}{term}"));
            }
        } else if let Some(start) = model.strip_suffix("ID") {
            if let Some(id) = target.strip_prefix(start).filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit())) {
                return Ok(format!("{start}{id}"));
            }
        } else if *model == "https://ENDEREÇO" {
            if target.starts_with("https://") && !target.contains(char::is_whitespace) {
                return Ok(target.to_string());
            }
        } else if target == *model {
            return Ok(target.to_string());
        }
    }
    Err("Esse atalho não é deste app: use os da lista".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_shortcuts_pass() {
        assert_eq!(check("Spotify.exe", "spotify:search:Under Pressure").unwrap(), "spotify:search:Under%20Pressure");
        assert_eq!(check("Spotify.exe", "spotify:search:Coração").unwrap(), "spotify:search:Cora%C3%A7%C3%A3o");
        assert_eq!(check("steamwebhelper.exe", "steam://open/downloads").unwrap(), "steam://open/downloads");
        assert_eq!(check("steam.exe", "steam://store/1145360").unwrap(), "steam://store/1145360");
        assert!(check("steam.exe", "steam://store/1; rm").is_err());
        assert!(check("steam.exe", "steam://install/730").is_err(), "instalar não está na lista");
        assert!(check("Spotify.exe", "steam://open/downloads").is_err(), "atalho de outro app");
        assert!(check("Spotify.exe", "https://site.com").is_err());
        assert!(check("brave.exe", "https://www.youtube.com/results?search_query=lofi beats").unwrap().ends_with("lofi%20beats"));
        assert!(check("brave.exe", "file:///C:/Windows").is_err());
        assert!(check("notepad.exe", "spotify:search:x").is_err());
        assert!(describe("notepad.exe").is_empty());
        assert!(describe("Spotify.exe").contains("spotify:search:TERMO"));
    }
}
