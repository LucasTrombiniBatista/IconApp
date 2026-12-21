//! Lê o texto da tela com o OCR do próprio Windows, que funciona offline,
//! e junta as linhas em blocos (parágrafos) para traduzir com contexto.

use serde::Serialize;
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
};

/// Um pedaço de texto numa linha, em pixels do monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Um parágrafo pronto para traduzir e cobrir.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Block {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Altura média das linhas: vira o tamanho da letra.
    pub line: f64,
    pub lines: usize,
    /// Cor do fundo e do texto, em "#RRGGBB".
    pub background: String,
    pub color: String,
}

struct Word {
    text: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Lê as linhas da imagem BGRA. Divide linhas com espaços grandes entre palavras,
/// como um menu ao lado de um título.
pub fn read(bgra: &[u8], width: u32, height: u32) -> Result<(Vec<Line>, String), String> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|_| "O Windows não tem leitor de texto para o seu idioma".to_string())?;
    let language = engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string()).unwrap_or_default();
    let limit = OcrEngine::MaxImageDimension().unwrap_or(2600).max(1);
    // Imagem grande demais para o OCR: reduz e depois volta as posições.
    let scale = (width.max(height) as f64 / limit as f64).max(1.0);
    let (pixels, w, h) = if scale > 1.0 { reduce(bgra, width, height, scale) } else { (bgra.to_vec(), width, height) };
    let buffer = CryptographicBuffer::CreateFromByteArray(&pixels).map_err(|e| e.to_string())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32)
        .map_err(|e| e.to_string())?;
    let result = engine.RecognizeAsync(&bitmap).and_then(|op| op.get()).map_err(|e| format!("Não consegui ler a tela: {e}"))?;
    let mut lines = Vec::new();
    for line in result.Lines().map_err(|e| e.to_string())? {
        let mut words = Vec::new();
        for word in line.Words().map_err(|e| e.to_string())? {
            let Ok(rect) = word.BoundingRect() else { continue };
            words.push(Word {
                text: word.Text().map(|t| t.to_string()).unwrap_or_default(),
                x: rect.X as f64 * scale,
                y: rect.Y as f64 * scale,
                w: rect.Width as f64 * scale,
                h: rect.Height as f64 * scale,
            });
        }
        lines.extend(split(words));
    }
    Ok((lines, language))
}

fn reduce(bgra: &[u8], width: u32, height: u32, scale: f64) -> (Vec<u8>, u32, u32) {
    let (w, h) = ((width as f64 / scale) as u32, (height as f64 / scale) as u32);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = ((y as f64 * scale) as u32).min(height - 1);
        for x in 0..w {
            let sx = ((x as f64 * scale) as u32).min(width - 1);
            let at = ((sy * width + sx) * 4) as usize;
            out.extend_from_slice(&bgra[at..at + 4]);
        }
    }
    (out, w, h)
}

/// Junta palavras em linhas, cortando onde o espaço é maior que 2,5 alturas.
fn split(words: Vec<Word>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut last_right = f64::MIN;
    for word in words {
        let height = word.h.max(1.0);
        let joins = out.last().is_some_and(|line| word.x - last_right <= height.max(line.h) * 2.5);
        if joins {
            let line = out.last_mut().unwrap();
            let (right, bottom) = ((line.x + line.w).max(word.x + word.w), (line.y + line.h).max(word.y + word.h));
            line.x = line.x.min(word.x);
            line.y = line.y.min(word.y);
            line.w = right - line.x;
            line.h = bottom - line.y;
            line.text.push(' ');
            line.text.push_str(&word.text);
        } else {
            out.push(Line { text: word.text, x: word.x, y: word.y, w: word.w, h: word.h });
        }
        last_right = word.x + word.w;
    }
    out
}

/// Linhas próximas, de altura parecida e alinhadas viram um bloco.
pub fn group(mut lines: Vec<Line>) -> Vec<Vec<Line>> {
    lines.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut blocks: Vec<Vec<Line>> = Vec::new();
    for line in lines {
        let fits = blocks.iter_mut().rev().take(8).find(|block| {
            let last = block.last().unwrap();
            let gap = line.y - (last.y + last.h);
            let similar = (line.h / last.h.max(1.0)).max(last.h / line.h.max(1.0)) < 1.4;
            let aligned = (line.x - last.x).abs() < last.h * 1.5
                || (line.x < last.x + last.w && last.x < line.x + line.w && (line.x - last.x).abs() < last.h * 4.0);
            gap > -last.h * 0.3 && gap < last.h * 0.9 && similar && aligned
        });
        match fits {
            Some(block) => block.push(line),
            None => blocks.push(vec![line]),
        }
    }
    blocks
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn luminance([r, g, b]: [u8; 3]) -> f64 {
    let f = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Cor do fundo pela borda em volta do bloco e cor do texto pelos pixels de dentro
/// que mais se afastam do fundo. Se ficar pouco legível, usa preto ou branco.
pub fn colors(bgra: &[u8], width: u32, height: u32, x: f64, y: f64, w: f64, h: f64) -> ([u8; 3], [u8; 3]) {
    let pixel = |px: i64, py: i64| -> Option<[u8; 3]> {
        if px < 0 || py < 0 || px >= width as i64 || py >= height as i64 {
            return None;
        }
        let at = ((py as u64 * width as u64 + px as u64) * 4) as usize;
        Some([bgra[at + 2], bgra[at + 1], bgra[at]])
    };
    let (left, top, right, bottom) = (x as i64 - 3, y as i64 - 3, (x + w) as i64 + 3, (y + h) as i64 + 3);
    let mut ring = Vec::new();
    let step = ((right - left).max(bottom - top) / 200).max(1);
    for px in (left..=right).step_by(step as usize) {
        ring.extend(pixel(px, top));
        ring.extend(pixel(px, bottom));
    }
    for py in (top..=bottom).step_by(step as usize) {
        ring.extend(pixel(left, py));
        ring.extend(pixel(right, py));
    }
    let average = |list: &[[u8; 3]]| -> Option<[u8; 3]> {
        (!list.is_empty()).then(|| {
            let mut sum = [0u64; 3];
            for c in list {
                for i in 0..3 {
                    sum[i] += c[i] as u64;
                }
            }
            sum.map(|s| (s / list.len() as u64) as u8)
        })
    };
    let background = average(&ring).unwrap_or([255, 255, 255]);
    let distance = |c: &[u8; 3]| (0..3).map(|i| (c[i] as i32 - background[i] as i32).pow(2)).sum::<i32>();
    let mut inside = Vec::new();
    let istep = (((w * h) / 4000.0).sqrt() as i64).max(1);
    for py in (y as i64..(y + h) as i64).step_by(istep as usize) {
        for px in (x as i64..(x + w) as i64).step_by(istep as usize) {
            if let Some(c) = pixel(px, py).filter(|c| distance(c) > 60 * 60) {
                inside.push(c);
            }
        }
    }
    let fallback = if luminance(background) > 0.4 { [17, 17, 17] } else { [250, 250, 250] };
    // Bordas suavizadas clareiam a média: usa só o quarto mais distante do fundo.
    inside.sort_by_key(|c| std::cmp::Reverse(distance(c)));
    inside.truncate((inside.len() / 4).max(1));
    let color = average(&inside).filter(|c| contrast(*c, background) >= 3.0).unwrap_or(fallback);
    (background, color)
}

/// Descarta leituras ruins: letras empilhadas numa coluna estreita ou quase nada de texto.
fn useful(block: &[Line]) -> bool {
    let letters: usize = block.iter().map(|l| l.text.chars().filter(|c| c.is_alphabetic()).count()).sum();
    if letters < 2 {
        return false;
    }
    let width = block.iter().map(|l| l.x + l.w).fold(f64::MIN, f64::max) - block.iter().map(|l| l.x).fold(f64::MAX, f64::min);
    let line = block.iter().map(|l| l.h).sum::<f64>() / block.len() as f64;
    let per_line = letters as f64 / block.len() as f64;
    !(block.len() >= 3 && (per_line < 3.0 || width < line * 2.0))
}

pub fn blocks(bgra: &[u8], width: u32, height: u32, lines: Vec<Line>) -> Vec<Block> {
    group(lines)
        .into_iter()
        .filter(|block| useful(block))
        .map(|block| {
            let x = block.iter().map(|l| l.x).fold(f64::MAX, f64::min);
            let y = block.iter().map(|l| l.y).fold(f64::MAX, f64::min);
            let right = block.iter().map(|l| l.x + l.w).fold(f64::MIN, f64::max);
            let bottom = block.iter().map(|l| l.y + l.h).fold(f64::MIN, f64::max);
            let line = block.iter().map(|l| l.h).sum::<f64>() / block.len() as f64;
            let text = block.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
            let (background, color) = colors(bgra, width, height, x, y, right - x, bottom - y);
            Block {
                text,
                x,
                y,
                w: right - x,
                h: bottom - y,
                line,
                lines: block.len(),
                background: hex(background),
                color: hex(color),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f64, y: f64, w: f64, h: f64) -> Line {
        Line { text: text.into(), x, y, w, h }
    }

    #[test]
    fn groups_paragraph_lines_and_keeps_sidebars_apart() {
        let lines = vec![
            line("Install the package and run", 40.0, 126.0, 500.0, 18.0),
            line("Recent files", 640.0, 76.0, 100.0, 16.0),
            line("workspace. It only takes a minute.", 40.0, 148.0, 300.0, 18.0),
            line("Getting started", 40.0, 72.0, 230.0, 34.0),
            line("Settings", 640.0, 112.0, 70.0, 16.0),
        ];
        let groups = group(lines);
        let texts: Vec<Vec<&str>> = groups.iter().map(|g| g.iter().map(|l| l.text.as_str()).collect()).collect();
        assert!(texts.contains(&vec!["Install the package and run", "workspace. It only takes a minute."]));
        assert!(texts.contains(&vec!["Getting started"]));
        assert!(texts.iter().any(|t| t.contains(&"Recent files")));
        assert!(!texts.iter().any(|t| t.contains(&"Getting started") && t.len() > 1));
    }

    #[test]
    fn drops_stacked_letters() {
        let column: Vec<Line> = "acessar".chars().enumerate().map(|(i, c)| line(&c.to_string(), 10.0, i as f64 * 14.0, 8.0, 12.0)).collect();
        assert!(!useful(&column));
        assert!(!useful(&[line("|", 0.0, 0.0, 4.0, 12.0)]));
        assert!(useful(&[line("Recent files", 0.0, 0.0, 90.0, 16.0)]));
    }

    #[test]
    fn splits_words_far_apart() {
        let word = |text: &str, x: f64| Word { text: text.into(), x, y: 10.0, w: 40.0, h: 16.0 };
        let lines = split(vec![word("Getting", 0.0), word("started", 46.0), word("Settings", 600.0)]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Getting started");
        assert_eq!(lines[1].text, "Settings");
    }

    #[test]
    fn picks_background_and_readable_text_color() {
        let (width, height) = (40u32, 20u32);
        let mut bgra = vec![255u8; (width * height * 4) as usize];
        for y in 8..12 {
            for x in 10..30 {
                let at = ((y * width + x) * 4) as usize;
                bgra[at..at + 3].copy_from_slice(&[40, 30, 20]);
            }
        }
        let (background, color) = colors(&bgra, width, height, 8.0, 6.0, 24.0, 8.0);
        assert_eq!(background, [255, 255, 255]);
        assert_eq!(color, [20, 30, 40]);
        assert!(contrast(color, background) > 4.5);
    }

    #[test]
    fn reads_text_from_a_drawn_image() {
        // Desenha "HELLO" em blocos grandes; o OCR do Windows precisa reconhecer algo legível.
        let glyphs = ["#..#.####.#....#.....##.", "#..#.#....#....#....#..#", "####.###..#....#....#..#", "#..#.#....#....#....#..#", "#..#.####.####.####..##."];
        let cell = 12u32;
        let (width, height) = (400u32, 160u32);
        let mut bgra = vec![255u8; (width * height * 4) as usize];
        for (row, pattern) in glyphs.iter().enumerate() {
            for (col, c) in pattern.chars().enumerate() {
                if c != '#' {
                    continue;
                }
                for y in 0..cell {
                    for x in 0..cell {
                        let (px, py) = (40 + col as u32 * cell + x, 40 + row as u32 * cell + y);
                        let at = ((py * width + px) * 4) as usize;
                        bgra[at..at + 3].copy_from_slice(&[0, 0, 0]);
                    }
                }
            }
        }
        let (lines, _) = read(&bgra, width, height).expect("OCR do Windows");
        let text: String = lines.iter().map(|l| l.text.to_uppercase()).collect();
        assert!(text.contains("HEL"), "leu: {text:?}");
    }
}
