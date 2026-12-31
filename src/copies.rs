//! Le presse-papiers récent. En mémoire seulement : rien n'est écrit, tout disparaît avec Brise.
use serde::Serialize;
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex};
use windows::{core::*, Win32::{Foundation::*, System::{DataExchange::*, Memory::*}}};

enum Contenu { Texte(String), Image(Vec<u8>) }
struct Copie { id: u32, contenu: Contenu, vue: String }
#[derive(Serialize)]
pub struct Vue { id: u32, image: bool, vue: String }
static COPIES: Mutex<Vec<Copie>> = Mutex::new(vec![]);
pub static PAUSE: AtomicBool = AtomicBool::new(false);
const TEXTE: u32 = 13;
const DIB: u32 = 8;
const MAX: usize = 12;

struct Ouvert;
impl Ouvert { fn new() -> Option<Self> { for _ in 0..5 { if unsafe { OpenClipboard(None) }.is_ok() { return Some(Ouvert); } std::thread::sleep(std::time::Duration::from_millis(15)); } None } }
impl Drop for Ouvert { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }

unsafe fn octets(f: u32) -> Option<Vec<u8>> {
    let h = HGLOBAL(GetClipboardData(f).ok()?.0);
    let p = GlobalLock(h) as *const u8;
    if p.is_null() { return None; }
    let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
    let _ = GlobalUnlock(h);
    Some(v)
}
/// Les gestionnaires de mots de passe marquent leurs copies : on ne les lit pas.
fn secret() -> bool {
    [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")].iter().any(|n| unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(*n)).is_ok() })
        || unsafe { octets(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))) }.is_some_and(|v| v.iter().take(4).all(|b| *b == 0))
}
/// Un DIB devient un BMP en lui ajoutant l'en-tête de fichier.
fn vignette(dib: &[u8]) -> Option<String> {
    let n = |i: usize| dib.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let (tete, bits, comp, coul) = (n(0)?, n(12)? >> 16, n(16)?, n(32)?);
    let palette = if bits <= 8 { (if coul == 0 { 1 << bits } else { coul }).wrapping_mul(4) } else if comp == 3 && tete == 40 { 12 } else { 0 };
    let mut f = b"BM".to_vec();
    f.extend((14 + dib.len() as u32).to_le_bytes()); f.extend([0; 4]); f.extend((palette.wrapping_add(tete).wrapping_add(14)).to_le_bytes()); f.extend(dib);
    let i = image::load_from_memory_with_format(&f, image::ImageFormat::Bmp).ok()?.thumbnail(260, 160).to_rgb8();
    let (l, h) = i.dimensions();
    crate::apps::png(l, h, image::DynamicImage::ImageRgb8(i).to_rgba8().into_raw())
}
fn lire() -> Option<(Contenu, String)> {
    let _o = Ouvert::new()?;
    if secret() { return None; }
    unsafe {
        if IsClipboardFormatAvailable(TEXTE).is_ok() {
            let b = octets(TEXTE)?;
            if b.len() > 400_000 { return None; }
            let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            let t = String::from_utf16_lossy(&u);
            if t.trim().is_empty() { return None; }
            let v = t.trim().chars().take(160).collect();
            return Some((Contenu::Texte(t), v));
        }
        if IsClipboardFormatAvailable(DIB).is_ok() {
            let b = octets(DIB)?;
            if b.len() > 40_000_000 { return None; }
            let v = vignette(&b)?;
            return Some((Contenu::Image(b), v));
        }
    }
    None
}
fn ranger(c: Contenu, vue: String) {
    static N: Mutex<u32> = Mutex::new(0);
    let mut l = COPIES.lock().unwrap();
    // La même copie remonte en tête au lieu de se répéter.
    l.retain(|x| x.vue != vue);
    let mut n = N.lock().unwrap();
    *n += 1;
    l.insert(0, Copie { id: *n, contenu: c, vue });
    l.truncate(MAX);
    // Quatre images au plus : elles sont lourdes.
    let mut k = 0;
    l.retain(|x| if matches!(x.contenu, Contenu::Image(_)) { k += 1; k <= 4 } else { true });
}
pub fn suivre(change: impl Fn() + Send + 'static) {
    PAUSE.store(crate::config::lire().copies_pause, SeqCst);
    std::thread::spawn(move || {
        let mut avant = unsafe { GetClipboardSequenceNumber() };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let n = unsafe { GetClipboardSequenceNumber() };
            if n == avant { continue; }
            avant = n;
            if PAUSE.load(SeqCst) { continue; }
            if let Some((c, v)) = lire() { ranger(c, v); change(); }
        }
    });
}
pub fn liste() -> Vec<Vue> { COPIES.lock().unwrap().iter().map(|c| Vue { id: c.id, image: matches!(c.contenu, Contenu::Image(_)), vue: c.vue.clone() }).collect() }
pub fn vider() { COPIES.lock().unwrap().clear(); }
pub fn recopier(id: u32) -> bool {
    let l = COPIES.lock().unwrap();
    let Some(c) = l.iter().find(|c| c.id == id) else { return false };
    let (f, b) = match &c.contenu { Contenu::Texte(t) => (TEXTE, t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()), Contenu::Image(b) => (DIB, b.clone()) };
    let Some(_o) = Ouvert::new() else { return false };
    unsafe {
        let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() { return false; }
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(h);
        EmptyClipboard().is_ok() && SetClipboardData(f, Some(HANDLE(h.0))).is_ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rangement() {
        for t in ["a", "b", "a"] { ranger(Contenu::Texte(t.into()), t.into()); }
        assert_eq!(liste().iter().map(|v| v.vue.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        for i in 0..30 { ranger(Contenu::Texte(i.to_string()), i.to_string()); }
        assert_eq!(liste().len(), MAX);
        vider();
    }
    #[test]
    fn image_en_vignette() {
        let mut d = vec![];
        for v in [40u32, 2, 2, 1 | 32 << 16, 0, 16, 0, 0, 0, 0] { d.extend(v.to_le_bytes()); }
        d.extend([200u8; 16]);
        assert!(vignette(&d).unwrap().starts_with("data:image/png"));
        assert!(vignette(&[1, 2, 3]).is_none());
    }
}
