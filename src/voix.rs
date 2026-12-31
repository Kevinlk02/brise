//! L'écoute du compagnon. Le travail se fait dans `oreille.py` (micro + Whisper, sur le PC, sans internet).
//! Deux usages : une demande (une phrase, puis il agit) et la dictée (le texte s'écrit dans le logiciel).
use crate::{fenetres, journal, panneau, ECOUTE};
use serde::{Deserialize, Serialize};
use std::{io::{BufRead, BufReader, Write}, os::windows::process::CommandExt, path::PathBuf, process::{ChildStdin, Command, Stdio}, sync::{atomic::Ordering::SeqCst, Mutex}};
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
struct Parole { etat: &'static str, texte: String, dictee: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Usage { Demande, Dictee }
#[derive(Deserialize, Default)]
#[serde(default)]
struct Reponse { etat: String, texte: String, code: String, detail: String, pret: bool }

static OREILLE: Mutex<Option<ChildStdin>> = Mutex::new(None);
/// L'écoute en cours et ce qui a déjà été entendu.
static EN_COURS: Mutex<Option<(Usage, String)>> = Mutex::new(None);

/// Le Python de l'utilisateur, s'il a Whisper.
fn python() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join("Programs").join("Python");
    let mut v: Vec<_> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.join("Lib/site-packages/faster_whisper").is_dir() && p.join("python.exe").is_file()).collect();
    v.sort();
    v.pop().map(|p| p.join("python.exe"))
}
/// Démarre l'oreille si elle ne tourne pas. Elle s'arrête d'elle-même avec Brise.
pub fn lancer(a: &AppHandle) -> bool {
    let mut o = OREILLE.lock().unwrap();
    if o.is_some() { return true; }
    let Some(p) = python() else { journal::noter("voix : Python avec faster-whisper introuvable"); return false };
    // -I : seuls les modules installés comptent, jamais ceux du dossier courant.
    let e = Command::new(p).args(["-I", "-c", include_str!("oreille.py")]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn();
    let mut e = match e { Ok(e) => e, Err(e) => { journal::noter(&format!("voix : oreille refusée, {e}")); return false } };
    *o = e.stdin.take();
    let (a, sortie) = (a.clone(), e.stdout.take());
    std::thread::spawn(move || {
        if let Some(s) = sortie { for l in BufReader::new(s).lines().map_while(std::result::Result::ok) { if let Ok(r) = serde_json::from_str(&l) { recevoir(&a, r); } } }
        let _ = e.wait();
        *OREILLE.lock().unwrap() = None;
        journal::noter("voix : oreille arrêtée");
        finir(&a, "erreur", "moteur");
    });
    true
}
fn envoyer(m: &str) -> bool { OREILLE.lock().unwrap().as_mut().is_some_and(|s| writeln!(s, "{m}").and_then(|_| s.flush()).is_ok()) }
fn dire(a: &AppHandle, usage: Usage, etat: &'static str, texte: impl Into<String>) { let _ = a.emit_to("ilot", "voix", Parole { etat, texte: texte.into(), dictee: usage == Usage::Dictee }); }
fn finir(a: &AppHandle, etat: &'static str, texte: &str) {
    let e = EN_COURS.lock().unwrap().take();
    if let Some((u, _)) = e { dire(a, u, etat, texte); }
}
fn recevoir(a: &AppHandle, r: Reponse) {
    let en_cours = EN_COURS.lock().unwrap().clone();
    match (r.etat.as_str(), en_cours) {
        ("pret", _) => journal::noter(&format!("voix : Whisper prêt, {}", r.detail)),
        ("erreur", _) => { journal::noter(&format!("voix : erreur {}, {}", r.code, r.detail)); finir(a, "erreur", &r.code); }
        ("ecoute", Some((u, _))) => { journal::noter("voix : micro ouvert"); dire(a, u, "ecoute", ""); }
        ("reflechit", Some((u, _))) => dire(a, u, "reflechit", if r.pret { "Une seconde…" } else { "Je me réveille, encore quelques secondes…" }),
        ("texte", Some((u, tout))) if !r.texte.trim().is_empty() => {
            // « Zéphyr, ouvre Claude » pendant une dictée : c'est un ordre, il ne s'écrit pas.
            if u == Usage::Dictee && tout.is_empty() {
                if let Some(ordre) = appel(&r.texte, &crate::config::lire().nom) {
                    journal::noter("voix : appelé par son nom, c'est un ordre");
                    if let Some(e) = EN_COURS.lock().unwrap().as_mut() { *e = (Usage::Demande, ordre.clone()); }
                    // Le nom seul : l'ordre arrive dans la phrase suivante.
                    if !ordre.is_empty() { envoyer("stop"); }
                    return;
                }
            }
            let m = if u == Usage::Dictee { ponctuer(&r.texte, &tout) } else { format!(" {}", r.texte) };
            if u == Usage::Dictee { fenetres::ecrire(&m); } else { envoyer("stop"); } // l'ordre est complet : inutile d'attendre la fin de la dictée
            if let Some(e) = EN_COURS.lock().unwrap().as_mut() { e.1.push_str(&m); }
        }
        ("fin", Some((_, tout))) => {
            let vide = tout.trim().is_empty();
            journal::noter(if vide { "voix : fin, rien entendu" } else { "voix : fin, phrase reçue" });
            if vide { finir(a, "erreur", "silence") } else { finir(a, "fin", tout.trim()) }
        }
        _ => {}
    }
}
/// Ouvre le micro un peu avant l'écoute, ou le referme si le geste est abandonné. Une écoute en cours n'est pas touchée.
pub fn ouvrir_micro(oui: bool) { if EN_COURS.lock().unwrap().is_none() { envoyer(if oui { "ouvre" } else { "ferme" }); } }
pub fn par_windows() -> bool { crate::config::lire().voix != "locale" }
/// Ce que la dictée de Windows demande avant de marcher.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)] // version et langue : pour le journal
struct Terrain { version: u32, accord: bool, micro_refuse: bool, micro_coupe: bool, micros: Option<usize>, internet: Option<bool>, langue: u16 }
fn terrain() -> Terrain {
    use windows::{core::*, Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation}, Win32::{System::Registry::*, UI::{Input::KeyboardAndMouse::GetKeyboardLayout, WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId}}}};
    let texte = |r: HKEY, c: PCWSTR, v: PCWSTR| { let mut b = [0u16; 64]; let mut n = size_of_val(&b) as u32; unsafe { RegGetValueW(r, c, v, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() }.then(|| String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default())) };
    let (mut oui, mut n) = (0u32, 4u32);
    let lu = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy"), w!("HasAccepted"), RRF_RT_REG_DWORD, None, Some(&mut oui as *mut _ as _), Some(&mut n)).is_ok() };
    let micro = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
    let internet = NetworkInformation::GetInternetConnectionProfile().ok().and_then(|p| p.GetNetworkConnectivityLevel().ok()).map(|l| l != NetworkConnectivityLevel::None);
    Terrain {
        version: texte(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), w!("CurrentBuild")).and_then(|t| t.parse().ok()).unwrap_or(0),
        accord: lu && oui == 1 && !(cfg!(debug_assertions) && std::env::var_os("BRISE_SANS_ACCORD").is_some()),
        micro_refuse: [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().any(|r| texte(r, micro, w!("Value")).as_deref() == Some("Deny")),
        micro_coupe: crate::systeme::micro_coupe(), micros: panneau::nombre_de_micros(), internet: Some(internet.unwrap_or(false)),
        langue: unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)).0 as usize as u16 },
    }
}
impl Terrain {
    /// Ce qui empêche sûrement la dictée, et que l'utilisateur peut régler.
    fn obstacle(&self) -> Option<&'static str> {
        if self.micros == Some(0) { Some("sans-micro") } else if self.micro_refuse { Some("micro") } else if self.micro_coupe { Some("micro-coupe") } else if self.internet == Some(false) { Some("internet") } else if !self.accord { Some("accord") } else { None }
    }
}
/// L'accord a déjà été réclamé : au geste suivant, on laisse Windows essayer et poser sa question lui-même.
static RECLAME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// L'heure de la dernière dictée lancée dans la barre.
static LANCEE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// La dictée vient de démarrer dans la barre et rien n'est encore arrivé.
pub fn demande_recente() -> bool { !panneau::TEXTE.load(SeqCst) && LANCEE.lock().unwrap().is_some_and(|t| t.elapsed().as_millis() < 2500) }
/// Vrai si la dictée de Windows écrit dans un logiciel, faux si elle écrit dans la barre.
static ECRIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// La dictée de Windows écrit elle-même : dans le logiciel, ou dans la barre, qui transmet la phrase au compagnon.
fn dicter_par_windows(a: &AppHandle, usage: Usage) {
    // Un second geste, ou un clic sur l'îlot, termine l'écoute en cours.
    if panneau::ECOUTE.load(SeqCst) {
        journal::noter("voix : arrêt demandé");
        if ECRIT.load(SeqCst) { if fenetres::attendre_relachement() { fenetres::dictee_windows(); } } else { let _ = a.emit_to("barre", "vocal", ()); }
        return;
    }
    journal::noter(&format!("voix : dictée de Windows ({usage:?})"));
    let cacher = crate::config::lire().dictee_vue;
    let t = terrain();
    if !cacher { journal::noter(&format!("voix : {t:?}")); }
    if let Some(o) = t.obstacle() {
        if o != "accord" || !cacher && !RECLAME.swap(true, SeqCst) {
            journal::noter(&format!("voix : obstacle, {o}"));
            ECOUTE.store(true, SeqCst);
            return dire(a, usage, "erreur", o);
        }
    }
    if !fenetres::attendre_relachement() { return; }
    ECRIT.store(usage == Usage::Dictee, SeqCst);
    if usage == Usage::Demande {
        ECOUTE.store(false, SeqCst);
        crate::ouvrir_barre(a);
        let _ = a.emit_to("barre", "vocal", ());
        // Le champ doit avoir le curseur avant que la dictée ne démarre, sinon elle n'écrit nulle part.
        if !crate::curseur_dans_barre(a) { let _ = a.emit_to("barre", "absente", ()); return; }
        *LANCEE.lock().unwrap() = Some(std::time::Instant::now());
        if !cacher { let _ = a.emit_to("barre", "patience", ()); }
    } else { ECOUTE.store(true, SeqCst); dire(a, usage, if cacher { "debut" } else { "windows-debut" }, ""); }
    RELANCEE.store(false, SeqCst);
    lancer_windows(a, cacher);
}
static RELANCEE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Le curseur a été volé puis repris : Windows a coupé la dictée, on la relance, une seule fois.
pub fn relancer(a: &AppHandle) {
    std::thread::sleep(std::time::Duration::from_millis(700));
    if panneau::ECOUTE.load(SeqCst) || panneau::TEXTE.load(SeqCst) || RELANCEE.swap(true, SeqCst) { return; }
    journal::noter("voix : dictée relancée");
    lancer_windows(a, crate::config::lire().dictee_vue);
}
fn lancer_windows(a: &AppHandle, cacher: bool) {
    let a = a.clone();
    panneau::dicter(cacher, move |m| {
        journal::noter(&format!("voix : Windows, {m:?}"));
        let u = if ECRIT.load(SeqCst) { Usage::Dictee } else { Usage::Demande };
        // Une dictée qui a marché peut se passer du panneau ; après un échec, il redevient visible pour s'expliquer.
        let vue = m != panneau::Moment::Absente;
        if crate::config::lire().dictee_vue != vue { crate::config::modifier(|c| c.dictee_vue = vue); }
        match (m, u) {
            (panneau::Moment::Ecoute, Usage::Dictee) => dire(&a, u, "windows", ""),
            (panneau::Moment::Ecoute, _) => { let _ = a.emit_to("barre", "micro-pret", ()); }
            (panneau::Moment::Fin, Usage::Dictee) => dire(&a, u, "windows-fin", ""),
            (panneau::Moment::Fin, _) => {}
            (panneau::Moment::Absente, Usage::Dictee) => { ECOUTE.store(true, SeqCst); dire(&a, u, "erreur", "dictee"); }
            // La barre sait si du texte est arrivé malgré tout.
            (panneau::Moment::Absente, _) => { let _ = a.emit_to("barre", "absente", ()); }
        }
    });
}
/// La barre a reçu du texte pendant une dictée : c'est la meilleure preuve qu'elle marche.
pub fn texte_recu() {
    if panneau::TEXTE.swap(true, SeqCst) { return; }
    if !panneau::ECOUTE.load(SeqCst) { journal::noter("voix : texte reçu, micro non repéré"); }
    if !crate::config::lire().dictee_vue { crate::config::modifier(|c| c.dictee_vue = true); }
}
pub fn absente(a: &AppHandle) { ECOUTE.store(true, SeqCst); dire(a, Usage::Demande, "erreur", "dictee"); }
/// Commence à écouter. Appelée pendant une écoute, elle la termine avec ce qui a été dit.
pub fn ecouter(a: AppHandle, usage: Usage) {
    if EN_COURS.lock().unwrap().is_some() { journal::noter("voix : arrêt demandé"); if envoyer("stop") { return; } }
    if par_windows() { return dicter_par_windows(&a, usage); }
    if usage == Usage::Demande { let _ = a.emit_to("barre", "fermer", ()); }
    ECOUTE.store(true, SeqCst);
    journal::noter(&format!("voix : début ({usage:?})"));
    dire(&a, usage, "debut", "");
    // Les essais automatiques n'ouvrent pas le micro : la page reçoit des phrases écrites.
    if cfg!(debug_assertions) {
        if usage == Usage::Dictee { fenetres::ecrire(&ponctuer("essai réussi virgule ça marche déjà", "")); dire(&a, usage, "fin", "ok"); }
        return;
    }
    *EN_COURS.lock().unwrap() = Some((usage, String::new()));
    let pret = lancer(&a);
    if usage == Usage::Demande { envoyer(&format!("noms {}", crate::noms_favoris().join(", "))); }
    if !pret || !envoyer(if usage == Usage::Demande { "demande" } else { "dictee" }) { finir(&a, "erreur", "moteur"); }
}
/// Si la phrase commence par le nom du compagnon, même un peu déformé (« Éphyr », « Défir »), rend la suite.
fn appel(t: &str, nom: &str) -> Option<String> {
    let sons = |s: &str| s.to_lowercase().replace(['é', 'è', 'ê', 'ë'], "e").replace("ph", "f").replace('y', "i").chars().filter(|c| c.is_alphanumeric()).collect::<Vec<_>>();
    let (mot, suite) = t.trim().split_once([' ', ',', '.']).unwrap_or((t.trim(), ""));
    let (a, b) = (sons(mot), sons(nom));
    let mut l: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut n = vec![i + 1];
        for (j, y) in b.iter().enumerate() { n.push((l[j + 1] + 1).min(n[j] + 1).min(l[j] + (x != y) as usize)); }
        l = n;
    }
    (l[b.len()] <= (b.len() >= 5) as usize && !b.is_empty()).then(|| suite.trim_start_matches([' ', ',', '.', '!', '?']).to_string())
}
/// « virgule », « à la ligne »… deviennent des signes, et les morceaux se raccordent proprement.
pub fn ponctuer(t: &str, avant: &str) -> String {
    let mut s = format!(" {} ", t.trim().replace('’', "'"));
    for (mot, signe) in [("point d'interrogation", "?"), ("point d'exclamation", "!"), ("points de suspension", "…"), ("point virgule", ";"), ("point-virgule", ";"), ("deux points", ":"), ("deux-points", ":"), ("point final", "."), ("virgule", ","), ("nouvelle ligne", "\n"), ("à la ligne", "\n"), ("ouvrir les guillemets", "«"), ("fermer les guillemets", "»")] {
        for m in [mot.to_string(), { let mut c = mot.chars(); c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }] {
            // Whisper met souvent sa propre ponctuation autour du mot dicté : la tienne la remplace.
            for fin in [",", ".", ""] { s = s.replace(&format!(", {m}{fin} "), &format!(" {signe} ")); if signe != "\n" { s = s.replace(&format!(". {m}{fin} "), &format!(" {signe} ")); } s = s.replace(&format!(" {m}{fin} "), &format!(" {signe} ")); }
        }
    }
    s = s.replace(" ,", ",").replace(" .", ".").replace(" …", "…").replace(" \n ", "\n").replace("..", ".");
    let s = s.trim_matches(' ');
    let debut = avant.is_empty() || avant.trim_end_matches(' ').ends_with(['.', '?', '!', '\n', '…']);
    let mut c = s.chars();
    let s = if debut { c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } else { s.to_string() };
    if avant.is_empty() || avant.ends_with('\n') || s.starts_with([',', '.', '\n', '…']) { s } else { format!(" {s}") }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ponctuation() {
        assert_eq!(ponctuer("bonjour virgule je viens demain", ""), "Bonjour, je viens demain");
        assert_eq!(ponctuer("tu viens point d'interrogation", "Bonjour."), " Tu viens ?");
        assert_eq!(ponctuer("virgule avec Paul", "Je viens"), ", avec Paul");
        assert_eq!(ponctuer("cordialement à la ligne Awa", "Merci."), " Cordialement\nAwa");
        assert_eq!(ponctuer("et après", "Je viens"), " et après");
    }
    #[test]
    fn appele_par_son_nom() {
        for t in ["Zéphyr, ouvre Claude.", "Éphyr, ouvre Claude.", "Défir ouvre Claude.", "Zephyr. Ouvre Claude."] { assert_eq!(appel(t, "Zéphyr").map(|s| s.to_lowercase()).as_deref(), Some("ouvre claude."), "{t}"); }
        assert_eq!(appel("Zéphyr.", "Zéphyr").as_deref(), Some(""));
        for t in ["Désir de vacances.", "Ouvre Claude.", "Le Zéphyr souffle.", "Bonjour, je viens."] { assert_eq!(appel(t, "Zéphyr"), None, "{t}"); }
        assert_eq!(appel("Lia est là.", "Léa"), None);
    }
    #[test]
    fn obstacles() {
        let bon = Terrain { version: 26100, accord: true, micro_refuse: false, micro_coupe: false, micros: Some(1), internet: Some(true), langue: 0x040c };
        assert_eq!(bon.obstacle(), None);
        assert_eq!(Terrain { micros: None, ..bon.clone() }.obstacle(), None);
        assert_eq!(Terrain { accord: false, ..bon.clone() }.obstacle(), Some("accord"));
        assert_eq!(Terrain { internet: Some(false), ..bon.clone() }.obstacle(), Some("internet"));
        assert_eq!(Terrain { micro_refuse: true, accord: false, ..bon.clone() }.obstacle(), Some("micro"));
        assert_eq!(Terrain { micro_coupe: true, internet: Some(false), ..bon.clone() }.obstacle(), Some("micro-coupe"));
        assert_eq!(Terrain { micros: Some(0), ..bon }.obstacle(), Some("sans-micro"));
    }
    /// Sur un PC où la dictée marche, rien ne doit la bloquer.
    #[test]
    #[ignore = "dépend du PC"]
    fn ce_pc() { let t = terrain(); println!("{t:?}"); assert_eq!(t.obstacle(), None); }
    #[test]
    #[ignore = "demande Python avec faster-whisper"] fn python_trouve() { assert!(python().is_some()); }
}
