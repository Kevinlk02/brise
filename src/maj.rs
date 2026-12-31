//! Les nouvelles versions : Brise regarde sur GitHub, prévient, et n'installe qu'après un clic.
//! Chaque version est signée. La clé privée n'est pas sur GitHub : même avec la page des versions en main,
//! personne d'autre ne peut faire accepter un fichier à Brise.
use crate::{config, installation, journal};
use aws_lc_rs::{digest, signature::{UnparsedPublicKey, ED25519}};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use std::{fs, path::PathBuf, process::Command, sync::Mutex, thread, time::{Duration, SystemTime}};

const PAGE: &str = "https://github.com/Kevinlk02/brise/releases";
const CLE: &str = include_str!("../outils/cle-publique.txt");
const MAX: u64 = 150_000_000;

#[derive(Deserialize, Clone, Debug)]
pub struct Annonce { pub version: String, sha256: String, taille: u64, signature: String }
static NOUVELLE: Mutex<Option<Annonce>> = Mutex::new(None);

/// En développement seulement : une autre adresse et une autre clé, pour essayer sans rien publier.
fn essai(var: &str) -> Option<String> { if cfg!(debug_assertions) { std::env::var(var).ok() } else { None } }
fn page() -> String { essai("BRISE_MAJ").unwrap_or_else(|| PAGE.into()) }

/// Trois nombres, rien d'autre : la version sert à construire l'adresse du fichier.
fn numeros(v: &str) -> Option<[u32; 3]> {
    if v.len() > 20 || !v.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return None; }
    v.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>()?.try_into().ok()
}
/// Le texte exact qui est signé. `outils/signer.rs` écrit le même.
fn message(a: &Annonce) -> String { format!("brise-maj\n{}\n{}\n{}", a.version, a.sha256, a.taille) }
/// Rend l'annonce si elle est bien signée et plus récente. Une vieille version, même signée, est refusée.
fn lire(json: &[u8], cle: &str, actuelle: &str) -> Result<Option<Annonce>, &'static str> {
    let a: Annonce = serde_json::from_slice(json).map_err(|_| "verification")?;
    let cle = STANDARD.decode(cle.trim()).map_err(|_| "verification")?;
    let s = STANDARD.decode(&a.signature).map_err(|_| "verification")?;
    UnparsedPublicKey::new(&ED25519, cle).verify(message(&a).as_bytes(), &s).map_err(|_| "verification")?;
    let (n, v) = (numeros(&a.version).ok_or("verification")?, numeros(actuelle).ok_or("verification")?);
    if a.taille == 0 || a.taille > MAX { return Err("verification"); }
    Ok((n > v).then_some(a))
}
fn conforme(o: &[u8], a: &Annonce) -> bool {
    let h: String = digest::digest(&digest::SHA256, o).as_ref().iter().map(|b| format!("{b:02x}")).collect();
    o.len() as u64 == a.taille && h == a.sha256
}
/// Télécharge en mémoire, sans jamais dépasser la taille prévue.
async fn prendre(url: &str, max: u64) -> Result<Vec<u8>, &'static str> {
    let c = reqwest::Client::builder().https_only(essai("BRISE_MAJ").is_none()).user_agent("Brise").connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30)).build().map_err(|_| "reseau")?;
    let mut r = c.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|_| "reseau")?;
    let mut v = vec![];
    while let Some(m) = r.chunk().await.map_err(|_| "reseau")? { if (v.len() + m.len()) as u64 > max { return Err("verification"); } v.extend_from_slice(&m); }
    Ok(v)
}
/// Regarde s'il y a plus récent. Rend le numéro de la nouvelle version.
pub async fn chercher() -> Result<Option<String>, &'static str> {
    let o = prendre(&format!("{}/latest/download/version.json", page()), 10_000).await?;
    let a = lire(&o, &essai("BRISE_MAJ_CLE").unwrap_or_else(|| CLE.into()), env!("CARGO_PKG_VERSION"));
    if a.is_err() { journal::noter("version : annonce refusée, signature incorrecte"); }
    let a = a?;
    let v = a.as_ref().map(|a| a.version.clone());
    *NOUVELLE.lock().unwrap() = a;
    Ok(v)
}
pub fn nouvelle() -> Option<String> { NOUVELLE.lock().unwrap().as_ref().map(|a| a.version.clone()) }

/// Une minute après le lancement, puis une fois par jour ; une heure plus tard s'il n'y avait pas internet.
pub fn guetter(prevenir: impl Fn(String) + Send + 'static) {
    thread::spawn(move || {
        let _ = fs::remove_dir_all(dossier());
        thread::sleep(Duration::from_secs(if essai("BRISE_MAJ").is_some() { 5 } else { 60 }));
        let mut dernier: Option<SystemTime> = None;
        loop {
            let attendu = dernier.is_none_or(|d| d.elapsed().map_or(true, |e| e > Duration::from_secs(86_400)));
            if attendu && config::lire().annonces {
                if let Ok(v) = tauri::async_runtime::block_on(chercher()) { dernier = Some(SystemTime::now()); if let Some(v) = v { journal::noter(&format!("version : {v} disponible")); prevenir(v); } }
            }
            thread::sleep(Duration::from_secs(3600));
        }
    });
}

fn dossier() -> PathBuf { installation::dossier().join("maj") }
/// Après le clic : télécharge, vérifie, puis laisse l'installateur remplacer Brise et la relancer.
pub async fn installer() -> Result<(), &'static str> {
    let a = NOUVELLE.lock().unwrap().clone().ok_or("reseau")?;
    // Une Brise rangée ailleurs que là où l'installateur la pose : à son propriétaire de choisir.
    if !std::env::current_exe().is_ok_and(|e| installation::est_installee(&e)) { return if crate::apps::ouvrir_web(&format!("{PAGE}/latest")) { Ok(()) } else { Err("copie") }; }
    let o = prendre(&format!("{}/download/v{}/Brise-Installation.exe", page(), a.version), a.taille).await?;
    if !conforme(&o, &a) { journal::noter("version : fichier refusé, empreinte différente"); return Err("verification"); }
    let f = dossier().join("Brise-Installation.exe");
    fs::create_dir_all(dossier()).and_then(|_| fs::write(&f, &o)).map_err(|_| "copie")?;
    journal::noter(&format!("version : {} vérifiée, installation", a.version));
    Command::new(f).arg("--maj").current_dir(installation::dossier()).spawn().map(|_| ()).map_err(|_| "copie")
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::{rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};
    fn cles() -> (Ed25519KeyPair, String) { let k = Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap(); let p = STANDARD.encode(k.public_key().as_ref()); (k, p) }
    fn annonce(k: &Ed25519KeyPair, v: &str, taille: u64) -> serde_json::Value {
        let mut a = Annonce { version: v.into(), sha256: "ab".repeat(32), taille, signature: String::new() };
        a.signature = STANDARD.encode(k.sign(message(&a).as_bytes()));
        serde_json::json!({ "version": a.version, "sha256": a.sha256, "taille": a.taille, "signature": a.signature })
    }
    fn dire(j: &serde_json::Value, p: &str) -> Result<Option<String>, &'static str> { lire(j.to_string().as_bytes(), p, "1.2.0").map(|a| a.map(|a| a.version)) }
    #[test]
    fn bien_signee() {
        let (k, p) = cles();
        assert_eq!(dire(&annonce(&k, "1.10.0", 5), &p), Ok(Some("1.10.0".into())));
        for v in ["1.2.0", "1.1.9", "0.9.9"] { assert_eq!(dire(&annonce(&k, v, 5), &p), Ok(None), "{v}"); }
    }
    #[test]
    fn falsifiee() {
        let ((k, p), (autre, _)) = (cles(), cles());
        assert!(dire(&annonce(&autre, "9.0.0", 5), &p).is_err());
        for (c, v) in [("version", serde_json::json!("9.0.1")), ("sha256", serde_json::json!("cd".repeat(32))), ("taille", serde_json::json!(6)), ("signature", serde_json::json!(""))] { let mut j = annonce(&k, "9.0.0", 5); j[c] = v; assert!(dire(&j, &p).is_err(), "{c}"); }
        for v in ["9.0", "9.0.0/../x", "9.0.0-a", ""] { assert!(dire(&annonce(&k, v, 5), &p).is_err(), "{v}"); }
        assert!(dire(&annonce(&k, "9.0.0", MAX + 1), &p).is_err());
        assert!(lire(b"<html>", &p, "1.2.0").is_err());
    }
    #[test]
    fn empreinte() {
        let mut a = Annonce { version: "9.0.0".into(), sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(), taille: 3, signature: String::new() };
        assert!(conforme(b"abc", &a)); assert!(!conforme(b"abd", &a)); a.taille = 4; assert!(!conforme(b"abc", &a));
    }
    #[test]
    fn cle_du_programme() { assert_eq!(STANDARD.decode(CLE.trim()).unwrap().len(), 32); }
}
