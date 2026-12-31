//! Applications installées, icônes et lancement.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::{cell::Cell, collections::HashMap, io::Cursor, path::Path, sync::{Mutex, OnceLock, RwLock}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::*, Registry::*}, UI::{Shell::*, WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_SHOWNORMAL}}}};

#[derive(Serialize, Clone, Default)]
pub struct App { pub id: String, pub nom: String, pub cible: String }

pub fn com() {
    thread_local!(static FAIT: Cell<bool> = const { Cell::new(false) });
    FAIT.with(|f| if !f.replace(true) { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); } });
}
pub unsafe fn texte(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}
const CIBLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };

fn enumerer() -> Result<Vec<App>> {
    com();
    let mut v = vec![];
    unsafe {
        let d: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let e: IEnumShellItems = d.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut un = [None];
            let mut n = 0;
            if e.Next(&mut un, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(it) = un[0].take() else { break };
            let (Ok(nom), Ok(id)) = (it.GetDisplayName(SIGDN_NORMALDISPLAY), it.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            let (nom, id) = (texte(nom), texte(id));
            let cible = it.cast::<IShellItem2>().and_then(|i| i.GetString(&CIBLE)).map(|p| texte(p)).unwrap_or_default();
            v.push(App { id, nom, cible });
        }
    }
    Ok(v)
}
fn cellule() -> &'static RwLock<Vec<App>> {
    static A: OnceLock<RwLock<Vec<App>>> = OnceLock::new();
    A.get_or_init(|| RwLock::new(enumerer().unwrap_or_default()))
}
pub fn liste() -> Vec<App> { cellule().read().unwrap().clone() }
/// Relit la liste ; vrai si une application est apparue ou partie.
pub fn rafraichir() -> bool {
    let Ok(n) = enumerer() else { return false };
    let mut a = cellule().write().unwrap();
    let change = n.len() != a.len() || n.iter().zip(a.iter()).any(|(x, y)| x.id != y.id);
    *a = n;
    change
}

/// Icône en PNG (data URL). `id` : application du menu Démarrer, ou chemin de fichier.
pub fn icone(id: &str, style: &str, teinte: [u8; 3]) -> Option<String> {
    let cle = format!("{style}{}{id}", if style == "mono" { format!("{teinte:?}") } else { String::new() });
    static C: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let c = C.get_or_init(Default::default);
    if let Some(s) = c.lock().unwrap().get(&cle) { return Some(s.clone()); }
    com();
    let pleine = id.ends_with("?pleine");
    let id = id.split('?').next().unwrap_or(id);
    let corbeille = id.eq_ignore_ascii_case(crate::bureau::CORBEILLE).then(|| unsafe { icone_corbeille(pleine) }).flatten();
    let nom = if Path::new(id).is_absolute() || id.starts_with("::") { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
    let s = match corbeille {
        Some(i) => { let i = crate::icones::styliser(i, style, teinte); png(i.width(), i.height(), i.into_raw())? }
        None => unsafe { extraire(&nom, style, teinte).ok()? },
    };
    let mut c = c.lock().unwrap();
    if c.len() > 600 { c.clear(); }
    c.insert(cle, s.clone());
    Some(s)
}
/// La corbeille a deux images, et celle que Windows donne par défaut n'est pas toujours à jour.
unsafe fn icone_corbeille(pleine: bool) -> Option<image::RgbaImage> {
    let mut b = [0u16; 512];
    let mut n = size_of_val(&b) as u32;
    let cle = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CLSID\\{645FF040-5081-101B-9F08-00AA002F954E}\\DefaultIcon");
    let lu = RegGetValueW(HKEY_CURRENT_USER, cle, if pleine { w!("full") } else { w!("empty") }, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok();
    let v = if lu { String::from_utf16_lossy(b.split(|c| *c == 0).next()?) } else { format!("{}\\System32\\imageres.dll,{}", std::env::var("SystemRoot").ok()?, if pleine { -54 } else { -55 }) };
    let (f, i) = v.rsplit_once(',')?;
    let mut h = HICON::default();
    SHDefExtractIconW(&HSTRING::from(f), i.trim().parse().ok()?, 0, Some(&mut h), None, 128).ok().ok()?;
    let mut info = ICONINFO::default();
    let ok = GetIconInfo(h, &mut info).is_ok();
    let px = if ok { pixels(info.hbmColor) } else { None };
    if ok { let _ = DeleteObject(info.hbmColor.into()); let _ = DeleteObject(info.hbmMask.into()); }
    let _ = DestroyIcon(h);
    let (l, h, mut px) = px?;
    for p in px.chunks_mut(4) { p.swap(0, 2); }
    image::RgbaImage::from_raw(l, h, px)
}
unsafe fn extraire(nom: &str, style: &str, teinte: [u8; 3]) -> Result<String> {
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(nom), None)?;
    let bmp = f.GetImage(SIZE { cx: 128, cy: 128 }, SIIGBF_ICONONLY)?;
    let px = pixels(bmp);
    let _ = DeleteObject(bmp.into());
    let (l, h, mut px) = px.ok_or_else(|| Error::from(E_FAIL))?;
    let opaque = px.chunks(4).all(|p| p[3] == 0);
    for p in px.chunks_mut(4) {
        p.swap(0, 2);
        let a = p[3] as u32;
        if opaque { p[3] = 255 } else if a > 0 && a < 255 { for c in &mut p[..3] { *c = ((*c as u32 * 255) / a).min(255) as u8 } }
    }
    let i = image::RgbaImage::from_raw(l, h, px).ok_or_else(|| Error::from(E_FAIL))?;
    let i = crate::icones::styliser(i, style, teinte);
    png(i.width(), i.height(), i.into_raw()).ok_or_else(|| Error::from(E_FAIL))
}
/// Lit un bitmap en BGRA, de haut en bas.
pub unsafe fn pixels(bmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut b = BITMAP::default();
    GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
    let (l, h) = (b.bmWidth, b.bmHeight.abs());
    if l == 0 || h == 0 { return None; }
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (l * h * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    (n > 0).then_some((l as u32, h as u32, px))
}
pub fn png(l: u32, h: u32, rgba: Vec<u8>) -> Option<String> {
    let mut o = Cursor::new(vec![]);
    image::RgbaImage::from_raw(l, h, rgba)?.write_to(&mut o, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(o.into_inner())))
}

/// Ouvre une adresse dans le navigateur choisi, sinon dans celui de Windows.
pub fn ouvrir_web(url: &str) -> bool {
    com();
    if !url.starts_with("https://") || url.contains(['"', ' ', '\n']) { return false; }
    let n = crate::config::lire().navigateur;
    if matches!(n.as_str(), "chrome" | "msedge" | "firefox" | "brave") {
        let ok = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(format!("{n}.exe")), &HSTRING::from(format!("\"{url}\"")), None, SW_SHOWNORMAL).0 as isize > 32 };
        if ok { return true; }
    }
    ouvrir(url)
}
/// Ouvre une application, un fichier, un dossier ou une page de réglages.
pub fn ouvrir(cible: &str) -> bool {
    com();
    // Ce PC, Corbeille… : désignés par un identifiant.
    if cible.starts_with("::") { let c = format!("shell:{}", cible.split('?').next().unwrap_or(cible)); return unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(c), None, None, SW_SHOWNORMAL).0 as isize > 32 }; }
    let p = Path::new(cible).is_absolute() || cible.starts_with("https://") || cible.starts_with("ms-settings:") || cible.starts_with("ms-screenclip:");
    let c = if p { cible.to_string() } else { format!("shell:AppsFolder\\{cible}") };
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(c), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}

#[cfg(test)]
mod tests {
    /// La corbeille vide et la corbeille pleine ont deux images différentes.
    #[test]
    fn corbeille() {
        super::com();
        let (a, b) = unsafe { (super::icone_corbeille(false).expect("vide"), super::icone_corbeille(true).expect("pleine")) };
        assert_eq!(a.dimensions(), (128, 128));
        assert!(a != b);
    }
}
