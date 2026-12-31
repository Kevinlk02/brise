//! Un petit journal pour comprendre une panne : %USERPROFILE%\.brise\journal.txt
//! Jamais de paroles, de textes copiés ni de clés : seulement des étapes et des codes d'erreur.
use std::{fs, io::Write};
pub fn noter(m: &str) {
    let p = crate::config::dossier().join("journal.txt");
    // Au tout premier lancement, le dossier n'existe pas encore.
    if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
    if fs::metadata(&p).is_ok_and(|m| m.len() > 100_000) { let _ = fs::rename(&p, p.with_extension("ancien.txt")); }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02}.{:03} {m}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds); }
}
