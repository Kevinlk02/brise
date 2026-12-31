//! Réglages, gardés dans %USERPROFILE%\.brise\config.json
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf, sync::{Mutex, OnceLock}};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Applications du dock, dans l'ordre (identifiants Windows).
    pub epingles: Option<Vec<String>>,
    /// Nombre d'ouvertures par élément : les plus utilisés remontent.
    pub usages: HashMap<String, u32>,
    /// Dossiers parcourus par la recherche, en plus des dossiers habituels.
    pub dossiers: Vec<String>,
    pub dock: bool,
    pub ilot: bool,
    pub theme: String,
    /// Le nom du compagnon.
    pub nom: String,
    /// Qui écrit ce qui est dit : « windows » (la dictée de Win+H) ou « locale » (Whisper, sans internet).
    pub voix: String,
    /// La dictée de Windows a déjà marché ici : son panneau peut être caché. Avant cela, il a peut-être une question à poser.
    pub dictee_vue: bool,
    /// « chrome », « msedge », « firefox »… ou vide pour le navigateur de Windows.
    pub navigateur: String,
    /// Icônes de la barre et de la recherche.
    pub icones: String,
    /// Bureau : « verre » (cadre), « tuiles », « windows » ou « masque ».
    pub bureau: String,
    /// Fond animé : un nom de paysage, ou vide pour garder l'image de Windows.
    pub fond: String,
    /// Celui de la nuit, de 19 h à 7 h ; vide : le même que le jour.
    pub fond_nuit: String,
    /// Zéphyr a déjà proposé les fonds animés.
    pub fonds_vus: bool,
    /// La barre Windows se masquait-elle déjà seule avant Brise ?
    pub barre_windows_auto: bool,
    /// Vrai si Brise a masqué la barre des tâches Windows.
    pub barre_windows_masquee: bool,
    /// Prévenir quand une nouvelle version est prête.
    pub annonces: bool,
    /// La touche Windows ouvre la barre de Brise au lieu du menu Démarrer.
    pub touche_windows: bool,
    /// Les copies ne sont plus retenues ; ce choix survit au redémarrage.
    pub copies_pause: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self { epingles: None, usages: HashMap::new(), dossiers: vec![], dock: true, ilot: true, theme: "brise".into(), nom: "Zéphyr".into(), voix: "windows".into(), dictee_vue: false, navigateur: String::new(), icones: "tuiles".into(), bureau: "verre".into(), fond: String::new(), fond_nuit: String::new(), fonds_vus: false, barre_windows_auto: false, barre_windows_masquee: false, annonces: true, touche_windows: true, copies_pause: false }
    }
}

/// Version de développement lancée avec BRISE_ESSAI : elle vit à côté de la vraie Brise sans jamais la toucher.
pub fn nom(vrai: &str) -> windows::core::HSTRING {
    if cfg!(debug_assertions) && std::env::var_os("BRISE_ESSAI").is_some() { return vrai.replace("Brise/Claude", "EssaiBrise/Claude").replace("Local\\Brise", "Local\\EssaiBrise").replace("Software\\Microsoft\\Windows", "Software\\EssaiBrise").into(); }
    vrai.into()
}
/// Réglages, notes et journal. Avec BRISE_ESSAI (développement seulement), dans le dossier qu'il désigne.
pub fn dossier() -> PathBuf {
    if cfg!(debug_assertions) { if let Some(d) = std::env::var_os("BRISE_ESSAI") { return d.into(); } }
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".brise")
}
fn chemin() -> PathBuf {
    dossier().join("config.json")
}
fn cellule() -> &'static Mutex<Config> {
    static C: OnceLock<Mutex<Config>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(match fs::read(chemin()) {
        Ok(o) => serde_json::from_slice(&o).unwrap_or_else(|_| {
            // Fichier illisible : on le met de côté au lieu de l'écraser.
            let _ = fs::copy(chemin(), chemin().with_extension("json.abime"));
            Config::default()
        }),
        Err(_) => Config::default(),
    }))
}
pub fn lire() -> Config { cellule().lock().unwrap().clone() }
pub fn modifier(f: impl FnOnce(&mut Config)) {
    let mut c = cellule().lock().unwrap();
    f(&mut c);
    let p = chemin();
    let _ = fs::create_dir_all(p.parent().unwrap());
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, serde_json::to_vec_pretty(&*c).unwrap()).is_ok() { let _ = fs::rename(&tmp, &p); }
}
