//! Ce qui joue en ce moment, quelle que soit l'application (Spotify, Chrome, VLC…).
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use windows::{core::*, Media::Control::*, Storage::Streams::*};

#[derive(Serialize, Clone, PartialEq, Default)]
pub struct Media { pub titre: String, pub artiste: String, pub joue: bool, pub pochette: String }

fn session() -> Result<GlobalSystemMediaTransportControlsSession> {
    static G: std::sync::Mutex<Option<GlobalSystemMediaTransportControlsSessionManager>> = std::sync::Mutex::new(None);
    let mut g = G.lock().unwrap();
    if g.is_none() { *g = Some(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?); }
    g.as_ref().unwrap().GetCurrentSession()
}
fn pochette(r: &IRandomAccessStreamReference) -> Result<String> {
    let s = r.OpenReadAsync()?.get()?;
    let n = s.Size()? as u32;
    if n == 0 || n > 6_000_000 { return Ok(String::new()); }
    let l = DataReader::CreateDataReader(&s)?;
    l.LoadAsync(n)?.get()?;
    let mut b = vec![0u8; n as usize];
    l.ReadBytes(&mut b)?;
    // Réduite et réencodée : seule une vraie image passe à l'interface.
    let Ok(i) = image::load_from_memory(&b) else { return Ok(String::new()) };
    let i = i.thumbnail(160, 160).to_rgb8();
    let mut o = std::io::Cursor::new(vec![]);
    let _ = i.write_to(&mut o, image::ImageFormat::Jpeg);
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(o.into_inner())))
}
pub fn lire(avant: &Media) -> Media {
    (|| -> Result<Media> {
        let s = session()?;
        let p = s.TryGetMediaPropertiesAsync()?.get()?;
        let (titre, artiste) = (p.Title()?.to_string(), p.Artist()?.to_string());
        let joue = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let meme = titre == avant.titre && artiste == avant.artiste && !avant.pochette.is_empty();
        let pochette = if meme { avant.pochette.clone() } else { p.Thumbnail().and_then(|r| pochette(&r)).unwrap_or_default() };
        Ok(Media { titre, artiste, joue, pochette })
    })().unwrap_or_default()
}
pub fn agir(a: &str) {
    let Ok(s) = session() else { return };
    let _ = match a { "suivant" => s.TrySkipNextAsync(), "precedent" => s.TrySkipPreviousAsync(), _ => s.TryTogglePlayPauseAsync() }.and_then(|o| o.get());
}
/// (position, durée) en secondes ; la position avance entre deux mises à jour de l'application.
pub fn temps() -> (f64, f64) {
    (|| -> Result<(f64, f64)> {
        let s = session()?;
        let t = s.GetTimelineProperties()?;
        let d = |x: windows::Foundation::TimeSpan| x.Duration as f64 / 1e7;
        let fin = d(t.EndTime()?);
        let mut p = d(t.Position()?);
        if s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
            let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs_f64()).unwrap_or(0.) + 11644473600.;
            let e = maintenant - t.LastUpdatedTime()?.UniversalTime as f64 / 1e7;
            if (0. ..86400.).contains(&e) { p += e; }
        }
        Ok((p.clamp(0., fin.max(0.)), fin))
    })().unwrap_or_default()
}
