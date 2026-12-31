//! Installer et désinstaller Brise, sans droits d'administrateur.
//! Un seul fichier fait tout : s'il s'appelle « Brise-Installation.exe », il s'installe ; sinon il est Brise.
use crate::{bureau, claude, config, panneau, systeme};
use std::{fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, thread, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::*}, UI::{Controls::*, Shell::*, WindowsAndMessaging::LoadIconW}}};

fn cle() -> HSTRING { config::nom("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Brise") }
const OUI: i32 = 100;

fn dossier_de(var: &str) -> PathBuf { PathBuf::from(std::env::var(var).unwrap_or_default()) }
pub fn dossier() -> PathBuf { dossier_de("LOCALAPPDATA").join("Programs").join("Brise") }
fn programme() -> PathBuf { dossier().join("Brise.exe") }
/// Cette Brise est-elle bien celle que l'installateur a posée ?
pub fn est_installee(exe: &Path) -> bool { let c = |p: &Path| fs::canonicalize(p).ok(); c(exe).is_some() && c(exe) == c(&programme()) }
fn raccourci() -> PathBuf { dossier_de("APPDATA").join("Microsoft/Windows/Start Menu/Programs/Brise.lnk") }

/// Le navigateur renomme parfois le fichier (« Brise-Installation (1).exe ») : le début du nom suffit.
pub fn est_installateur(exe: &Path) -> bool { exe.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("brise-installation")) }

/// Une question avec un bouton d'action, un bouton pour sortir, et une case à cocher facultative.
fn demander(titre: &str, texte: &str, bouton: &str, case: Option<&str>, sortie: TASKDIALOG_COMMON_BUTTON_FLAGS) -> (bool, bool) {
    let (titre, texte, bouton, case) = (HSTRING::from(titre), HSTRING::from(texte), HSTRING::from(bouton), case.map(HSTRING::from));
    let boutons = [TASKDIALOG_BUTTON { nButtonID: OUI, pszButtonText: PCWSTR(bouton.as_ptr()) }];
    let (mut choix, mut coche) = (0, BOOL(0));
    unsafe {
        let moi: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let mut c = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32, hInstance: moi, dwFlags: TDF_ALLOW_DIALOG_CANCELLATION, dwCommonButtons: sortie,
            pszWindowTitle: w!("Brise"), pszMainInstruction: PCWSTR(titre.as_ptr()), pszContent: PCWSTR(texte.as_ptr()),
            cButtons: 1, pButtons: boutons.as_ptr(), nDefaultButton: OUI, ..Default::default()
        };
        if let Some(t) = &case { c.pszVerificationText = PCWSTR(t.as_ptr()); }
        // L'icône de Brise, rangée dans le programme par Tauri.
        if let Ok(i) = LoadIconW(Some(moi), PCWSTR(32512 as _)) { c.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_HICON_MAIN; c.Anonymous1.hMainIcon = i; }
        let _ = TaskDialogIndirect(&c, Some(&mut choix), None, Some(&mut coche));
    }
    (choix == OUI, coche.as_bool())
}
fn dire(titre: &str, texte: &str) {
    let (t, x) = (HSTRING::from(titre), HSTRING::from(texte));
    unsafe { let _ = TaskDialog(None, None, w!("Brise"), &t, &x, TDCBF_OK_BUTTON, TD_INFORMATION_ICON, None); }
}

fn tourne() -> bool { unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &config::nom("Local\\BriseInterface")).map(|h| { let _ = CloseHandle(h); }).is_ok() } }
/// Brise attend ce signal pour se fermer proprement (barre Windows remise).
pub fn attendre_fermeture(f: impl FnOnce() + Send + 'static) {
    thread::spawn(|| unsafe { if let Ok(e) = CreateEventW(None, false, false, &config::nom("Local\\BriseQuitter")) { if WaitForSingleObject(e, INFINITE) == WAIT_OBJECT_0 { f(); } } });
}
fn fermer_brise() -> bool {
    let t = Instant::now();
    while tourne() {
        unsafe { if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &config::nom("Local\\BriseQuitter")) { let _ = SetEvent(e); let _ = CloseHandle(e); } }
        if t.elapsed() > Duration::from_secs(6) { return false; }
        thread::sleep(Duration::from_millis(200));
    }
    true
}
/// La copie se fait à côté, puis prend la place d'un coup : une coupure ne laisse jamais un programme à moitié écrit.
/// Le gardien garde l'ancien fichier ouvert encore un instant après la fermeture.
fn copier(de: &Path, vers: &Path) -> std::io::Result<()> {
    let (t, neuf) = (Instant::now(), vers.with_extension("nouveau"));
    fs::copy(de, &neuf)?;
    // Le fichier copié ne doit plus porter la marque « téléchargé d'internet » : c'est l'utilisateur qui vient d'accepter.
    let _ = fs::remove_file(format!("{}:Zone.Identifier", neuf.display()));
    loop { match fs::rename(&neuf, vers) { Ok(_) => return Ok(()), Err(e) if t.elapsed() > Duration::from_secs(8) => { let _ = fs::remove_file(&neuf); return Err(e) }, Err(_) => thread::sleep(Duration::from_millis(300)) } }
}
fn poser_raccourci() -> Result<()> {
    crate::apps::com();
    let _ = raccourci().parent().map(fs::create_dir_all);
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(programme().as_path()))?;
        l.SetWorkingDirectory(&HSTRING::from(dossier().as_path()))?;
        l.SetDescription(w!("Recherche, dock, îlot et compagnon vocal"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(raccourci().as_path()), true)
    }
}
/// La ligne « Brise » dans Paramètres > Applications.
fn inscrire(taille: u64) {
    let p = programme();
    let texte = |n: PCWSTR, v: String| unsafe { let v: Vec<u16> = v.encode_utf16().chain([0]).collect(); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &cle(), n, REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32); };
    let nombre = |n: PCWSTR, v: u32| unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &cle(), n, REG_DWORD.0, Some(&v as *const _ as _), 4); };
    texte(w!("DisplayName"), "Brise".into());
    texte(w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into());
    texte(w!("Publisher"), "Kevinlk02".into());
    texte(w!("DisplayIcon"), p.display().to_string());
    texte(w!("InstallLocation"), dossier().display().to_string());
    texte(w!("UninstallString"), format!("\"{}\" --desinstaller", p.display()));
    nombre(w!("EstimatedSize"), (taille / 1024) as u32);
    nombre(w!("NoModify"), 1);
    nombre(w!("NoRepair"), 1);
}

fn poser(moi: &Path) -> bool {
    if let Err(e) = fs::create_dir_all(dossier()).and_then(|_| copier(moi, &programme())) { dire("L'installation n'a pas abouti", &format!("Windows a refusé la copie du programme :\n{e}\n\nUn antivirus peut en être la cause.")); return false; }
    let _ = poser_raccourci();
    inscrire(fs::metadata(programme()).map(|m| m.len()).unwrap_or(0));
    true
}
/// Lancé par Brise, après le clic sur l'annonce : pas de question, elle se ferme, change et revient.
pub fn mettre_a_jour(moi: &Path) {
    if !fermer_brise() { return dire("Brise est encore ouverte", "La mise à jour n'a pas été faite. Ferme Brise, relance-la, puis réessaie."); }
    let fait = poser(moi);
    // En cas d'échec, l'ancienne version est intacte : elle revient.
    let _ = Command::new(programme()).args(fait.then_some("--a-jour")).current_dir(dossier()).spawn();
}

pub fn installer(moi: &Path) {
    if tauri::webview_version().is_err() {
        return dire("Il manque un composant de Windows", "Brise a besoin de « Microsoft Edge WebView2 ». Il est déjà là sur Windows 11 et sur la plupart des Windows 10 à jour.\n\nInstalle-le depuis le site de Microsoft (cherche « WebView2 Runtime »), puis relance cette installation.");
    }
    let deja = programme().is_file();
    let (ok, demarrage) = demander(
        if deja { "Mettre Brise à jour ?" } else { "Installer Brise ?" },
        "Une barre de recherche, un dock, un îlot et Zéphyr, un compagnon à qui parler.\n\nBrise s'installe pour toi seulement, sans mot de passe administrateur, et se retire depuis les Paramètres de Windows.",
        if deja { "Mettre à jour" } else { "Installer" }, (!systeme::au_demarrage()).then_some("Lancer Brise au démarrage de Windows"), TDCBF_CANCEL_BUTTON);
    if !ok { return; }
    if !fermer_brise() { return dire("Brise est encore ouverte", "Appuie sur Ctrl + Maj, tape « quitter », puis Entrée. Relance ensuite l'installation."); }
    if !poser(moi) { return; }
    if demarrage { systeme::lancer_au_demarrage(&programme()); }
    let (lancer, _) = demander("Brise est installée",
        "Trois gestes à retenir :\n\n•  Touche Windows, ou Ctrl + Maj : rechercher ou lancer quelque chose\n•  Ctrl tenu 3 secondes : parler à Zéphyr\n•  « quitter » dans la barre de recherche : tout remettre comme avant\n\nTu retrouveras Brise dans le menu Démarrer.", "Lancer Brise", None, TDCBF_CLOSE_BUTTON);
    if lancer { let _ = Command::new(programme()).current_dir(dossier()).spawn(); }
}

pub fn desinstaller() {
    let (ok, tout) = demander("Désinstaller Brise ?", "La barre des tâches et les icônes du bureau de Windows reviennent comme avant.", "Désinstaller", Some("Effacer aussi mes réglages, mes notes et ma clé Claude"), TDCBF_CANCEL_BUTTON);
    if !ok { return; }
    if !fermer_brise() { return dire("Brise est encore ouverte", "Appuie sur Ctrl + Maj, tape « quitter », puis Entrée. Recommence ensuite."); }
    panneau::rendre();
    if config::lire().barre_windows_masquee { systeme::masquer_barre_windows(false); }
    bureau::montrer_windows(true);
    // Une autre Brise, rangée ailleurs, garde son propre lancement au démarrage.
    if systeme::demarrage_vise(&programme()) { systeme::oublier_demarrage(); }
    let _ = fs::remove_file(raccourci());
    let _ = fs::remove_dir_all(dossier().join("maj"));
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &cle()); }
    if tout { claude::oublier_cle(); let _ = fs::remove_dir_all(config::dossier()); let _ = fs::remove_dir_all(dossier_de("LOCALAPPDATA").join("io.github.kevinlk02.brise")); }
    dire("Brise est désinstallée", "Merci de l'avoir essayée.");
    // Un programme ne peut pas s'effacer lui-même : Windows s'en charge juste après sa fermeture.
    let _ = Command::new(dossier_de("SystemRoot").join("System32\\cmd.exe")).raw_arg(format!("/d /c \"%SystemRoot%\\System32\\ping.exe -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"\"", programme().display(), dossier().display())).creation_flags(0x0800_0000).spawn();
}

#[cfg(test)]
mod tests {
    use super::est_installateur;
    use std::path::Path;
    #[test]
    fn nom_du_fichier() {
        for n in ["Brise-Installation.exe", "brise-installation (1).exe", "C:\\Téléchargements\\Brise-Installation-1.0.0.exe"] { assert!(est_installateur(Path::new(n)), "{n}"); }
        for n in ["Brise.exe", "brise.exe", "C:\\Brise-Installation\\Brise.exe"] { assert!(!est_installateur(Path::new(n)), "{n}"); }
    }
}
