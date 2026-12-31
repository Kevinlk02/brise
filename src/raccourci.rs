//! Ctrl + Maj, tapés seuls et relâchés : la barre.
//! Ctrl seul, tenu 3 secondes, partout : il écoute. Une autre touche, un clic ou la molette annulent.
//! Ctrl+Maj+T, Ctrl+C, Ctrl+clic et Ctrl+molette restent intacts.
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Default)]
struct Suivi { ctrl: bool, maj: bool, arme: Option<Instant>, gache: bool }
impl Suivi {
    /// Vrai quand le geste est complet.
    fn touche(&mut self, vk: u16, bas: bool, t: Instant) -> bool {
        let ctrl = matches!(VIRTUAL_KEY(vk), VK_LCONTROL | VK_RCONTROL | VK_CONTROL);
        let maj = matches!(VIRTUAL_KEY(vk), VK_LSHIFT | VK_RSHIFT | VK_SHIFT);
        if !ctrl && !maj { if bas { self.gache = true; self.arme = None; } return false; }
        if ctrl { self.ctrl = bas } else { self.maj = bas }
        if bas {
            if self.ctrl && self.maj && !self.gache && self.arme.is_none() { self.arme = Some(t); }
            return false;
        }
        // Tant qu'une des deux reste tenue, c'est peut-être une dictée : on attend.
        if self.ctrl || self.maj { return false; }
        self.gache = false;
        self.arme.take().is_some_and(|a| t.duration_since(a) < Duration::from_millis(600))
    }
}
/// Ctrl maintenu : on prévient après 0,6 s, on déclenche à 3 s.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Geste { Barre, Prepare, Micro, Annule, Dicte }
const PREPARE: Duration = Duration::from_millis(600);
/// Le micro met presque une seconde à s'ouvrir : on le demande avant la fin du maintien.
const MICRO: Duration = Duration::from_millis(1600);
const DICTE: Duration = Duration::from_secs(3);
#[derive(Default)]
struct Maintien { debut: Option<Instant>, prevenu: bool, micro: bool, tenu: bool, maj: bool, gache: bool }
impl Maintien {
    fn touche(&mut self, vk: u16, bas: bool, t: Instant) -> Option<Geste> {
        match VIRTUAL_KEY(vk) {
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL if !bas => { let g = self.annuler(); *self = Self::default(); g }
            // Windows répète la touche tant qu'elle est tenue : seul le premier appui compte.
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => { if !self.tenu { self.tenu = true; self.debut = Some(t); } None }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => { if bas && self.tenu && !self.maj && !self.gache { self.maj = true; self.prevenu = false; self.debut = Some(t); } None }
            _ if bas && self.tenu => { self.gache = true; self.annuler() }
            _ => None,
        }
    }
    fn annuler(&mut self) -> Option<Geste> { let p = self.prevenu || self.micro; self.debut = None; self.prevenu = false; self.micro = false; p.then_some(Geste::Annule) }
    fn temps(&mut self, t: Instant) -> Option<Geste> {
        let d = t.duration_since(self.debut?);
        if d >= DICTE { self.debut = None; self.gache = true; self.prevenu = false; self.micro = false; return Some(Geste::Dicte); }
        if d >= MICRO && !self.micro { self.micro = true; return Some(Geste::Micro); }
        if d >= PREPARE && !self.prevenu { self.prevenu = true; return Some(Geste::Prepare); }
        None
    }
}
#[derive(Default)]
struct Tout { suivi: Suivi, maintien: Maintien, dire: Option<Box<dyn Fn(Geste)>>, souris: Option<HHOOK> }
impl Tout {
    fn dire(&self, g: Option<Geste>) { if let (Some(g), Some(f)) = (g, &self.dire) { f(g) } }
    /// La souris n'est surveillée que pendant le maintien de Ctrl.
    unsafe fn surveiller_souris(&mut self) {
        if self.maintien.debut.is_some() { if self.souris.is_none() { self.souris = SetWindowsHookExW(WH_MOUSE_LL, Some(crochet_souris), Some(GetModuleHandleW(None).unwrap_or_default().into()), 0).ok(); } }
        else if let Some(h) = self.souris.take() { let _ = UnhookWindowsHookEx(h); }
    }
}
thread_local!(static S: RefCell<Tout> = RefCell::new(Tout::default()));

unsafe extern "system" fn crochet_souris(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL) { S.with_borrow_mut(|s| { let g = s.maintien.annuler(); s.maintien.gache = true; s.dire(g); }); }
    CallNextHookEx(None, n, w, l)
}

unsafe extern "system" fn crochet(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if k.vkCode != 0xE8 {
            let bas = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let t = Instant::now();
            S.with_borrow_mut(|s| {
                // Un relâchement perdu (écran de verrouillage) ne doit pas bloquer la suite.
                if bas && s.suivi.gache && GetAsyncKeyState(VK_CONTROL.0 as i32) >= 0 && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 { s.suivi = Suivi::default(); }
                // Les touches envoyées par un programme (dont notre Win+H) ne comptent pas pour le maintien.
                if k.flags.0 & LLKHF_INJECTED.0 == 0 || cfg!(debug_assertions) { let g = s.maintien.touche(k.vkCode as u16, bas, t); s.dire(g); s.surveiller_souris(); }
                if s.suivi.touche(k.vkCode as u16, bas, t) { s.dire(Some(Geste::Barre)); }
            });
        }
    }
    CallNextHookEx(None, n, w, l)
}
pub fn ecouter(f: impl Fn(Geste) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        S.with_borrow_mut(|s| s.dire = Some(Box::new(f)));
        let m = GetModuleHandleW(None).unwrap_or_default();
        // Un crochet trop lent est débranché par Windows sans prévenir : ce fil passe avant les autres.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let poser = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(crochet), Some(m.into()), 0);
        let Ok(mut h) = poser() else { crate::journal::noter("clavier : crochet refusé"); return };
        let mut depuis = Instant::now();
        SetTimer(None, 0, 100, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Au cas où il aurait sauté quand même : on le rebranche toutes les 20 s, quand rien n'est tenu.
            if msg.message == WM_TIMER && depuis.elapsed() > Duration::from_secs(20) && S.with_borrow(|s| !s.maintien.tenu && !s.suivi.ctrl && !s.suivi.maj) {
                if let Ok(n) = poser() { let _ = UnhookWindowsHookEx(h); h = n; }
                depuis = Instant::now();
            }
            if msg.message == WM_TIMER { S.with_borrow_mut(|s| { let g = s.maintien.temps(Instant::now()); s.dire(g); s.surveiller_souris(); }); }
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    const C: u16 = 0xA2;
    const M: u16 = 0xA0;
    fn jouer(e: &[(u16, bool, u64)]) -> usize {
        let (mut s, t) = (Suivi::default(), Instant::now());
        e.iter().filter(|(k, b, ms)| s.touche(*k, *b, t + Duration::from_millis(*ms))).count()
    }
    /// Joue des touches (code, enfoncée, ms) et rend les gestes avec le temps qui passe.
    fn tenir(e: &[(u16, bool, u64)], fin: u64) -> Vec<Geste> {
        let (mut m, t, mut r) = (Maintien::default(), Instant::now(), vec![]);
        for ms in (0..=fin).step_by(10) {
            let n = t + Duration::from_millis(ms);
            for (k, b, _) in e.iter().filter(|x| x.2 == ms) { r.extend(m.touche(*k, *b, n)); }
            if ms % 100 == 0 { r.extend(m.temps(n)); }
        }
        r
    }
    use Geste::*;
    #[test] fn ctrl_3s() { assert_eq!(tenir(&[(C, true, 0), (C, true, 500), (C, true, 4000)], 9000), [Prepare, Micro, Dicte]); }
    #[test] fn ctrl_maj_ctrl() { assert_eq!(tenir(&[(C, true, 0), (M, true, 200), (M, false, 300)], 5000), [Prepare, Micro, Dicte]); }
    #[test] fn deux_tenues() { assert_eq!(tenir(&[(C, true, 0), (M, true, 200), (M, true, 700), (M, true, 2000)], 5000), [Prepare, Micro, Dicte]); }
    #[test] fn relache_avant() { assert_eq!(tenir(&[(C, true, 0), (C, false, 2000)], 6000), [Prepare, Micro, Annule]); }
    #[test] fn ctrl_c() { assert_eq!(tenir(&[(C, true, 0), (0x43, true, 900)], 6000), [Prepare, Annule]); }
    #[test] fn ctrl_maj_fleche() { assert_eq!(tenir(&[(C, true, 0), (M, true, 100), (0x27, true, 200), (M, false, 400), (M, true, 500)], 6000), []); }
    #[test] fn barre_attend_ctrl() { assert_eq!(jouer(&[(C, true, 0), (M, true, 100), (M, false, 200), (C, false, 3500)]), 0); }
    #[test] fn geste_simple() { assert_eq!(jouer(&[(C, true, 0), (M, true, 20), (M, false, 90), (C, false, 100)]), 1); }
    #[test] fn deux_fois() { assert_eq!(jouer(&[(C, true, 0), (M, true, 9), (C, false, 20), (M, false, 30), (M, true, 300), (C, true, 310), (C, false, 350), (M, false, 360)]), 2); }
    #[test] fn autre_raccourci() { assert_eq!(jouer(&[(C, true, 0), (M, true, 9), (0x54, true, 20), (0x54, false, 30), (M, false, 40), (C, false, 50)]), 0); }
    #[test] fn trop_long() { assert_eq!(jouer(&[(C, true, 0), (M, true, 9), (M, false, 900), (C, false, 910)]), 0); }
    #[test] fn repetition_clavier() { assert_eq!(jouer(&[(C, true, 0), (C, true, 5), (M, true, 9), (M, true, 30), (M, false, 60), (C, false, 70)]), 1); }
}
