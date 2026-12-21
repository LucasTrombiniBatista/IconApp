//! O que está tocando agora (Spotify, YouTube no navegador, qualquer player que
//! avise o Windows), para mostrar a capa na pílula e voltar, pausar e pular.

use base64::Engine;
use serde::Serialize;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Playing {
    pub title: String,
    pub artist: String,
    /// De qual app vem, como Spotify.
    pub app: String,
    pub playing: bool,
    /// A capa, como data: URL. Só vem quando a música muda.
    pub cover: Option<String>,
    /// Muda quando a música muda.
    pub key: String,
}

fn session() -> windows::core::Result<GlobalSystemMediaTransportControlsSession> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?.GetCurrentSession()
}

fn app_name(id: &str) -> String {
    // "Spotify.exe", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "308046B0AF4A39CB" (Firefox)...
    let tail = id.rsplit(['\\', '!']).next().unwrap_or(id);
    let name = tail.trim_end_matches(".exe").trim_end_matches(".EXE");
    let name = name.rsplit('.').next().unwrap_or(name);
    match name.to_lowercase().as_str() {
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "brave" => "Brave".into(),
        "zunemusic" => "Media Player".into(),
        _ => name.to_string(),
    }
}

/// O que está tocando. `known` é a chave que a pílula já tem, para não mandar a capa de novo.
pub fn now(known: &str) -> Option<Playing> {
    let session = session().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    if title.trim().is_empty() {
        return None;
    }
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    let app = session.SourceAppUserModelId().map(|a| app_name(&a.to_string())).unwrap_or_default();
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == Status::Playing);
    let key = format!("{title}\u{1f}{artist}\u{1f}{app}");
    let cover = if key == known { None } else { cover(&props) };
    Some(Playing { title, artist, app, playing, cover, key })
}

fn cover(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 4_000_000 {
        return None;
    }
    let kind = stream.ContentType().map(|t| t.to_string()).unwrap_or_default();
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let kind = if kind.starts_with("image/") { kind } else { "image/png".into() };
    Some(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// "toggle", "next" ou "previous".
pub fn control(action: &str) -> Result<(), String> {
    let session = session().map_err(|_| "Nada está tocando agora".to_string())?;
    let done = match action {
        "toggle" => session.TryTogglePlayPauseAsync(),
        "next" => session.TrySkipNextAsync(),
        "previous" => session.TrySkipPreviousAsync(),
        _ => return Err("Ação desconhecida".into()),
    };
    done.and_then(|op| op.get()).map(|_| ()).map_err(|_| "O player não aceitou".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_are_friendly() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("C:\\x\\brave.exe"), "Brave");
        assert_eq!(app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(app_name("Chrome"), "Chrome");
    }

    /// Lê o player de verdade: cargo test --lib real_media -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_media_reads_what_is_playing() {
        let now = now("");
        println!("{:?}", now.as_ref().map(|p| (&p.title, &p.artist, &p.app, p.playing, p.cover.as_ref().map(|c| c.len()))));
    }
}
