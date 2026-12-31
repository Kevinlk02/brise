//! L'image floutée qui donne l'effet de verre.
use crate::apps::{pixels, png};
use image::{imageops, DynamicImage, RgbaImage};
use std::{fs, path::PathBuf, time::SystemTime};
use windows::Win32::{Foundation::*, Graphics::Gdi::*};

/// Photographie une zone de l'écran, en réduction.
pub fn capturer(r: RECT) -> Option<String> {
    const R: i32 = 6;
    let (l, h) = (r.right - r.left, r.bottom - r.top);
    let (pl, ph) = ((l / R).max(1), (h / R).max(1));
    let px = unsafe {
        let e = GetDC(None);
        let m = CreateCompatibleDC(Some(e));
        let b = CreateCompatibleBitmap(e, pl, ph);
        let avant = SelectObject(m, b.into());
        SetStretchBltMode(m, HALFTONE);
        let ok = StretchBlt(m, 0, 0, pl, ph, Some(e), r.left, r.top, l, h, SRCCOPY).as_bool();
        SelectObject(m, avant);
        let px = pixels(b);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(m);
        ReleaseDC(None, e);
        if !ok { return None; }
        px
    };
    let (l, h, mut px) = px?;
    for p in px.chunks_mut(4) { p.swap(0, 2); p[3] = 255; }
    let i = imageops::fast_blur(&RgbaImage::from_raw(l, h, px)?, 4.5);
    png(l, h, i.into_raw())
}

fn fichier() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft/Windows/Themes/TranscodedWallpaper") }
pub fn date_fond() -> Option<SystemTime> { fs::metadata(fichier()).and_then(|m| m.modified()).ok() }

/// Le fond d'écran flouté, recadré comme Windows le fait en mode « Remplir ».
pub fn fond(l: u32, h: u32) -> Option<String> {
    let i: DynamicImage = image::load_from_memory(&fs::read(fichier()).ok()?).ok()?;
    let i = i.resize_to_fill((l / 5).max(1), (h / 5).max(1), imageops::FilterType::Triangle).to_rgba8();
    let i = imageops::fast_blur(&i, 4.0);
    png(i.width(), i.height(), i.into_raw())
}
/// Le fond d'écran flouté et assombri, en BGRA, pour l'écran de chargement.
pub fn fond_sombre(l: u32, h: u32) -> Option<Vec<u8>> {
    let i = image::load_from_memory(&fs::read(fichier()).ok()?).ok()?.resize_to_fill((l / 8).max(1), (h / 8).max(1), imageops::FilterType::Triangle).to_rgba8();
    let mut i = imageops::resize(&imageops::fast_blur(&i, 5.), l, h, imageops::FilterType::Triangle).into_raw();
    for p in i.chunks_mut(4) { p.swap(0, 2); for c in &mut p[..3] { *c = (*c as u32 * 38 / 100) as u8; } }
    Some(i)
}
