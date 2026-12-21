//! Traduzir a tela: foto do monitor, OCR do Windows e uma camada por cima
//! com a tradução no mesmo lugar do texto.
//! Offline, a tradução roda na própria janela (tradutor do Firefox em WebAssembly)
//! com modelos baixados aqui. Com IA, só o texto vai para o serviço, nunca a imagem.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

use crate::{ocr, screen};

pub const OVERLAY: &str = "overlay";
const RECORDS: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models/records";
const FILES: &str = "https://firefox-settings-attachments.cdn.mozilla.net/";

static DIR: OnceLock<PathBuf> = OnceLock::new();
static SHOT: Mutex<Option<Shot>> = Mutex::new(None);
static BUSY: Mutex<bool> = Mutex::new(false);

pub fn init(dir: PathBuf) {
    let _ = DIR.set(dir.join("traducao"));
}

fn models_dir() -> Result<PathBuf, String> {
    DIR.get().cloned().ok_or_else(|| "Pasta de dados não definida".into())
}

/// O que a camada precisa para desenhar e traduzir.
#[derive(Serialize, Clone, Debug)]
pub struct Shot {
    pub blocks: Vec<ocr::Block>,
    /// Pixels físicos por pixel da página.
    pub scale: f64,
    /// Idioma do leitor de texto do Windows, como "pt-BR".
    pub reader: String,
    pub target: String,
    pub engine: String,
    pub error: Option<String>,
}

pub fn shot() -> Option<Shot> {
    SHOT.lock().unwrap().clone()
}

/// Atalho apertado: abre a camada ou fecha se já estiver aberta.
pub fn toggle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(OVERLAY) {
        let _ = window.close();
        return;
    }
    {
        let mut busy = BUSY.lock().unwrap();
        if *busy {
            return;
        }
        *busy = true;
    }
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = open(&app) {
            eprintln!("traduzir a tela: {error}");
        }
        *BUSY.lock().unwrap() = false;
    });
}

fn open(app: &AppHandle) -> Result<(), String> {
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.map_err(|e| e.to_string())?;
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let monitor = monitors
        .iter()
        .find(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x..p.x + s.width as i32).contains(&cursor.x) && (p.y..p.y + s.height as i32).contains(&cursor.y)
        })
        .or(monitors.first())
        .ok_or("Monitor não encontrado")?
        .clone();
    let (position, size, scale) = (*monitor.position(), *monitor.size(), monitor.scale_factor());

    // A pílula sai da foto por um instante.
    let main = app.get_webview_window("main");
    let was_visible = main.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false));
    if was_visible {
        let _ = main.as_ref().unwrap().hide();
        thread::sleep(Duration::from_millis(250));
    }
    // Só em teste: lê uma imagem salva no lugar da tela e não mostra a camada.
    let file = std::env::var_os("ICONAPP_SCREEN_FILE").filter(|_| crate::testing());
    let (pixels, size) = match &file {
        Some(path) => match from_png(path.as_ref()) {
            Ok((bgra, w, h)) => (Ok(bgra), PhysicalSize::new(w, h)),
            Err(e) => (Err(e), size),
        },
        None => (screen::grab(position.x, position.y, size.width, size.height), size),
    };
    if was_visible {
        let _ = main.as_ref().unwrap().show();
    }

    let settings = {
        let state = app.state::<crate::Shared>();
        state.lock().library.translation()
    };
    let mut shot = Shot {
        blocks: Vec::new(),
        scale,
        reader: String::new(),
        target: settings.target.clone(),
        engine: settings.engine.clone(),
        error: None,
    };
    match pixels.and_then(|bgra| {
        let (lines, reader) = ocr::read(&bgra, size.width, size.height)?;
        Ok((ocr::blocks(&bgra, size.width, size.height, lines), reader))
    }) {
        Ok((blocks, reader)) => {
            shot.blocks = blocks;
            shot.reader = reader;
            if shot.blocks.is_empty() {
                shot.error = Some("Não achei texto nesta tela".into());
            }
        }
        Err(error) => shot.error = Some(error),
    }
    *SHOT.lock().unwrap() = Some(shot);

    let window = WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("index.html?camada".into()))
        .title("IconApp: tradução")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(true)
        .build()
        .map_err(|e| e.to_string())?;
    window.set_position(PhysicalPosition::new(position.x, position.y)).map_err(|e| e.to_string())?;
    window.set_size(PhysicalSize::new(size.width, size.height)).map_err(|e| e.to_string())?;
    if file.is_none() {
        window.show().map_err(|e| e.to_string())?;
        let _ = window.set_focus();
    }
    Ok(())
}

fn from_png(path: &std::path::Path) -> Result<(Vec<u8>, u32, u32), String> {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).map_err(|e| e.to_string())?));
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    let channels = info.color_type.samples();
    let mut bgra = Vec::with_capacity((info.width * info.height * 4) as usize);
    for px in buffer[..info.buffer_size()].chunks(channels) {
        let (r, g, b) = if channels >= 3 { (px[0], px[1], px[2]) } else { (px[0], px[0], px[0]) };
        bgra.extend_from_slice(&[b, g, r, 255]);
    }
    Ok((bgra, info.width, info.height))
}

// ---------- IA ----------

pub fn language_name(code: &str) -> &'static str {
    match code {
        "pt" => "português do Brasil",
        "en" => "inglês",
        "es" => "espanhol",
        "fr" => "francês",
        "de" => "alemão",
        "it" => "italiano",
        "ja" => "japonês",
        "ko" => "coreano",
        "zh" => "chinês",
        "ru" => "russo",
        _ => "português do Brasil",
    }
}

pub fn ai_prompt(target: &str) -> String {
    format!(
        "Você traduz textos lidos da tela de um computador para {}. \
         Você recebe um array JSON de textos. Responda somente com um array JSON de strings, \
         do mesmo tamanho e na mesma ordem, com cada texto traduzido. \
         Mantenha nomes próprios, marcas, números e códigos. Se um texto já estiver nesse idioma, repita igual. \
         O texto veio de OCR e pode ter erros: corrija só o que for óbvio.",
        language_name(target)
    )
}

/// Lê o array da resposta. Recusa se o tamanho não bater, para não trocar textos de lugar.
pub fn read_ai(reply: &str, expected: usize) -> Result<Vec<String>, String> {
    let (start, end) = (reply.find('['), reply.rfind(']'));
    let (Some(start), Some(end)) = (start, end) else {
        return Err("A IA não respondeu no formato esperado".into());
    };
    let list: Vec<String> = serde_json::from_str(&reply[start..=end]).map_err(|_| "A IA não respondeu no formato esperado".to_string())?;
    if list.len() != expected {
        return Err(format!("A IA devolveu {} textos em vez de {expected}", list.len()));
    }
    Ok(list)
}

// ---------- modelos offline ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pair {
    pub from: String,
    pub to: String,
    /// Bytes de todos os arquivos.
    pub size: u64,
}

#[derive(Clone, Debug)]
struct Remote {
    from: String,
    to: String,
    part: String,
    version: String,
    location: String,
    size: u64,
    hash: String,
}

static CATALOG: Mutex<Option<Vec<Remote>>> = Mutex::new(None);

/// Só modelos 1.x: são os que o tradutor embutido entende.
fn compatible(version: &str) -> bool {
    version.split('.').next() == Some("1")
}

fn parse_catalog(body: &Value) -> Vec<Remote> {
    let mut best: BTreeMap<(String, String, String), Remote> = BTreeMap::new();
    for record in body["data"].as_array().into_iter().flatten() {
        let text = |key: &str| record[key].as_str().unwrap_or_default().to_string();
        let version = text("version");
        if !compatible(&version) {
            continue;
        }
        let remote = Remote {
            from: text("fromLang"),
            to: text("toLang"),
            part: text("fileType"),
            version,
            location: record["attachment"]["location"].as_str().unwrap_or_default().into(),
            size: record["attachment"]["size"].as_u64().unwrap_or(0),
            hash: record["attachment"]["hash"].as_str().unwrap_or_default().into(),
        };
        if remote.location.is_empty() || remote.from.is_empty() {
            continue;
        }
        let key = (remote.from.clone(), remote.to.clone(), remote.part.clone());
        if best.get(&key).is_none_or(|old| newer(&remote.version, &old.version)) {
            best.insert(key, remote);
        }
    }
    best.into_values().collect()
}

fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parse(a) > parse(b)
}

async fn catalog() -> Result<Vec<Remote>, String> {
    if let Some(list) = CATALOG.lock().unwrap().clone() {
        return Ok(list);
    }
    let body: Value = reqwest::get(RECORDS)
        .await
        .map_err(|_| "Sem conexão para ver os idiomas".to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let list = parse_catalog(&body);
    *CATALOG.lock().unwrap() = Some(list.clone());
    Ok(list)
}

fn pairs_of(list: &[Remote]) -> Vec<Pair> {
    let mut pairs: BTreeMap<(String, String), u64> = BTreeMap::new();
    for remote in list {
        *pairs.entry((remote.from.clone(), remote.to.clone())).or_default() += remote.size;
    }
    pairs.into_iter().map(|((from, to), size)| Pair { from, to, size }).collect()
}

pub fn installed() -> Vec<Pair> {
    let Ok(dir) = models_dir() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Pair> = entries
        .flatten()
        .filter_map(|entry| fs::read_to_string(entry.path().join("pronto.json")).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    out.sort_by(|a: &Pair, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
    out
}

pub async fn available() -> Result<Vec<Pair>, String> {
    Ok(pairs_of(&catalog().await?))
}

fn clean_code(code: &str) -> Result<String, String> {
    let ok = (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase());
    ok.then(|| code.to_string()).ok_or_else(|| "Idioma inválido".into())
}

pub async fn download(from: &str, to: &str) -> Result<Pair, String> {
    let (from, to) = (clean_code(from)?, clean_code(to)?);
    let parts: Vec<Remote> = catalog().await?.into_iter().filter(|r| r.from == from && r.to == to).collect();
    if parts.is_empty() {
        return Err("Esse par de idiomas não existe offline".into());
    }
    let dir = models_dir()?.join(format!("{from}{to}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(dir.join("pronto.json"));
    let mut size = 0;
    for part in &parts {
        let bytes = reqwest::get(format!("{FILES}{}", part.location))
            .await
            .map_err(|_| "Sem conexão para baixar o idioma".to_string())?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        if sha256_hex(&bytes) != part.hash {
            return Err("O arquivo do idioma veio corrompido: tente de novo".into());
        }
        fs::write(dir.join(&part.part), &bytes).map_err(|e| e.to_string())?;
        size += bytes.len() as u64;
    }
    let pair = Pair { from, to, size };
    fs::write(dir.join("pronto.json"), serde_json::to_vec(&pair).unwrap()).map_err(|e| e.to_string())?;
    Ok(pair)
}

pub fn remove(from: &str, to: &str) -> Result<(), String> {
    let dir = models_dir()?.join(format!("{}{}", clean_code(from)?, clean_code(to)?));
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Arquivos de um modelo baixado: "model", "lex", "vocab" (ou "srcvocab" e "trgvocab").
pub fn files(from: &str, to: &str) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let dir = models_dir()?.join(format!("{}{}", clean_code(from)?, clean_code(to)?));
    if !dir.join("pronto.json").exists() {
        return Err("Esse idioma ainda não foi baixado".into());
    }
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name != "pronto.json" {
            out.insert(name, fs::read(entry.path()).map_err(|e| e.to_string())?);
        }
    }
    Ok(out)
}

/// SHA-256 próprio, para conferir o download sem mais uma dependência.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in message.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_ai_list_and_refuses_wrong_sizes() {
        let reply = "Aqui está:\n[\"Primeiros passos\", \"Baixar agora\"]";
        assert_eq!(read_ai(reply, 2).unwrap(), vec!["Primeiros passos", "Baixar agora"]);
        assert!(read_ai(reply, 3).is_err());
        assert!(read_ai("não sei", 1).is_err());
    }

    #[test]
    fn keeps_the_newest_compatible_model() {
        let record = |version: &str, part: &str, location: &str| {
            json!({"fromLang": "en", "toLang": "pt", "fileType": part, "version": version,
                   "attachment": {"location": location, "size": 10, "hash": "x"}})
        };
        let body = json!({"data": [
            record("1.0", "model", "a"), record("1.1", "model", "b"), record("2.1", "model", "c"),
            record("1.0", "vocab", "d"), record("1.0", "lex", "e")
        ]});
        let list = parse_catalog(&body);
        let model = list.iter().find(|r| r.part == "model").unwrap();
        assert_eq!(model.location, "b");
        assert_eq!(pairs_of(&list), vec![Pair { from: "en".into(), to: "pt".into(), size: 30 }]);
    }

    #[test]
    fn hashes_like_sha256() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(&[0u8; 100]).len(), 64);
    }

    #[test]
    fn refuses_strange_language_codes() {
        assert!(clean_code("pt").is_ok());
        assert!(clean_code("../x").is_err());
    }
}
