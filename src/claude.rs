//! Claude, en option : chacun met sa propre clé, gardée dans le coffre de Windows.
use crate::{apps, config};
use anthropic::{types::beta::messages::{BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig, BetaStopReason, MessageCreateParams}, ApiErrorKind, CallError, Client};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use windows::{core::*, Win32::{Foundation::FILETIME, Security::Credentials::*}};

fn coffre() -> HSTRING { config::nom("Brise/Claude") }
pub const MODELE: &str = "claude-opus-5-6";

pub fn ranger_cle(cle: &str) -> bool {
    let mut u: Vec<u16> = "Brise\0".encode_utf16().collect();
    let mut b = cle.trim().as_bytes().to_vec();
    let coffre = coffre();
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(coffre.as_ptr() as _), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, UserName: PWSTR(u.as_mut_ptr()), LastWritten: FILETIME::default(), ..Default::default() };
    unsafe { CredWriteW(&c, 0).is_ok() }
}
pub fn oublier_cle() { unsafe { let _ = CredDeleteW(&coffre(), CRED_TYPE_GENERIC, None); } }
fn cle() -> Option<String> {
    unsafe {
        let mut p = std::ptr::null_mut();
        if CredReadW(&coffre(), CRED_TYPE_GENERIC, None, &mut p).is_ok() {
            let c = &*p;
            let s = String::from_utf8(std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()).ok();
            CredFree(p as _);
            return s;
        }
    }
    None
}
pub fn connecte() -> bool { cle().is_some() || std::env::var("ANTHROPIC_API_KEY").is_ok_and(|v| !v.is_empty()) }
fn client() -> Option<Client> { match cle() { Some(c) => Client::new(c).ok(), None if connecte() => Client::from_env().ok(), None => None } }

#[derive(Serialize, Deserialize, schemars::JsonSchema, Clone)]
pub struct Reponse {
    /// Ce que le compagnon dit : une à trois phrases courtes, sans mise en forme.
    pub reponse: String,
    /// Les commandes à exécuter, dans l'ordre. Vide s'il suffit de répondre.
    pub commandes: Vec<String>,
}
fn consigne() -> String {
    format!("Tu es {}, le petit compagnon vocal d'une interface Windows. La phrase vient d'une dictée : elle peut contenir des erreurs de reconnaissance, surtout sur les noms.\n\
Réponds en français, en tutoyant, avec une à trois phrases courtes : elles s'affichent dans une petite bulle.\n\
Pour agir, remplis `commandes` avec ces formes exactes, une action par commande :\n\
- ouvre <application de la liste, ou site comme youtube.com>\n- ferme <application>\n- cherche <texte> sur google | youtube | maps | images | wikipedia\n- cherche le fichier <nom>\n- ouvre le dossier <nom>\n\
- minuteur <durée, ex. 10 min>\n- rappelle-moi de <texte> dans <durée>\n- volume <0 à 100>\n- luminosité <0 à 100>\n- mets la musique en pause\n- chanson suivante\n- note <texte>\n- thème brise | clair | minuit | sahel | lagune\n\
N'invente pas d'autre commande. Si la demande dépasse ces actions, dis-le simplement. Si une information doit être à jour (météo, actualité, prix), propose une commande de recherche au lieu de deviner.", config::lire().nom)
}
static MEMOIRE: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

pub async fn demander(texte: String) -> std::result::Result<Reponse, &'static str> {
    let c = client().ok_or("cle")?;
    let noms: Vec<String> = apps::liste().into_iter().map(|a| a.nom).collect();
    let mut m: Vec<BetaMessageParam> = vec![];
    for (q, r) in MEMOIRE.lock().unwrap().iter() { m.push(BetaMessageParam::user(q.clone())); m.push(BetaMessageParam::assistant(r.clone())); }
    m.push(BetaMessageParam::user(texte.clone()));
    let p = MessageCreateParams::new(MODELE, m, 16000)
        .system(format!("{}\n\nApplications installées : {}.", consigne(), noms.join(", ")))
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low).format(BetaJsonOutputFormat::for_type::<Reponse>()))
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    let r = c.beta().messages().create(p).await.map_err(|e| match e {
        CallError::Api(e) => match e.kind() { ApiErrorKind::Authentication => "cle-refusee", ApiErrorKind::RateLimit => "limite", _ => "api" },
        _ => "reseau",
    })?;
    if matches!(r.stop_reason, Some(BetaStopReason::Refusal)) { return Err("refus"); }
    let o: Reponse = r.parse_output().map_err(|_| "api")?;
    let mut h = MEMOIRE.lock().unwrap();
    h.push((texte, o.reponse.clone()));
    if h.len() > 4 { h.remove(0); }
    Ok(o)
}
/// Vérifie une clé sans rien facturer : la liste des modèles est gratuite.
pub async fn verifier(cle: String) -> std::result::Result<(), &'static str> {
    Client::new(cle.trim().to_string()).map_err(|_| "cle-refusee")?.models().list(anthropic::types::models::ModelListParams::default()).await.map(|_| ()).map_err(|e| match e { CallError::Api(e) if e.kind() == ApiErrorKind::Authentication => "cle-refusee", _ => "reseau" })
}
