//! Les icônes du bureau, redessinées par Brise. L'Explorateur reste maître de la liste
//! et des positions : on les lit et on les écrit chez lui, sans toucher aux raccourcis.
use crate::{apps, fenetres};
use serde::Serialize;
use std::cell::RefCell;
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Variant::VARIANT}, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}}};

#[derive(Serialize, Clone, PartialEq, Default)]
pub struct Element { pub id: String, pub nom: String, pub x: i32, pub y: i32 }
#[derive(Serialize, Clone, PartialEq, Default)]
pub struct Bureau { pub elements: Vec<Element>, pub icone: i32, pub pas_x: i32, pub pas_y: i32 }

pub const CORBEILLE: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

/// La vue du bureau, telle que l'Explorateur la tient.
unsafe fn vue() -> Result<IFolderView2> {
    apps::com();
    let l: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut h = 0;
    let vide = VARIANT::default();
    let d = l.FindWindowSW(&vide, &vide, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
    let s: IServiceProvider = d.cast()?;
    let b: IShellBrowser = s.QueryService(&SID_STopLevelBrowser)?;
    b.QueryActiveShellView()?.cast()
}
unsafe fn parcourir(v: &IFolderView2, mut f: impl FnMut(&IShellFolder, *mut ITEMIDLIST, String) -> bool) -> Result<()> {
    let d: IShellFolder = v.GetFolder()?;
    for i in 0..v.ItemCount(SVGIO_ALLVIEW)? {
        let Ok(p) = v.Item(i) else { continue };
        let nom = SHCreateItemWithParent::<_, IShellItem>(None, &d, p).and_then(|s| s.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).map(|n| apps::texte(n)).unwrap_or_default();
        let suite = f(&d, p, nom);
        CoTaskMemFree(Some(p as _));
        if !suite { break; }
    }
    Ok(())
}
fn corbeille_pleine() -> bool {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(None, &mut i).is_ok() && i.i64NumItems > 0 }
}
pub fn lire() -> Result<Bureau> {
    unsafe {
        let v = vue()?;
        let (mut mode, mut taille, mut pas) = (FOLDERVIEWMODE::default(), 0, POINT::default());
        v.GetViewModeAndIconSize(&mut mode, &mut taille)?;
        v.GetSpacing(&mut pas)?;
        let mut b = Bureau { icone: taille, pas_x: pas.x, pas_y: pas.y, ..Default::default() };
        parcourir(&v, |d, p, id| {
            let Ok(o) = v.GetItemPosition(p) else { return true };
            let nom = SHCreateItemWithParent::<_, IShellItem>(None, d, p).and_then(|s| s.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|n| apps::texte(n)).unwrap_or_default();
            if id.is_empty() { return true; }
            let nom = nom.strip_suffix(".lnk").map(str::to_string).unwrap_or(nom);
            // L'icône de la corbeille dépend de son contenu : l'état fait partie de l'identifiant.
            let id = if id.eq_ignore_ascii_case(CORBEILLE) && corbeille_pleine() { format!("{id}?pleine") } else { id };
            b.elements.push(Element { id, nom, x: o.x, y: o.y });
            true
        })?;
        Ok(b)
    }
}
pub fn deplacer(id: &str, x: i32, y: i32) {
    let id = id.split('?').next().unwrap_or(id);
    unsafe {
        let Ok(v) = vue() else { return };
        let _ = parcourir(&v, |_, p, nom| {
            if !nom.eq_ignore_ascii_case(id) { return true; }
            let _ = v.SelectAndPositionItems(1, &(p as *const ITEMIDLIST), Some(&POINT { x, y }), SVSI_POSITIONITEM.0 as u32);
            false
        });
    }
}

// ───────────── Le menu du clic droit, celui de Windows ─────────────
thread_local!(static MENU: RefCell<Option<IContextMenu2>> = const { RefCell::new(None) });
unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Les sous-menus (Ouvrir avec, Envoyer vers) se remplissent et se dessinent par ces messages.
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM) {
        if let Some(c) = MENU.with_borrow(|c| c.clone()) { let _ = c.HandleMenuMsg(m, w, l); return LRESULT(0); }
    }
    DefWindowProcW(h, m, w, l)
}
pub fn menu(id: &str) {
    let id = id.split('?').next().unwrap_or(id).to_string();
    std::thread::spawn(move || unsafe {
        apps::com();
        let _ = (|| -> Result<()> {
            let s: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(id), None)?;
            let c: IContextMenu = s.BindToHandler(None, &BHID_SFUIObject)?;
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let classe = w!("BriseMenu");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: inst, lpszClassName: classe, ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, classe, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
            let m = CreatePopupMenu()?;
            c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_NORMAL).ok()?;
            MENU.set(c.cast().ok());
            let mut p = POINT::default();
            GetCursorPos(&mut p)?;
            fenetres::debloquer_premier_plan();
            let _ = SetForegroundWindow(h);
            let n = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, p.x, p.y, h, None).0;
            if n > 0 {
                let i = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, hwnd: h, lpVerb: PCSTR((n - 1) as usize as *const u8), nShow: SW_SHOWNORMAL.0, ..Default::default() };
                let _ = c.InvokeCommand(&i);
                // Certaines commandes (Propriétés) vivent dans ce fil : il reste là tant qu'elles sont ouvertes.
                let fin = std::time::Instant::now() + std::time::Duration::from_secs(600);
                let mut msg = MSG::default();
                let t = SetTimer(Some(h), 1, 500, None);
                while std::time::Instant::now() < fin && GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
                let _ = KillTimer(Some(h), t);
            }
            MENU.set(None);
            let _ = DestroyMenu(m);
            let _ = DestroyWindow(h);
            Ok(())
        })();
    });
}

// ───────────── La liste d'origine et l'empilement ─────────────
unsafe extern "system" fn trouver(h: HWND, l: LPARAM) -> BOOL {
    match FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) { Ok(v) if !v.is_invalid() => { *(l.0 as *mut (HWND, HWND)) = (h, v); FALSE } _ => TRUE }
}
/// (fenêtre du bureau, sa liste d'icônes)
fn fenetres_bureau() -> Option<(HWND, HWND)> {
    unsafe {
        let mut t = (HWND::default(), HWND::default());
        let _ = EnumWindows(Some(trouver), LPARAM(&mut t as *mut _ as isize));
        if t.1.is_invalid() { return None; }
        Some((t.0, FindWindowExW(Some(t.1), None, w!("SysListView32"), None).ok()?))
    }
}
/// Montre ou cache la liste de Windows. Rien n'est enregistré : elle revient avec l'Explorateur.
pub fn montrer_windows(oui: bool) {
    if let Some((_, l)) = fenetres_bureau() { unsafe { if IsWindowVisible(l).as_bool() != oui { let _ = ShowWindowAsync(l, if oui { SW_SHOWNA } else { SW_HIDE }); } } }
}
/// Garde notre calque juste au-dessus du bureau et sous toutes les autres fenêtres.
pub fn empiler(h: HWND) {
    let Some((b, _)) = fenetres_bureau() else { return };
    unsafe {
        let options = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if GetWindow(b, GW_HWNDPREV).is_ok_and(|p| p == h) { return; }
        let mut n = GetWindow(b, GW_HWNDPREV);
        // Les fenêtres invisibles entre le bureau et nous ne comptent pas.
        while let Ok(p) = n { if p == h { return; } if IsWindowVisible(p).as_bool() && !fenetres::masquee(p) { break; } n = GetWindow(p, GW_HWNDPREV); }
        let _ = match GetWindow(b, GW_HWNDPREV) { Ok(p) if !p.is_invalid() => SetWindowPos(h, Some(p), 0, 0, 0, 0, options), _ => SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, options) };
    }
}
