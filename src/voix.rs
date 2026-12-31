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
    if !fenetres::attendre_relachement() { return; }
    ECRIT.store(usage == Usage::Dictee, SeqCst);
    if usage == Usage::Demande {
        ECOUTE.store(false, SeqCst);
        crate::ouvrir_barre(a);
        let _ = a.emit_to("barre", "vocal", ());
        // Le champ doit avoir le curseur avant que la dictée ne démarre.
        std::thread::sleep(std::time::Duration::from_millis(350));
    } else { ECOUTE.store(true, SeqCst); dire(a, usage, "debut", ""); }
    let a = a.clone();
    panneau::dicter(move |m| {
        journal::noter(&format!("voix : Windows, {m:?}"));
        let u = if ECRIT.load(SeqCst) { Usage::Dictee } else { Usage::Demande };
        match (m, u) {
            (panneau::Moment::Ecoute, Usage::Dictee) => dire(&a, u, "windows", ""),
            (panneau::Moment::Ecoute, _) => { let _ = a.emit_to("barre", "micro-pret", ()); }
            (panneau::Moment::Fin, Usage::Dictee) => dire(&a, u, "windows-fin", ""),
            (panneau::Moment::Fin, _) => {}
            (panneau::Moment::Absente, _) => { let _ = a.emit_to("barre", "fermer", ()); ECOUTE.store(true, SeqCst); dire(&a, u, "erreur", "dictee"); }
        }
    });
}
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
    #[ignore = "demande Python avec faster-whisper"] fn python_trouve() { assert!(python().is_some()); }
}
