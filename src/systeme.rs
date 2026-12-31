//! Son, verrouillage, veille, barre des tâches, démarrage automatique.
use crate::{apps::com, config};
use windows::{core::*, Win32::{Foundation::*, Media::Audio::{Endpoints::IAudioEndpointVolume, *}, System::{Com::*, Diagnostics::Debug::MessageBeep, Power::SetSuspendState, Registry::*, Shutdown::LockWorkStation}, UI::{Shell::*, WindowsAndMessaging::*}}};

fn audio() -> Result<IAudioEndpointVolume> {
    com();
    unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}
pub fn regler_volume(v: f32) { unsafe { if let Ok(a) = audio() { let _ = a.SetMasterVolumeLevelScalar(v.clamp(0., 1.), std::ptr::null()); let _ = a.SetMute(false, std::ptr::null()); } } }
pub fn lire_volume() -> (u8, bool) { unsafe { audio().map(|a| ((a.GetMasterVolumeLevelScalar().unwrap_or(0.) * 100.).round() as u8, a.GetMute().unwrap_or_default().as_bool())).unwrap_or((0, true)) } }
/// Prévient quand le volume change, d'où que vienne le geste.
pub fn suivre_volume(f: impl Fn(u8, bool) + Send + 'static) {
    std::thread::spawn(move || {
        let (mut avant, mut a) = (None, audio());
        for t in 0u64.. {
            std::thread::sleep(std::time::Duration::from_millis(150));
            // La sortie audio peut changer (casque branché) : on la relit régulièrement.
            if t % 20 == 0 { a = audio(); }
            let Ok(x) = &a else { continue };
            let Some(v) = (unsafe { x.GetMasterVolumeLevelScalar().ok().map(|v| ((v * 100.).round() as u8, x.GetMute().unwrap_or_default().as_bool())) }) else { a = audio(); continue };
            if avant.is_some_and(|p| p != v) { f(v.0, v.1); }
            avant = Some(v);
        }
    });
}
pub fn muet() { unsafe { if let Ok(a) = audio() { let m = a.GetMute().unwrap_or_default().as_bool(); let _ = a.SetMute(!m, std::ptr::null()); } } }
pub fn silence(oui: bool) { unsafe { if let Ok(a) = audio() { let _ = a.SetMute(oui, std::ptr::null()); } } }
/// Les micros choisis dans Windows, pour l'usage courant et pour les appels.
fn micros() -> Vec<IAudioEndpointVolume> {
    com();
    unsafe {
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return vec![] };
        [eConsole, eCommunications].into_iter().filter_map(|r| e.GetDefaultAudioEndpoint(eCapture, r).ok()?.Activate(CLSCTX_ALL, None).ok()).collect()
    }
}
/// Le micro est branché et permis, mais coupé (touche du clavier, réglage du son) : la dictée écouterait dans le vide.
pub fn micro_coupe() -> bool { let m = micros(); !m.is_empty() && m.iter().all(|a| unsafe { a.GetMute() }.unwrap_or_default().as_bool()) }
/// Rallume le micro, à la demande de l'utilisateur seulement. Rend vrai s'il entend de nouveau.
pub fn rallumer_micro() -> bool { for a in micros() { unsafe { let _ = a.SetMute(false, std::ptr::null()); } } !micro_coupe() }
pub fn verrouiller() { unsafe { let _ = LockWorkStation(); } }
pub fn veille() { unsafe { let _ = SetSuspendState(false, false, false); } }
pub fn sonner() { unsafe { let _ = MessageBeep(MB_ICONASTERISK); } }

unsafe extern "system" fn secondaires(h: HWND, l: LPARAM) -> BOOL {
    let mut b = [0u16; 64];
    let n = GetClassNameW(h, &mut b) as usize;
    if String::from_utf16_lossy(&b[..n]) == "Shell_SecondaryTrayWnd" { (*(l.0 as *mut Vec<HWND>)).push(h); }
    TRUE
}
/// Masque ou remet la barre Windows. Elle passe aussi en masquage automatique
/// pour libérer sa place ; `barre_windows_auto` garde le réglage d'avant.
pub fn barre_windows(visible: bool) {
    unsafe {
        let mut v = vec![];
        if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None) { v.push(h); }
        let _ = EnumWindows(Some(secondaires), LPARAM(&mut v as *mut _ as isize));
        let Some(&h) = v.first() else { return };
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, lParam: LPARAM(if visible && !config::lire().barre_windows_auto { ABS_ALWAYSONTOP } else { ABS_AUTOHIDE } as isize), ..Default::default() };
        SHAppBarMessage(ABM_SETSTATE, &mut d);
        for h in v { let _ = ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE }); }
    }
}
pub fn masquer_barre_windows(oui: bool) {
    if oui && !config::lire().barre_windows_masquee {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        let auto = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32 & ABS_AUTOHIDE != 0;
        config::modifier(|c| c.barre_windows_auto = auto);
    }
    barre_windows(!oui);
    config::modifier(|c| c.barre_windows_masquee = oui);
}
/// L'Explorateur remet parfois sa barre de lui-même (redémarrage, menu Démarrer).
pub fn tenir_barre_masquee() {
    unsafe { if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None) { if IsWindowVisible(h).as_bool() { barre_windows(false); } } }
}
fn delai() -> HSTRING { config::nom("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize") }
fn run() -> HSTRING { config::nom("Software\\Microsoft\\Windows\\CurrentVersion\\Run") }
pub fn au_demarrage() -> bool { unsafe { RegGetValueW(HKEY_CURRENT_USER, &run(), w!("Brise"), RRF_RT_REG_SZ, None, None, None).is_ok() } }
pub fn oublier_demarrage() { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &run(), w!("Brise")); let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &delai(), w!("StartupDelayInMSec")); } }
pub fn basculer_demarrage() {
    if au_demarrage() { return oublier_demarrage(); }
    if let Ok(e) = std::env::current_exe() { lancer_au_demarrage(&e); }
}
fn ligne_demarrage(exe: &std::path::Path) -> String { format!("\"{}\" --demarrage", exe.display()) }
pub fn lancer_au_demarrage(exe: &std::path::Path) {
    let s: Vec<u16> = ligne_demarrage(exe).encode_utf16().chain([0]).collect();
    // Windows attend plusieurs secondes avant de lancer les programmes du démarrage : on lève cette attente.
    let zero = 0u32;
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &delai(), w!("StartupDelayInMSec"), REG_DWORD.0, Some(&zero as *const _ as _), 4);
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &run(), w!("Brise"), REG_SZ.0, Some(s.as_ptr() as _), (s.len() * 2) as u32);
    }
}
/// Vrai si le lancement au démarrage vise ce fichier-là.
pub fn demarrage_vise(exe: &std::path::Path) -> bool {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let lu = unsafe { RegGetValueW(HKEY_CURRENT_USER, &run(), w!("Brise"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() };
    lu && String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).eq_ignore_ascii_case(&ligne_demarrage(exe))
}
