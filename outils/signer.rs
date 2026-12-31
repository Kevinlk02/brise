//! Signe une version de Brise. La clé privée reste dans le Gestionnaire d'identification de Windows du PC qui publie.
//!   creer                        une seule fois ; écrit la clé publique dans outils/cle-publique.txt
//!   signer <exe> <version>       écrit version.json à côté du fichier
//!   sauvegarder <fichier>        copie la clé privée, à ranger hors du PC
//!   essai <exe> <version>        signe avec une clé jetable, affichée, pour les tests
use aws_lc_rs::{digest, rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, path::Path};
use windows::{core::*, Win32::Security::Credentials::*};

const COFFRE: PCWSTR = w!("Brise/Signature");
fn lire() -> Option<Vec<u8>> {
    unsafe { let mut p = std::ptr::null_mut(); CredReadW(COFFRE, CRED_TYPE_GENERIC, None, &mut p).ok()?; let c = &*p; let v = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec(); CredFree(p as _); Some(v) }
}
fn ranger(mut b: Vec<u8>) {
    let mut u: Vec<u16> = "Brise\0".encode_utf16().collect();
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(COFFRE.0 as _), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, UserName: PWSTR(u.as_mut_ptr()), ..Default::default() };
    unsafe { CredWriteW(&c, 0) }.expect("coffre de Windows");
}
fn neuve() -> Vec<u8> { Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref().to_vec() }
fn paire(b: &[u8]) -> Ed25519KeyPair { Ed25519KeyPair::from_pkcs8(b).expect("clé illisible") }
fn publique(k: &Ed25519KeyPair) -> String { STANDARD.encode(k.public_key().as_ref()) }
fn signer(k: &Ed25519KeyPair, exe: &str, version: &str) {
    let o = fs::read(exe).expect("fichier");
    let h: String = digest::digest(&digest::SHA256, &o).as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let s = STANDARD.encode(k.sign(format!("brise-maj\n{version}\n{h}\n{}", o.len()).as_bytes()));
    let j = serde_json::json!({ "version": version, "sha256": h, "taille": o.len(), "signature": s });
    fs::write(Path::new(exe).with_file_name("version.json"), serde_json::to_vec_pretty(&j).unwrap()).unwrap();
    println!("SHA-256 {h}");
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["creer"] => { assert!(lire().is_none(), "une clé existe déjà : la remplacer couperait les mises à jour"); let b = neuve(); fs::write("outils/cle-publique.txt", publique(&paire(&b))).unwrap(); ranger(b); println!("clé créée"); }
        ["signer", exe, v] => {
            let k = paire(&lire().expect("aucune clé sur ce PC"));
            assert_eq!(publique(&k), fs::read_to_string("outils/cle-publique.txt").unwrap().trim(), "la clé du PC n'est pas celle de Brise");
            signer(&k, exe, v);
        }
        ["sauvegarder", f] => { assert!(!Path::new(f).exists(), "ce fichier existe déjà"); fs::write(f, STANDARD.encode(lire().expect("aucune clé sur ce PC"))).unwrap(); println!("copie faite"); }
        ["essai", exe, v] => { let k = paire(&neuve()); signer(&k, exe, v); println!("{}", publique(&k)); }
        _ => println!("creer | signer <exe> <version> | sauvegarder <fichier> | essai <exe> <version>"),
    }
}
