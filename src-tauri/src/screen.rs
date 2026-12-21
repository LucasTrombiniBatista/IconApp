//! Foto de um monitor, só quando a pessoa clica em "Olhar a tela".
//! A imagem volta para o painel, que mostra antes de mandar para a IA.

use base64::Engine;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
};

/// Lado maior da imagem enviada: mais que isso só custa mais sem ajudar a IA.
const LONGEST: u32 = 1568;

/// `x`, `y`, `width` e `height` em pixels físicos, como o Tauri dá o monitor.
pub fn capture(x: i32, y: i32, width: u32, height: u32) -> Result<String, String> {
    let bgra = grab(x, y, width, height)?;
    let (rgb, w, h) = shrink(&bgra, width, height);
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(png))
}

/// Os pixels do monitor em BGRA, linha a linha de cima para baixo.
pub fn grab(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("Monitor sem tamanho".into());
    }
    let mut bgra = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width as i32, height as i32);
        let old = SelectObject(memory, bitmap.into());
        let copied = BitBlt(memory, 0, 0, width as i32, height as i32, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(memory, bitmap, 0, height, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        copied.map_err(|e| format!("Não consegui olhar a tela: {e}"))?;
        if lines == 0 {
            return Err("Não consegui olhar a tela".into());
        }
    }
    Ok(bgra)
}

/// Reduz pela média dos pixels e troca BGRA por RGB.
fn shrink(bgra: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let scale = (width.max(height) as f64 / LONGEST as f64).max(1.0);
    let (w, h) = ((width as f64 / scale).round().max(1.0) as u32, (height as f64 / scale).round().max(1.0) as u32);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for oy in 0..h {
        let (y0, y1) = ((oy * height / h), ((oy + 1) * height / h).max(oy * height / h + 1));
        for ox in 0..w {
            let (x0, x1) = ((ox * width / w), ((ox + 1) * width / w).max(ox * width / w + 1));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let at = ((y * width + x) * 4) as usize;
                    sum[0] += bgra[at + 2] as u32;
                    sum[1] += bgra[at + 1] as u32;
                    sum[2] += bgra[at] as u32;
                }
            }
            let count = (y1 - y0) * (x1 - x0);
            rgb.extend(sum.map(|s| (s / count) as u8));
        }
    }
    (rgb, w, h)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shrinks_big_screens_and_keeps_colors() {
        let (width, height) = (3136, 2);
        let bgra: Vec<u8> = (0..width * height).flat_map(|_| [10u8, 20, 30, 255]).collect();
        let (rgb, w, h) = super::shrink(&bgra, width, height);
        assert_eq!((w, h), (1568, 1));
        assert_eq!(&rgb[..3], &[30, 20, 10]);
    }
}
