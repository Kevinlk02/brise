//! Index des fichiers personnels, gardé en mémoire uniquement.
use crate::config;
use serde::Serialize;
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Mutex, RwLock}, time::{Duration, Instant}};
use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};

struct Entree { nom: String, bas: String, chemin: String, dossier: bool }
#[derive(Serialize)]
pub struct Trouve { nom: String, chemin: String, dossier: bool }

static INDEX: RwLock<Vec<Entree>> = RwLock::new(vec![]);
static DERNIER: Mutex<Option<Instant>> = Mutex::new(None);
static ENCOURS: AtomicBool = AtomicBool::new(false);
const MAX: usize = 80_000;
const PROFONDEUR: usize = 5;

pub fn simplifier(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o', 'ù' | 'û' | 'ü' | 'ú' => 'u', 'ç' => 'c', 'ñ' => 'n', '_' | '-' => ' ', c => c,
    }).collect()
}
fn dossiers_windows(ids: &[&windows::core::GUID]) -> Vec<PathBuf> {
    ids.iter().filter_map(|id| unsafe {
        let p = SHGetKnownFolderPath(*id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }).collect()
}
pub fn bureaux() -> Vec<PathBuf> { dossiers_windows(&[&FOLDERID_Desktop, &FOLDERID_PublicDesktop]) }
fn racines() -> Vec<PathBuf> {
    let mut v = dossiers_windows(&[&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Videos, &FOLDERID_Music]);
    v.extend(config::lire().dossiers.iter().map(PathBuf::from));
    v
}
/// En largeur d'abord : les fichiers proches de la racine passent avant le plafond.
fn parcourir(racines: Vec<PathBuf>) -> Vec<Entree> {
    let mut v = vec![];
    let mut file: std::collections::VecDeque<(PathBuf, usize)> = racines.into_iter().map(|r| (r, 0)).collect();
    while let Some((d, n)) = file.pop_front() {
        let Ok(l) = fs::read_dir(&d) else { continue };
        for e in l.flatten() {
            if v.len() >= MAX { return v; }
            let nom = e.file_name().to_string_lossy().into_owned();
            let Ok(t) = e.file_type() else { continue };
            if nom.starts_with(['.', '~', '$']) || nom.eq_ignore_ascii_case("desktop.ini") || t.is_symlink() { continue; }
            if t.is_dir() {
                if matches!(nom.as_str(), "node_modules" | "target" | "__pycache__" | "venv" | "dist" | "build") { continue; }
                if n + 1 < PROFONDEUR { file.push_back((e.path(), n + 1)); }
            }
            v.push(Entree { bas: simplifier(&nom), nom, chemin: e.path().to_string_lossy().into_owned(), dossier: t.is_dir() });
        }
    }
    v
}
/// Relit l'index en arrière-plan s'il a plus de deux minutes.
pub fn rafraichir() {
    if DERNIER.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(120)) || ENCOURS.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(|| {
        let v = parcourir(racines());
        *INDEX.write().unwrap() = v;
        *DERNIER.lock().unwrap() = Some(Instant::now());
        ENCOURS.store(false, Ordering::SeqCst);
    });
}
pub fn chercher(q: &str) -> Vec<Trouve> {
    let q = simplifier(q);
    let mots: Vec<&str> = q.split_whitespace().collect();
    if mots.is_empty() || q.trim().len() < 2 { return vec![]; }
    let i = INDEX.read().unwrap();
    let mut r: Vec<(i32, &Entree)> = i.iter().filter(|e| mots.iter().all(|m| e.bas.contains(m))).map(|e| {
        let mut n = if e.bas.starts_with(mots[0]) { 0 } else if e.bas.contains(&format!(" {}", mots[0])) { 20 } else { 60 };
        n += Path::new(&e.chemin).components().count() as i32 * 4 + e.bas.len() as i32 / 4 - e.dossier as i32 * 6;
        (n, e)
    }).collect();
    r.sort_by_key(|x| x.0);
    r.into_iter().take(6).map(|(_, e)| Trouve { nom: e.nom.clone(), chemin: e.chemin.clone(), dossier: e.dossier }).collect()
}
