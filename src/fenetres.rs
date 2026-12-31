//! Fenêtres ouvertes : liste, mise au premier plan, rattachement à une application.
use crate::apps::{self, App};
use serde::Serialize;
use std::{collections::HashMap, path::Path};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, Storage::Packaging::Appx::GetApplicationUserModelId, System::{Com::StructuredStorage::PropVariantToStringAlloc, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::PropertiesSystem::*, WindowsAndMessaging::*}}};

#[derive(Serialize, Clone, PartialEq)]
pub struct Fenetre { pub hwnd: isize, pub titre: String, pub app: String, pub nom: String, pub active: bool, pub reduite: bool }

const AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };

unsafe extern "system" fn ajouter(h: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HWND>)).push(h);
    TRUE
}
pub fn masquee(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4); }
    c != 0
}
unsafe fn presentable(h: HWND) -> bool {
    if !IsWindowVisible(h).as_bool() || masquee(h) || GetWindowTextLengthW(h) == 0 { return false; }
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 { return false; }
    ex & WS_EX_APPWINDOW.0 != 0 || GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid())
}
/// (identifiant d'application, chemin de l'exécutable)
unsafe fn identite(h: HWND, pid: u32) -> (String, String) {
    let mut id = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&AUMID)).and_then(|v| PropVariantToStringAlloc(&v)).map(|p| apps::texte(p)).unwrap_or_default();
    let mut exe = String::new();
    if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { exe = String::from_utf16_lossy(&b[..n as usize]); }
        if id.is_empty() {
            let mut n = b.len() as u32;
            if GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS && n > 1 { id = String::from_utf16_lossy(&b[..n as usize - 1]); }
        }
        let _ = CloseHandle(p);
    }
    (id, exe)
}
fn rattacher(id: &str, exe: &str, liste: &[App]) -> (String, String) {
    // L'Explorateur ouvre parfois ses fenêtres sans identifiant.
    let id = if id.is_empty() && exe.to_lowercase().ends_with("\\windows\\explorer.exe") { "Microsoft.Windows.Explorer" } else { id };
    let trouve = liste.iter().find(|a| !id.is_empty() && a.id.eq_ignore_ascii_case(id))
        .or_else(|| liste.iter().find(|a| !exe.is_empty() && a.cible.eq_ignore_ascii_case(exe)));
    if let Some(a) = trouve { return (a.id.clone(), a.nom.clone()); }
    let nom = Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    (exe.to_string(), nom)
}

#[derive(Default)]
pub struct Lecteur { cache: HashMap<isize, (u32, String, String)>, pub active: isize }
impl Lecteur {
    pub fn oublier(&mut self) { self.cache.clear(); }
    pub fn lire(&mut self) -> Vec<Fenetre> {
        apps::com();
        unsafe {
            let moi = GetCurrentProcessId();
            let mut hs: Vec<HWND> = vec![];
            let _ = EnumWindows(Some(ajouter), LPARAM(&mut hs as *mut _ as isize));
            let devant = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(devant, Some(&mut pid));
            if pid != moi { self.active = devant.0 as isize; }
            let mut liste: Option<Vec<App>> = None;
            let mut v = vec![];
            for h in hs {
                if !presentable(h) { continue; }
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid == moi { continue; }
                let k = h.0 as isize;
                if self.cache.get(&k).map_or(true, |c| c.0 != pid) {
                    let (id, exe) = identite(h, pid);
                    let (a, n) = rattacher(&id, &exe, liste.get_or_insert_with(apps::liste));
                    self.cache.insert(k, (pid, a, n));
                }
                let (_, app, nom) = self.cache[&k].clone();
                if app.is_empty() { continue; }
                let mut b = [0u16; 256];
                let n = GetWindowTextW(h, &mut b) as usize;
                v.push(Fenetre { hwnd: k, titre: String::from_utf16_lossy(&b[..n]), app, nom, active: k == self.active, reduite: IsIconic(h).as_bool() });
            }
            self.cache.retain(|k, _| v.iter().any(|f| f.hwnd == *k));
            // L'ordre Windows change à chaque clic ; celui-ci reste stable.
            v.sort_by_key(|f| f.hwnd);
            v
        }
    }
}

/// Windows n'accorde le premier plan qu'au programme qui vient de recevoir une frappe :
/// on lui en envoie une qui n'a aucun effet.
pub fn debloquer_premier_plan() {
    unsafe {
        let t = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: f, ..Default::default() } } };
        SendInput(&[t(KEYBD_EVENT_FLAGS(0)), t(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
    }
}
pub fn activer(hwnd: isize) {
    let h = HWND(hwnd as _);
    unsafe {
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
        debloquer_premier_plan();
        let _ = SetForegroundWindow(h);
    }
}
pub fn reduire(hwnd: isize) { unsafe { let _ = ShowWindowAsync(HWND(hwnd as _), SW_MINIMIZE); } }
pub fn fermer(hwnd: isize) { unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
/// Le bureau (ou rien) est devant, et aucune application.
pub fn sur_bureau() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() { return true; }
        let mut b = [0u16; 64];
        let n = GetClassNameW(h, &mut b) as usize;
        matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}
/// Une fenêtre de Brise est devant : la barre ouverte, le dock…
pub fn chez_brise() -> bool { unsafe { let mut p = 0; GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut p)); p == std::process::id() } }
/// La classe de la fenêtre de devant, pour le journal (jamais son titre).
pub fn devant() -> String { unsafe { let mut b = [0u16; 64]; let n = GetClassNameW(GetForegroundWindow(), &mut b) as usize; String::from_utf16_lossy(&b[..n]) } }
/// Attend que Ctrl et Maj soient relâchées : tenues, elles changeraient le sens des frappes.
pub fn attendre_relachement() -> bool {
    for _ in 0..400 {
        if [VK_CONTROL, VK_SHIFT, VK_MENU].iter().all(|k| unsafe { GetAsyncKeyState(k.0 as i32) } >= 0) { return true; }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}
/// Écrit du texte là où se trouve le curseur, quelle que soit la disposition du clavier.
pub fn ecrire(t: &str) {
    if !attendre_relachement() { return; }
    let t: Vec<INPUT> = t.encode_utf16().flat_map(|c| {
        let (vk, sc, f) = if c == 10 { (VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)) } else { (VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE) };
        [f, f | KEYEVENTF_KEYUP].map(|x| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: sc, dwFlags: x, ..Default::default() } } })
    }).collect();
    for m in t.chunks(40) { unsafe { SendInput(m, size_of::<INPUT>() as i32); } std::thread::sleep(std::time::Duration::from_millis(4)); }
}
/// Windows + H, la dictée de Windows. Elle ignore les touches envoyées d'un bloc : il faut leurs codes physiques et un vrai rythme.
pub fn dictee_windows() {
    for (vk, sc, f) in [(VK_LWIN, 0x5B, KEYEVENTF_EXTENDEDKEY), (VK_H, 0x23, KEYBD_EVENT_FLAGS(0)), (VK_H, 0x23, KEYEVENTF_KEYUP), (VK_LWIN, 0x5B, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)] {
        let t = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: sc, dwFlags: f, ..Default::default() } } };
        unsafe { SendInput(&[t], size_of::<INPUT>() as i32); }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}
/// Touche Windows + une lettre.
/// La session est ouverte. Verrouillée, le bureau de saisie appartient à Windows et ne s'ouvre pas.
pub fn session_ouverte() -> bool { unsafe { use windows::Win32::System::StationsAndDesktops::*; OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP).map(|d| { let _ = CloseDesktop(d); }).is_ok() } }
/// Le menu Démarrer de Windows, toujours là pour qui en a besoin.
pub fn menu_demarrer() {
    let t = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_LWIN, dwFlags: f | KEYEVENTF_EXTENDEDKEY, dwExtraInfo: crate::raccourci::MOI, ..Default::default() } } };
    unsafe { SendInput(&[t(KEYBD_EVENT_FLAGS(0)), t(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32); }
}
pub fn avec_windows(l: VIRTUAL_KEY) {
    let t = |k, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, ..Default::default() } } };
    let (bas, haut) = (KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP);
    unsafe { SendInput(&[t(VK_LCONTROL, haut), t(VK_RCONTROL, haut), t(VK_LWIN, bas), t(l, bas), t(l, haut), t(VK_LWIN, haut)], size_of::<INPUT>() as i32); }
}
