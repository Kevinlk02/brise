//! La dictée de Windows vient avec un petit panneau (un micro bleu). Brise le rend invisible pendant ses propres dictées,
//! suit le vrai état du micro, et rend le panneau intact dès que c'est fini : Windows + H reste normal pour l'utilisateur.
use crate::{apps::com, fenetres};
use std::{sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex}, thread, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, Media::Audio::*, System::{Com::CLSCTX_ALL, Com::CoCreateInstance, Threading::*}, UI::WindowsAndMessaging::*}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Moment { Ecoute, Fin, Absente }
/// Windows écoute en ce moment, à la demande de Brise.
pub static ECOUTE: AtomicBool = AtomicBool::new(false);
static SUIVI: AtomicBool = AtomicBool::new(false);
static DEMANDE: AtomicBool = AtomicBool::new(false);
/// Du texte est arrivé dans la barre : la dictée marche, même si son micro reste invisible.
pub static TEXTE: AtomicBool = AtomicBool::new(false);
/// Le panneau peut être caché : la dictée a déjà marché sur ce PC.
static CACHER: AtomicBool = AtomicBool::new(false);
static DEPUIS: Mutex<Option<Instant>> = Mutex::new(None);

unsafe fn processus(pid: u32) -> String {
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
    let _ = CloseHandle(p);
    if ok { String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or_default().to_lowercase() } else { String::new() }
}
unsafe fn style(h: HWND) -> isize { GetWindowLongPtrW(h, GWL_EXSTYLE) }
/// Les cadres flottants de Windows (vrai) et les bulles de la dictée (faux). EnumWindows ne les montre pas tous.
unsafe fn fenetres_de_windows() -> Vec<(HWND, bool)> {
    let mut v = vec![];
    for (classe, cadre, exe) in [(w!("ApplicationFrameWindow"), true, "explorer.exe"), (w!("Xaml_WindowedPopupClass"), false, "textinputhost.exe")] {
        let mut h = HWND::default();
        while let Ok(n) = FindWindowExW(None, Some(h), classe, None) {
            if n.is_invalid() { break; }
            h = n;
            let flottant = (WS_EX_TOPMOST | WS_EX_NOACTIVATE).0 as isize;
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if (!cadre || style(h) & flottant == flottant) && processus(pid) == exe { v.push((h, cadre)); }
        }
    }
    v
}
unsafe fn affichee(h: HWND) -> bool {
    let mut c = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4);
    c == 0 && IsWindowVisible(h).as_bool()
}
fn voile() -> isize { (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize }
unsafe fn voiler(h: HWND) {
    if style(h) & voile() == voile() { return; }
    SetWindowLongPtrW(h, GWL_EXSTYLE, style(h) | voile());
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
}
unsafe fn devoiler(h: HWND) {
    if style(h) & voile() != voile() { return; }
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
    SetWindowLongPtrW(h, GWL_EXSTYLE, style(h) & !voile());
}
/// Rend à Windows toutes ses fenêtres. Sans effet si rien n'est caché.
pub fn rendre() { unsafe { for (h, _) in fenetres_de_windows() { devoiler(h); } } }

/// Les programmes qui tiennent le micro en ce moment.
unsafe fn preneurs(m: &IAudioSessionManager2) -> Result<Vec<u32>> {
    let mut v = vec![];
    let s = m.GetSessionEnumerator()?;
    for i in 0..s.GetCount()? {
        let c = s.GetSession(i)?;
        if c.GetState()? == AudioSessionStateActive { v.push(c.cast::<IAudioSessionControl2>()?.GetProcessId().unwrap_or(0)); }
    }
    Ok(v)
}
unsafe fn tous(m: &[IAudioSessionManager2]) -> Vec<u32> { m.iter().flat_map(|m| preneurs(m).unwrap_or_default()).collect() }
/// La dictée tient-elle le micro ? Selon la version de Windows, ce n'est pas toujours le même programme :
/// celui qui l'a pris juste après notre demande compte aussi.
unsafe fn dictee_ecoute(m: &[IAudioSessionManager2], avant: &[u32]) -> Option<String> {
    // Pour les essais : un PC où l'écoute reste invisible.
    if cfg!(debug_assertions) && std::env::var_os("BRISE_SOURDE").is_some() { return None; }
    tous(m).into_iter().find_map(|p| { let n = processus(p); (n == "textinputhost.exe" || !avant.contains(&p)).then_some(n) })
}
/// Tous les micros branchés : Windows n'écoute pas forcément celui par défaut.
unsafe fn sessions() -> Result<Vec<IAudioSessionManager2>> {
    com();
    let l = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
    Ok((0..l.GetCount()?).filter_map(|i| l.Item(i).ok()?.Activate(CLSCTX_ALL, None).ok()).collect())
}
pub fn nombre_de_micros() -> Option<usize> { unsafe { sessions().ok().map(|v| v.len()) } }

/// Démarre (ou arrête, si elle écoute) la dictée de Windows et raconte ce qui se passe.
/// `cacher` : sans son panneau. Sinon il reste visible, avec plus de temps pour répondre à ses questions.
pub fn dicter(cacher: bool, dire: impl Fn(Moment) + Send + 'static) {
    *DEPUIS.lock().unwrap() = Some(Instant::now());
    DEMANDE.store(true, SeqCst);
    let deja = SUIVI.swap(true, SeqCst);
    if !deja { CACHER.store(cacher, SeqCst); TEXTE.store(false, SeqCst); }
    // Caché d'avance, le panneau n'a pas le temps de clignoter.
    if !deja && cacher { unsafe { for (h, _) in fenetres_de_windows() { voiler(h); } } }
    // Qui tenait déjà le micro (un appel, un enregistrement…) n'est pas la dictée.
    let avant = if deja { vec![] } else { unsafe { tous(&sessions().unwrap_or_default()) } };
    fenetres::dictee_windows();
    if deja { return; }
    thread::spawn(move || unsafe {
        let micros = sessions().unwrap_or_default();
        let patience = Duration::from_secs(if cacher { 7 } else { 40 });
        let mut entendu = false;
        let (mut vu, mut absent, mut ecoute, mut muet, mut dernier) = (false, None::<Instant>, false, None::<Instant>, None::<Instant>);
        let mut siens = vec![];
        loop {
            thread::sleep(Duration::from_millis(if vu { 60 } else { 12 }));
            let l = fenetres_de_windows();
            let la = l.iter().any(|(h, cadre)| *cadre && affichee(*h));
            // Les autres cadres de Windows sont rendus tout de suite ; celui de la dictée, seulement une fois bien fermé.
            if CACHER.load(SeqCst) { for (h, cadre) in &l { if affichee(*h) { voiler(*h); if !siens.contains(h) { siens.push(*h); } } else if vu && *cadre && !siens.contains(h) { devoiler(*h) } } }
            if la { vu = true; absent = None; } else if vu && absent.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(if cacher || entendu { 400 } else { 2500 }) { if !entendu { dire(Moment::Absente); } break; }
            if dernier.is_none_or(|d| d.elapsed() > Duration::from_millis(100)) {
                dernier = Some(Instant::now());
                if let Some(qui) = dictee_ecoute(&micros, &avant) {
                    muet = None;
                    if !ecoute {
                        // Relancée sans Brise (Windows + H à la main) : le panneau redevient visible.
                        if !DEMANDE.swap(false, SeqCst) { break; }
                        if !entendu { crate::journal::noter(&format!("voix : micro tenu par {qui}")); }
                        ecoute = true; entendu = true; ECOUTE.store(true, SeqCst); dire(Moment::Ecoute);
                    }
                } else if ecoute && muet.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(500) { ecoute = false; ECOUTE.store(false, SeqCst); dire(Moment::Fin); }
            }
            // Pas de champ de texte, pas d'internet… : Windows l'explique dans son panneau, il faut le laisser voir.
            if TEXTE.load(SeqCst) { entendu = true; }
            if !ecoute && DEPUIS.lock().unwrap().is_some_and(|d| d.elapsed() > if vu { patience } else { patience.min(Duration::from_secs(12)) }) && DEMANDE.swap(false, SeqCst) { if !entendu { dire(Moment::Absente); } break; }
        }
        rendre();
        ECOUTE.store(false, SeqCst);
        SUIVI.store(false, SeqCst);
        if ecoute { dire(Moment::Fin); }
    });
}
