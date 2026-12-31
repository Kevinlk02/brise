#![cfg_attr(not(test), windows_subsystem = "windows")]
mod apps;
mod bureau;
mod claude;
mod config;
mod copies;
mod fenetres;
mod fichiers;
mod icones;
mod installation;
mod journal;
mod maj;
mod media;
mod mesures;
mod panneau;
mod raccourci;
mod statut;
mod systeme;
mod verre;
mod voile;
mod voix;

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicU8, Ordering::SeqCst}, Mutex, OnceLock}, thread, time::Duration};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32}, Threading::*}, UI::{HiDpi::*, Input::KeyboardAndMouse::{VK_A, VK_N}, WindowsAndMessaging::*}}};

// Tailles des fenêtres (transparentes), en pixels à 100 %.
const BARRE: (f64, f64) = (780., 600.);
const DOCK_H: f64 = 840.;
const ILOT: (f64, f64) = (660., 360.);

/// Zones de chaque fenêtre qui reçoivent la souris ; ailleurs, le clic traverse.
static ZONES: Mutex<Option<HashMap<String, Zone>>> = Mutex::new(None);
static BARRE_OUVERTE: AtomicBool = AtomicBool::new(false);
static RELIRE: AtomicBool = AtomicBool::new(false);
/// Une page vient de se charger : tout lui renvoyer.
static RENVOYER: AtomicBool = AtomicBool::new(false);
static RENVOYER_STATUT: AtomicBool = AtomicBool::new(false);
static RENVOYER_MEDIA: AtomicBool = AtomicBool::new(false);
/// 2 : le minuteur sonne, l'îlot se montre même en plein écran.
/// Chaque page ne compte qu'une fois pour l'écran de chargement.
fn pages_pretes(nom: &str) { static P: Mutex<Vec<String>> = Mutex::new(vec![]); let mut p = P.lock().unwrap(); if !p.iter().any(|x| x == nom) { p.push(nom.into()); voile::PRETES.store(p.len() as u32, SeqCst); } }
static PRIORITE: AtomicU8 = AtomicU8::new(0);
/// L'îlot écoute (Ctrl maintenu, dictée) : visible partout.
static ECOUTE: AtomicBool = AtomicBool::new(false);
#[tauri::command]
fn fin_ecoute() { ECOUTE.store(false, SeqCst); }
static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Deserialize, Clone, Copy, Default)]
struct Zone { x: f64, y: f64, l: f64, h: f64 }
#[derive(Clone, Copy, PartialEq)]
struct Ecran { r: (i32, i32, i32, i32), travail_bas: i32, k: f64 }

unsafe fn ecran(m: HMONITOR) -> Ecran {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(m, &mut i);
    let (mut x, mut y) = (96, 96);
    let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    let r = i.rcMonitor;
    Ecran { r: (r.left, r.top, r.right, r.bottom), travail_bas: i.rcWork.bottom, k: x as f64 / 96. }
}
fn ecran_principal() -> Ecran { unsafe { ecran(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)) } }
fn souris() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }
fn placer(f: &WebviewWindow, x: f64, y: f64, l: f64, h: f64) {
    let _ = f.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    let _ = f.set_size(PhysicalSize::new(l.round() as u32, h.round() as u32));
}

// ───────────── La barre de recherche ─────────────
fn basculer_barre(app: &AppHandle) { if BARRE_OUVERTE.load(SeqCst) { let _ = app.emit_to("barre", "fermer", ()); } else { ouvrir_barre(app) } }
fn ouvrir_barre(app: &AppHandle) {
    let Some(f) = app.get_webview_window("barre") else { return };
    if BARRE_OUVERTE.swap(true, SeqCst) { return; }
    let e = unsafe { ecran(MonitorFromPoint(souris(), MONITOR_DEFAULTTONEAREST)) };
    let (l, h) = (BARRE.0 * e.k, BARRE.1 * e.k);
    let x = (e.r.0 + e.r.2) as f64 / 2. - l / 2.;
    let y = e.r.1 as f64 + (e.r.3 - e.r.1) as f64 * 0.20;
    // L'écran est photographié avant que la barre n'apparaisse.
    let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + l).round() as i32, bottom: (y + h).round() as i32 };
    let image = verre::capturer(r);
    placer(&f, x, y, l, h);
    let _ = f.show();
    fenetres::debloquer_premier_plan();
    if let Ok(h) = f.hwnd() { unsafe { let _ = SetForegroundWindow(HWND(h.0 as _)); } }
    let _ = f.set_focus();
    let _ = app.emit_to("barre", "ouvrir", image);
    fichiers::rafraichir();
    thread::spawn(|| if apps::rafraichir() { RELIRE.store(true, SeqCst); if let Some(a) = APP.get() { let _ = a.emit("apps", ()); } });
}
#[tauri::command]
fn barre_fermee(app: AppHandle) { CURSEUR.store(false, SeqCst); if let Some(f) = app.get_webview_window("barre") { let _ = f.hide(); } BARRE_OUVERTE.store(false, SeqCst); }
#[tauri::command(async)]
fn demander_barre(app: AppHandle) { basculer_barre(&app) }

/// Le champ de la barre a vraiment le curseur : la page le dit, elle seule le sait.
static CURSEUR: AtomicBool = AtomicBool::new(false);
#[tauri::command]
fn barre_curseur(oui: bool) { CURSEUR.store(oui, SeqCst); }
/// Donne le curseur à la barre et attend qu'elle l'ait. Un PC lent, ou Windows qui refuse le premier plan, demande plusieurs essais.
pub fn curseur_dans_barre(app: &AppHandle) -> bool {
    let Some(f) = app.get_webview_window("barre") else { return false };
    let (t, mut bon) = (std::time::Instant::now(), 0);
    for i in 0..100 {
        if fenetres::chez_brise() && CURSEUR.load(SeqCst) { bon += 1; if bon >= 4 { journal::noter(&format!("barre : curseur prêt en {} ms", t.elapsed().as_millis())); return true; } } else {
            bon = 0;
            if i % 8 == 7 { fenetres::debloquer_premier_plan(); if let Ok(h) = f.hwnd() { unsafe { let _ = SetForegroundWindow(HWND(h.0 as _)); } } let _ = f.set_focus(); let _ = app.emit_to("barre", "curseur", ()); }
        }
        thread::sleep(Duration::from_millis(40));
    }
    journal::noter(&format!("barre : pas de curseur, page {}, devant {}", CURSEUR.load(SeqCst), fenetres::devant()));
    false
}

// ───────────── Commandes de l'interface ─────────────
#[derive(Serialize)]
struct AppVue { id: String, nom: String, usages: u32 }
#[tauri::command(async)]
fn lister_apps() -> Vec<AppVue> {
    let c = config::lire();
    apps::liste().into_iter().map(|a| AppVue { usages: c.usages.get(&a.id).copied().unwrap_or(0), id: a.id, nom: a.nom }).collect()
}
#[tauri::command(async)]
fn icone(id: String, style: String, teinte: String) -> Option<String> {
    let n = u32::from_str_radix(teinte.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    apps::icone(&id, &style, [(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
#[derive(Serialize, Clone)]
struct Apparence { theme: String, icones: String, bureau: String, fond: String, fond_nuit: String }
#[tauri::command(async)]
fn apparence() -> Apparence { let c = config::lire(); Apparence { theme: c.theme, icones: c.icones, bureau: c.bureau, fond: c.fond, fond_nuit: c.fond_nuit } }
#[tauri::command(async)]
fn changer_apparence(app: AppHandle, theme: Option<String>, icones: Option<String>, bureau: Option<String>, fond: Option<String>, fond_nuit: Option<String>) {
    config::modifier(|c| { if let Some(t) = theme { c.theme = t } if let Some(i) = icones { c.icones = i } 
        // Le fond animé passe devant les icônes de Windows : l'un remplace l'autre.
        if let Some(b) = bureau { if b == "windows" { c.fond.clear() } c.bureau = b }
        if let Some(f) = fond { if !f.is_empty() && c.bureau == "windows" { c.bureau = "verre".into() } if !f.is_empty() { c.fonds_vus = true }
            // Changer seulement le jour laisse la nuit comme elle était.
            if fond_nuit.is_none() && c.fond_nuit.is_empty() && !f.is_empty() { c.fond_nuit = c.fond.clone() }
            c.fond = f;
        }
        if let Some(n) = fond_nuit { c.fond_nuit = n }
    });
    let _ = app.emit("apparence", apparence());
}
#[tauri::command(async)]
fn ouvrir(cible: String) -> bool {
    if cible.starts_with("https://") { return apps::ouvrir_web(&cible); }
    let ok = apps::ouvrir(&cible);
    if ok && !cible.starts_with("https://") { config::modifier(|c| *c.usages.entry(cible).or_default() += 1); }
    ok
}
#[tauri::command(async)]
fn chercher_fichiers(q: String) -> Vec<fichiers::Trouve> { fichiers::chercher(&q) }
#[tauri::command(async)]
fn fenetre(action: String, hwnd: isize) { match action.as_str() { "activer" => fenetres::activer(hwnd), "reduire" => fenetres::reduire(hwnd), "fermer" => fenetres::fermer(hwnd), _ => {} } }
#[tauri::command(async)]
fn epingles() -> Vec<String> {
    if let Some(e) = config::lire().epingles { return e; }
    // Premier lancement : on reprend ce qui est épinglé à la barre des tâches.
    let l = apps::liste();
    let d = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar");
    let mut v: Vec<String> = l.iter().filter(|a| a.id == "Microsoft.Windows.Explorer").map(|a| a.id.clone()).collect();
    for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = f.path().file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        if let Some(a) = l.iter().find(|a| a.nom.to_lowercase() == n) { if !v.contains(&a.id) { v.push(a.id.clone()); } }
    }
    config::modifier(|c| c.epingles = Some(v.clone()));
    v
}
/// La grille d'accueil : épinglées, plus utilisées, puis celles qui ont un raccourci sur le bureau.
#[tauri::command(async)]
fn favoris() -> Vec<String> {
    let l = apps::liste();
    let mut v = epingles();
    let mut u: Vec<_> = config::lire().usages.into_iter().filter(|(id, _)| l.iter().any(|a| a.id == *id)).collect();
    u.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.extend(u.into_iter().map(|x| x.0));
    let mut noms: Vec<String> = fichiers::bureaux().into_iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
        .filter_map(|f| f.path().file_stem().map(|s| s.to_string_lossy().to_lowercase())).collect();
    noms.sort();
    v.extend(noms.iter().filter_map(|n| l.iter().find(|a| a.nom.to_lowercase() == *n).map(|a| a.id.clone())));
    let mut vus = std::collections::HashSet::new();
    v.retain(|i| vus.insert(i.clone()));
    v
}
/// Les noms que l'utilisateur dira le plus : ils aident Whisper à bien les écrire.
pub fn noms_favoris() -> Vec<String> {
    let l = apps::liste();
    let court = |n: &str| n.replace(['\r', '\n', ','], " ").split_whitespace().filter(|m| !matches!(*m, "Adobe" | "Microsoft" | "Google") && !m.starts_with(|c: char| c.is_ascii_digit())).collect::<Vec<_>>().join(" ");
    std::iter::once(config::lire().nom).chain(favoris().iter().filter_map(|i| l.iter().find(|a| a.id == *i)).map(|a| court(&a.nom)).filter(|n| !n.is_empty() && n.chars().count() <= 24)).take(24).collect()
}
#[tauri::command(async)]
fn enregistrer_epingles(ids: Vec<String>) { config::modifier(|c| c.epingles = Some(ids)); }
#[tauri::command]
fn zone(f: WebviewWindow, zone: Zone) { ZONES.lock().unwrap().get_or_insert_default().insert(f.label().into(), zone); }
#[derive(Serialize)]
struct Fond { image: Option<String>, l: f64, h: f64, x: f64, y: f64 }
/// La copie floue du fond animé, donnée par la page du bureau : le verre du dock la montre à la place du fond de Windows.
static FOND_ANIME: Mutex<Option<String>> = Mutex::new(None);
#[tauri::command(async)]
fn fond_anime(app: AppHandle, image: Option<String>) { let mut f = FOND_ANIME.lock().unwrap(); if *f != image { *f = image; drop(f); let _ = app.emit_to("dock", "fond", ()); } }
/// Le fond d'écran flouté et la position de la fenêtre dans l'écran.
#[tauri::command(async)]
fn fond(f: WebviewWindow) -> Fond {
    let e = ecran_principal();
    let (l, h) = ((e.r.2 - e.r.0) as f64, (e.r.3 - e.r.1) as f64);
    let p = f.outer_position().unwrap_or_default();
    Fond { image: FOND_ANIME.lock().unwrap().clone().or_else(|| verre::fond(l as u32, h as u32)), l: l / e.k, h: h / e.k, x: (p.x - e.r.0) as f64 / e.k, y: (p.y - e.r.1) as f64 / e.k }
}
/// Les cases du bureau qui reçoivent la souris ; `tout` pendant un déplacement.
static CASES: Mutex<(Vec<Zone>, bool)> = Mutex::new((vec![], false));
#[tauri::command]
fn cases_bureau(cases: Vec<Zone>) { CASES.lock().unwrap().0 = cases; }
#[tauri::command]
fn saisie_bureau(oui: bool) { CASES.lock().unwrap().1 = oui; }
#[tauri::command(async)]
fn deplacer_icone(id: String, x: i32, y: i32) { bureau::deplacer(&id, x, y); RENVOYER_BUREAU.store(true, SeqCst); }
#[tauri::command(async)]
fn menu_icone(id: String) { bureau::menu(&id) }
static RENVOYER_BUREAU: AtomicBool = AtomicBool::new(false);
/// Une fenêtre occupe tout l'écran principal.
static COUVERT: AtomicBool = AtomicBool::new(false);
/// Suit la liste du bureau et tient notre calque à sa place.
fn guetter_bureau(app: AppHandle) {
    let Some(f) = app.get_webview_window("bureau") else { return };
    let Ok(h) = f.hwnd() else { return };
    let h = HWND(h.0 as _);
    let (mut avant, mut dernier, mut traverse) = (bureau::Bureau::default(), None::<Ecran>, true);
    let mut anime = None;
    let mut t = Rythme::new();
    loop {
        t.attendre();
        let (icones, fond) = { let c = config::lire(); (matches!(c.bureau.as_str(), "verre" | "tuiles"), !c.fond.is_empty()) };
        let dessine = icones || fond;
        if t.tous(12) {
            // La liste de Windows ne disparaît qu'une fois la nôtre prête.
            bureau::montrer_windows(match config::lire().bureau.as_str() { "windows" => true, "masque" => false, _ => avant.elements.is_empty() });
            unsafe { if IsWindowVisible(h).as_bool() != dessine { let _ = ShowWindow(h, if dessine { SW_SHOWNOACTIVATE } else { SW_HIDE }); } }
            if !dessine { continue; }
            bureau::empiler(h);
            let e = ecran_principal();
            if dernier != Some(e) { placer(&f, e.r.0 as f64, e.r.1 as f64, (e.r.2 - e.r.0) as f64, (e.r.3 - e.r.1) as f64); dernier = Some(e); }
        }
        if !dessine { continue; }
        let renvoyer = RENVOYER_BUREAU.swap(false, SeqCst);
        // Le fond ne bouge que branché, et si quelqu'un peut le voir.
        if t.tous(30) || renvoyer {
            let a = Some(fond && !COUVERT.load(SeqCst) && statut::secteur() && fenetres::session_ouverte());
            if a != anime || renvoyer { let _ = app.emit_to("bureau", "anime", a); anime = a; }
        }
        if t.tous(110) || renvoyer {
            if let Ok(b) = if icones { bureau::lire() } else { Ok(Default::default()) } { if b != avant || renvoyer { let _ = app.emit_to("bureau", "elements", &b); avant = b; } }
        }
        let Some(e) = dernier else { continue };
        let p = souris();
        let c = CASES.lock().unwrap();
        let sur = c.1 || c.0.iter().any(|z| dans(p, (e.r.0 as f64, e.r.1 as f64), *z, e.k));
        drop(c);
        if sur == traverse { traverse = !sur; unsafe { styler(h, traverse, false); } if traverse { let _ = app.emit_to("bureau", "survol", false); } }
    }
}
#[tauri::command(async)]
fn media_action(action: String) { media::agir(&action) }
#[tauri::command]
fn minuteur(app: AppHandle, secondes: u32) { let _ = app.emit_to("ilot", "minuteur", secondes); }
#[tauri::command(async)]
fn mesures() -> mesures::Mesures { mesures::lire() }
#[tauri::command(async)]
fn batterie() -> Option<(u8, bool)> { statut::batterie() }
#[tauri::command(async)]
fn media_temps() -> (f64, f64) { media::temps() }
#[tauri::command(async)]
fn copies() -> (Vec<copies::Vue>, bool) { (copies::liste(), copies::PAUSE.load(SeqCst)) }
#[tauri::command(async)]
fn copie(action: String, id: Option<u32>) -> bool {
    match action.as_str() { "reprendre" => copies::recopier(id.unwrap_or(0)), "vider" => { copies::vider(); true } "pause" => { let p = !copies::PAUSE.fetch_xor(true, SeqCst); config::modifier(|c| c.copies_pause = p); true } _ => false }
}
#[tauri::command(async)]
fn lire_notes() -> Vec<String> { std::fs::read_to_string(notes()).unwrap_or_default().lines().rev().filter_map(|l| l.strip_prefix("- ")).take(12).map(Into::into).collect() }
/// Le compagnon : écouter, réfléchir avec Claude, retenir.
#[tauri::command(async)]
fn ecouter(app: AppHandle) { voix::ecouter(app, voix::Usage::Demande) }
#[tauri::command(async)]
fn rallumer_micro() -> bool { systeme::rallumer_micro() }
#[tauri::command(async)]
fn voix_texte() { voix::texte_recu() }
#[tauri::command]
fn voix_absente(app: AppHandle) { voix::absente(&app) }
#[tauri::command]
fn demande(app: AppHandle, texte: String) { ECOUTE.store(true, SeqCst); let _ = app.emit_to("ilot", "demande", texte); }
#[tauri::command(async)]
fn chercher_dans_barre(app: AppHandle, texte: String) { ouvrir_barre(&app); let _ = app.emit_to("barre", "texte", texte); }
#[derive(Serialize)]
struct Compagnon { nom: String, claude: bool }
#[tauri::command(async)]
fn compagnon() -> Compagnon { Compagnon { nom: config::lire().nom, claude: claude::connecte() } }
#[tauri::command(async)]
fn renommer(nom: String) { config::modifier(|c| c.nom = nom.chars().take(20).collect()); }
#[tauri::command]
async fn demander_claude(texte: String) -> std::result::Result<claude::Reponse, String> { claude::demander(texte).await.map_err(Into::into) }
#[tauri::command]
async fn connecter_claude(app: AppHandle, cle: String) -> std::result::Result<(), String> {
    claude::verifier(cle.clone()).await?;
    if !claude::ranger_cle(&cle) { return Err("coffre".into()); }
    let _ = app.emit("compagnon", ());
    Ok(())
}
#[tauri::command(async)]
fn oublier_claude(app: AppHandle) { claude::oublier_cle(); let _ = app.emit("compagnon", ()); }
#[tauri::command(async)]
fn fermer_app(id: String) -> usize { let v: Vec<_> = fenetres::Lecteur::default().lire().into_iter().filter(|f| f.app == id).collect(); v.iter().for_each(|f| fenetres::fermer(f.hwnd)); v.len() }
/// Les nouvelles versions : chercher maintenant, ou installer celle qui est prête.
#[tauri::command]
async fn chercher_version() -> std::result::Result<Option<String>, String> { maj::chercher().await.map_err(Into::into) }
#[tauri::command]
async fn installer_version() -> std::result::Result<(), String> { maj::installer().await.map_err(Into::into) }
fn notes() -> std::path::PathBuf { config::dossier().join("notes.txt") }
#[tauri::command(async)]
fn noter(texte: String) -> bool {
    use std::io::Write;
    let _ = std::fs::create_dir_all(notes().parent().unwrap());
    std::fs::OpenOptions::new().create(true).append(true).open(notes()).and_then(|mut f| writeln!(f, "- {}", texte.replace(['\r', '\n'], " "))).is_ok()
}
#[tauri::command(async)]
fn ouvrir_notes() -> bool { notes().exists() && apps::ouvrir(&notes().to_string_lossy()) }
#[tauri::command(async)]
fn lire_statut() -> statut::Statut { statut::lire() }
#[tauri::command]
fn pret(f: WebviewWindow) { pages_pretes(f.label()); RENVOYER.store(true, SeqCst); RENVOYER_MEDIA.store(true, SeqCst); RENVOYER_STATUT.store(true, SeqCst); RENVOYER_BUREAU.store(true, SeqCst); }
#[tauri::command]
fn ilot_priorite(niveau: u8) { PRIORITE.store(niveau, SeqCst); }
#[tauri::command]
fn humeur(app: AppHandle, etat: String) { let _ = app.emit_to("ilot", "humeur", etat); }
#[tauri::command(async)]
fn sonner() { systeme::sonner() }
#[derive(Serialize)]
struct Etat { dock: bool, ilot: bool, barre_windows_masquee: bool, demarrage: bool, annonces: bool, touche_windows: bool, fonds_vus: bool, version: Option<String> }
#[tauri::command(async)]
fn etat() -> Etat { let c = config::lire(); Etat { dock: c.dock, ilot: c.ilot, barre_windows_masquee: c.barre_windows_masquee, demarrage: systeme::au_demarrage(), annonces: c.annonces, touche_windows: c.touche_windows, fonds_vus: c.fonds_vus, version: maj::nouvelle() } }
#[tauri::command(async)]
fn commande(app: AppHandle, nom: String, valeur: Option<f32>) {
    match nom.as_str() {
        "volume" => systeme::regler_volume(valeur.unwrap_or(50.) / 100.),
        "muet" => systeme::muet(),
        "verrouiller" => systeme::verrouiller(),
        "veille" => systeme::veille(),
        "volume-delta" => systeme::regler_volume((systeme::lire_volume().0 as f32 + valeur.unwrap_or(0.)) / 100.),
        "silence" => systeme::silence(valeur == Some(1.)),
        "radio-wifi" => statut::regler_radio("wifi", valeur == Some(1.)),
        "radio-bluetooth" => statut::regler_radio("bluetooth", valeur == Some(1.)),
        "luminosite" => statut::regler_luminosite(valeur.unwrap_or(60.) as u8),
        "wifi" | "bluetooth" => { statut::basculer_radio(&nom); }
        "notifications" => fenetres::avec_windows(VK_N),
        "reglages-rapides" => fenetres::avec_windows(VK_A),
        "barre-windows" => systeme::masquer_barre_windows(!config::lire().barre_windows_masquee),
        "demarrage" => systeme::basculer_demarrage(),
        "dock" => config::modifier(|c| c.dock = !c.dock),
        "ilot" => config::modifier(|c| c.ilot = !c.ilot),
        "touche-windows" => { config::modifier(|c| c.touche_windows = !c.touche_windows); raccourci::TOUCHE_WINDOWS.store(config::lire().touche_windows, SeqCst); }
        // La barre de Brise finit d'abord de se fermer.
        "menu-demarrer" => { thread::sleep(Duration::from_millis(300)); fenetres::menu_demarrer(); }
        "fonds-vus" => config::modifier(|c| c.fonds_vus = true),
        "annonces" => config::modifier(|c| c.annonces = !c.annonces),
        "quitter" => app.exit(0),
        _ => {}
    }
    RENVOYER_STATUT.store(true, SeqCst);
}

// ───────────── Surveillance : souris, fenêtres, écran ─────────────
fn dans(p: POINT, o: (f64, f64), z: Zone, k: f64) -> bool {
    let (x, y) = ((p.x as f64 - o.0) / k, (p.y as f64 - o.1) / k);
    x >= z.x && x < z.x + z.l && y >= z.y && y < z.y + z.h
}
fn guetter(app: AppHandle) {
    let (Some(dock), Some(ilot)) = (app.get_webview_window("dock"), app.get_webview_window("ilot")) else { return };
    let mut lecteur = fenetres::Lecteur::default();
    let mut fen = vec![];
    let mut dernier: Option<Ecran> = None;
    let mut date = verre::date_fond();
    let (mut traverse, mut visible) = ([true; 2], [None::<bool>; 2]);
    let mut couvert = false;
    let mut au_bord = [0u32; 2];
    let mut t = Rythme::new();
    loop {
        t.attendre();
        if RENVOYER.swap(false, SeqCst) { let _ = app.emit_to("dock", "fenetres", &fen); visible = [None; 2]; }
        if t.tous(12) {
            if RELIRE.swap(false, SeqCst) { lecteur.oublier(); }
            let n = lecteur.lire();
            if n != fen { let _ = app.emit_to("dock", "fenetres", &n); fen = n; }
            let e = ecran_principal();
            if dernier != Some(e) {
                let l = (e.r.2 - e.r.0) as f64;
                placer(&dock, e.r.0 as f64, e.travail_bas as f64 - DOCK_H * e.k, l, DOCK_H * e.k);
                placer(&ilot, e.r.0 as f64 + l / 2. - ILOT.0 * e.k / 2., e.r.1 as f64, ILOT.0 * e.k, ILOT.1 * e.k);
                dernier = Some(e);
                let _ = app.emit("fond", ());
            }
            // « Afficher le bureau » (Win+D) peut masquer nos fenêtres : elles reviennent.
            for f in [&dock, &ilot] { if let Ok(h) = f.hwnd() { let h = HWND(h.0 as _); unsafe { if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); } } } }
            // Fenêtre agrandie ou plein écran : elle a tout l'écran pour elle.
            let h = HWND(lecteur.active as _);
            let mut r = RECT::default();
            couvert = unsafe {
                fen.iter().any(|f| f.hwnd == lecteur.active && !f.reduite) && GetWindowRect(h, &mut r).is_ok()
                    && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
                    && (IsZoomed(h).as_bool() || (r.left <= e.r.0 && r.top <= e.r.1 && r.right >= e.r.2 && r.bottom >= e.r.3))
            };
            COUVERT.store(couvert, SeqCst);
        }
        if t.tous(60) && config::lire().barre_windows_masquee { systeme::tenir_barre_masquee(); }
        if t.tous(180) { let d = verre::date_fond(); if d != date { date = d; let _ = app.emit("fond", ()); } }
        let Some(e) = dernier else { continue };
        let p = souris();
        let z = ZONES.lock().unwrap().clone().unwrap_or_default();
        let c = config_rapide(t.tous(15));
        let l = (e.r.2 - e.r.0) as f64;
        let o = [(e.r.0 as f64, e.travail_bas as f64 - DOCK_H * e.k), (e.r.0 as f64 + l / 2. - ILOT.0 * e.k / 2., e.r.1 as f64)];
        let sur = [z.get("dock").is_some_and(|z| dans(p, o[0], *z, e.k)), z.get("ilot").is_some_and(|z| dans(p, o[1], *z, e.k))];
        // Rester un instant contre le bord bas (ou haut, au centre) rappelle le dock (ou l'îlot).
        let milieu = (p.x as f64 - (e.r.0 as f64 + l / 2.)).abs();
        let touche = [p.y >= e.r.3 - 2 && milieu < l * 0.35, p.y <= e.r.1 + 1 && milieu < 110. * e.k];
        for i in 0..2 { au_bord[i] = if touche[i] { au_bord[i] + (t.t - t.avant) as u32 } else { 0 }; }
        let garde = |i: usize| au_bord[i] >= 12 || (visible[i] == Some(true) && sur[i]);
        let montre = [c.0 && (!couvert || garde(0)), c.1 && (!couvert || garde(1) || ECOUTE.load(SeqCst) || PRIORITE.load(SeqCst) == 2)];
        for (i, (f, nom)) in [(&dock, "dock"), (&ilot, "ilot")].into_iter().enumerate() {
            if visible[i] != Some(montre[i]) { visible[i] = Some(montre[i]); let _ = app.emit_to(nom, "visible", montre[i]); }
            let tr = !(montre[i] && sur[i]);
            if tr != traverse[i] { traverse[i] = tr; if let Ok(h) = f.hwnd() { unsafe { styler(HWND(h.0 as _), tr, true); } } let _ = app.emit_to(nom, "survol", !tr); }
        }
    }
}
/// Un tic toutes les 16 ms quand la souris bouge, toutes les 64 ms quand elle se repose.
struct Rythme { p: POINT, calme: u32, avant: u64, t: u64 }
impl Rythme {
    fn new() -> Self { Self { p: POINT::default(), calme: 0, avant: 0, t: 0 } }
    fn attendre(&mut self) {
        let pas = if self.calme > 60 { 4 } else { 1 };
        thread::sleep(Duration::from_millis(16 * pas));
        self.avant = self.t;
        self.t += pas;
        let p = souris();
        if p == self.p { self.calme = self.calme.saturating_add(1) } else { self.calme = 0; self.p = p }
    }
    /// Vrai une fois tous les `n` tics de 16 ms.
    fn tous(&self, n: u64) -> bool { self.avant == 0 || self.t / n != self.avant / n }
}
/// Les réglages dock/îlot, relus quatre fois par seconde environ.
fn config_rapide(relire: bool) -> (bool, bool) {
    static C: Mutex<(bool, bool)> = Mutex::new((true, true));
    let mut c = C.lock().unwrap();
    if relire { let n = config::lire(); *c = (n.dock, n.ilot); }
    *c
}

/// Fenêtre d'habillage : jamais activée, absente d'Alt+Tab, et traversée par la souris si demandé.
/// Ne pas mélanger avec `set_ignore_cursor_events` : tao réécrit les styles et masque la fenêtre.
unsafe fn styler(h: HWND, traverse: bool, dessus: bool) {
    let fixe = (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | if dessus { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) }).0 as isize;
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_APPWINDOW.0 as isize) | fixe;
    let t = WS_EX_TRANSPARENT.0 as isize;
    SetWindowLongPtrW(h, GWL_EXSTYLE, if traverse { ex | t } else { ex & !t });
}

fn creer(app: &AppHandle, nom: &str, l: f64, h: f64) -> tauri::Result<WebviewWindow> {
    let mut f = WebviewWindowBuilder::new(app, nom, WebviewUrl::App(format!("{nom}.html").into()));
    // Une version d'essai ne partage pas le dossier d'affichage de la vraie Brise.
    if cfg!(debug_assertions) && std::env::var_os("BRISE_ESSAI").is_some() { f = f.data_directory(config::dossier().join("web")); }
    let f = f
        .title("Brise").inner_size(l, h).position(-9000., -9000.)
        .transparent(true).decorations(false).shadow(false).resizable(false).maximizable(false)
        // Sans cela, Chromium cesse de dessiner quand il croit la fenêtre recouverte.
        .additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion,Translate,AutofillServerCommunication,OptimizationHints,MediaRouter,SpareRendererForSitePerProcess,BackForwardCache --renderer-process-limit=1 --disable-background-networking --disable-component-update --disable-sync --disable-extensions --js-flags=--max-old-space-size=96{}", if cfg!(debug_assertions) { " --remote-debugging-port=9333" } else { "" }))
        // Ces fenêtres n'affichent que les pages rangées dans Brise, jamais un site.
        .on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost") || u.as_str() == "about:blank")
        .always_on_top(nom != "bureau").skip_taskbar(true).visible(false).focused(false).build()?;
    unsafe {
        let hw = HWND(f.hwnd()?.0 as _);
        if nom != "barre" { styler(hw, true, nom != "bureau"); if nom != "bureau" { let _ = ShowWindow(hw, SW_SHOWNOACTIVATE); } }
    }
    Ok(f)
}

/// Attend la fin de Brise : si elle s'arrête brutalement, la barre Windows revient quand même.
fn garder(pid: u32) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(p, INFINITE); }
        thread::sleep(Duration::from_millis(1500));
        // Une nouvelle Brise a déjà pris le relais : ne rien faire.
        if OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &config::nom("Local\\BriseInterface")).is_ok() { return; }
    }
    if fermeture_de_session() { return; }
    panneau::rendre();
    if config::lire().barre_windows_masquee { systeme::barre_windows(true); }
    bureau::montrer_windows(true);
}
/// Windows s'éteint : laisser la barre masquée évite de la voir au prochain démarrage.
fn fermeture_de_session() -> bool { unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--gardien") { if let Some(p) = args.get(i + 1).and_then(|p| p.parse().ok()) { garder(p); } return; }
    // Secours : « brise.exe --restaurer » remet la barre Windows.
    if std::env::args().any(|a| a == "--restaurer") { systeme::masquer_barre_windows(false); bureau::montrer_windows(true); return; }
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    if args.iter().any(|a| a == "--desinstaller") { return installation::desinstaller(); }
    if let Ok(e) = std::env::current_exe() { if installation::est_installateur(&e) {
        // Même règle pour ce que Windows charge en cours de route : System32, pas « Téléchargements ».
        unsafe { let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); }
        return if args.iter().any(|a| a == "--maj") { installation::mettre_a_jour(&e) } else { installation::installer(&e) };
    } }
    // Les programmes lancés par leur nom ne doivent jamais venir du dossier courant.
    if let Ok(w) = std::env::var("SystemRoot") { let _ = std::env::set_current_dir(format!("{w}\\System32")); }
    let _verrou = unsafe { CreateMutexW(None, false, &config::nom("Local\\BriseInterface")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { return; }
    if args.iter().any(|a| a == "--demarrage") { voile::lever(); }
    journal::noter(concat!("Brise ", env!("CARGO_PKG_VERSION"), " démarre"));
    let a_jour = args.iter().any(|a| a == "--a-jour");
    tauri::Builder::default()
        // Sinon la fenêtre de devant capte le clavier, et notre crochet n'entend plus rien tant que la barre est ouverte.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .invoke_handler(tauri::generate_handler![barre_fermee, demander_barre, lister_apps, icone, ouvrir, chercher_fichiers, fenetre, epingles, favoris, enregistrer_epingles, zone, fond, fond_anime, media_action, minuteur, mesures, batterie, media_temps, copies, copie, lire_notes, ecouter, rallumer_micro, voix_absente, voix_texte, barre_curseur, demande, chercher_dans_barre, compagnon, renommer, demander_claude, chercher_version, installer_version, connecter_claude, oublier_claude, fermer_app, noter, ouvrir_notes, lire_statut, apparence, changer_apparence, cases_bureau, saisie_bureau, deplacer_icone, menu_icone, fin_ecoute, pret, ilot_priorite, humeur, sonner, etat, commande])
        .setup(move |app| {
            let a = app.handle().clone();
            let _ = APP.set(a.clone());
            let barre = creer(&a, "barre", BARRE.0, BARRE.1)?;
            creer(&a, "dock", 1200., DOCK_H)?;
            creer(&a, "ilot", ILOT.0, ILOT.1)?;
            creer(&a, "bureau", 1200., 700.)?;
            let b = a.clone();
            barre.on_window_event(move |e| if let WindowEvent::Focused(false) = e {
                // Le panneau de Windows prend parfois le curseur en s'ouvrant : la barre le reprend au lieu de se fermer.
                if voix::demande_recente() {
                    let b = b.clone();
                    thread::spawn(move || { thread::sleep(Duration::from_millis(120)); journal::noter(&format!("barre : curseur perdu, devant {}", fenetres::devant())); if curseur_dans_barre(&b) { voix::relancer(&b); } });
                } else { let _ = b.emit_to("barre", "fermer", ()); }
            });
            if config::lire().barre_windows_masquee { systeme::barre_windows(false); }
            fichiers::rafraichir();
            let b = a.clone();
            installation::attendre_fermeture(move || b.exit(0));
            if !cfg!(debug_assertions) && !voix::par_windows() { voix::lancer(&a); }
            let b = a.clone();
            // Au cas où Brise se serait arrêtée en pleine dictée.
            thread::spawn(panneau::rendre);
            raccourci::TOUCHE_WINDOWS.store(config::lire().touche_windows, SeqCst);
            raccourci::ecouter(move |g| {
                // Le crochet clavier doit rendre la main tout de suite.
                let b = b.clone();
                thread::spawn(move || match g {
                    raccourci::Geste::Barre => basculer_barre(&b),
                    raccourci::Geste::Prepare => { ECOUTE.store(true, SeqCst); let _ = b.emit_to("ilot", "dictee", "prepare"); }
                    raccourci::Geste::Micro => voix::ouvrir_micro(true),
                    raccourci::Geste::Annule => { voix::ouvrir_micro(false); journal::noter("geste : annulé"); ECOUTE.store(false, SeqCst); let _ = b.emit_to("ilot", "dictee", "non"); }
                    raccourci::Geste::Dicte => {
                        // Sur le bureau, on parle au compagnon ; dans un logiciel, il écrit ce qu'on dit.
                        let bureau = fenetres::sur_bureau() || fenetres::chez_brise();
                        journal::noter(if bureau { "geste : dictée, bureau" } else { "geste : dictée, logiciel" });
                        let _ = b.emit_to("ilot", "dictee", "non");
                        voix::ecouter(b, if bureau { voix::Usage::Demande } else { voix::Usage::Dictee });
                    }
                });
            });
            let b = a.clone();
            maj::guetter(move |v| { let _ = b.emit_to("ilot", "version", v); });
            if a_jour { let b = a.clone(); thread::spawn(move || { thread::sleep(Duration::from_secs(4)); let _ = b.emit_to("ilot", "a-jour", env!("CARGO_PKG_VERSION")); }); }
            let b = a.clone();
            copies::suivre(move || { let _ = b.emit_to("ilot", "copies", ()); });
            let b = a.clone();
            systeme::suivre_volume(move |v, m| { let _ = b.emit_to("ilot", "volume", (v, m)); RENVOYER_STATUT.store(true, SeqCst); });
            // Une application installée apparaît d'elle-même, déjà au format du thème.
            let b = a.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(45));
                if apps::rafraichir() { RELIRE.store(true, SeqCst); let _ = b.emit("apps", ()); }
            });
            let b = a.clone();
            thread::spawn(move || guetter(b));
            let b = a.clone();
            thread::spawn(move || guetter_bureau(b));
            let b = a.clone();
            thread::spawn(move || {
                let mut avant = None;
                loop {
                    let s = Some(statut::lire());
                    if s != avant || RENVOYER_STATUT.swap(false, SeqCst) { let _ = b.emit_to("dock", "statut", &s); avant = s; }
                    // Le réseau et les radios bougent peu ; un changement de volume ou un clic réveille tout de suite.
                    for _ in 0..20 { thread::sleep(Duration::from_millis(200)); if RENVOYER_STATUT.load(SeqCst) { break; } }
                }
            });
            if let (Ok(e), id) = (std::env::current_exe(), std::process::id()) { let _ = std::process::Command::new(e).args(["--gardien", &id.to_string()]).spawn(); }
            thread::spawn(move || {
                let mut avant = media::Media::default();
                loop {
                    let m = media::lire(&avant);
                    if m != avant || RENVOYER_MEDIA.swap(false, SeqCst) { let _ = a.emit_to("ilot", "media", &m); avant = m; }
                    thread::sleep(Duration::from_millis(1000));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Brise n'a pas pu démarrer")
        .run(|_, e| if let tauri::RunEvent::Exit = e {
            if fermeture_de_session() { return; }
            bureau::montrer_windows(true);
            // La barre Windows revient toujours quand Brise s'arrête.
            if config::lire().barre_windows_masquee { systeme::barre_windows(true); }
        });
}
