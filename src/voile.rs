//! L'écran de chargement : une simple fenêtre Windows, affichée avant tout le reste.
//! Il part dès que l'interface est prête, au bout de 12 secondes quoi qu'il arrive, ou d'un clic.
use std::{sync::atomic::{AtomicU32, Ordering::SeqCst}, time::Instant};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*}};

/// Pages prêtes : dock, îlot, bureau.
pub static PRETES: AtomicU32 = AtomicU32::new(0);
static CLIC: AtomicU32 = AtomicU32::new(0);
const ZL: i32 = 360;
const ZH: i32 = 200;

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m { WM_LBUTTONDOWN | WM_RBUTTONDOWN => { CLIC.store(1, SeqCst); LRESULT(0) } WM_ERASEBKGND => LRESULT(1), WM_SETCURSOR => { let _ = SetCursor(None); LRESULT(1) } _ => DefWindowProcW(h, m, w, l) }
}
/// Couverture d'un rectangle arrondi, bord adouci.
fn pave(x: f32, y: f32, cx: f32, cy: f32, l: f32, h: f32, r: f32) -> f32 {
    let r = r.min(l / 2.).min(h / 2.);
    let (dx, dy) = (((x - cx).abs() - l / 2. + r).max(0.), ((y - cy).abs() - h / 2. + r).max(0.));
    (r - dx.hypot(dy) + 0.5).clamp(0., 1.) * if (x - cx).abs() <= l / 2. + 0.5 && (y - cy).abs() <= h / 2. + 0.5 { 1. } else { 0. }
}
/// Le compagnon qui ouvre les yeux, et un trait qui se remplit.
fn dessiner(fond: &[u8], t: f32, part: f32) -> Vec<u8> {
    let mut o = fond.to_vec();
    let k = (t / 0.45).clamp(0., 1.);
    let clin = { let c = t % 2.6; if (2.3..2.45).contains(&c) { 0.12 } else { 1. } };
    let regard = (t * 1.7).sin() * 5.;
    for y in 0..ZH { for x in 0..ZL {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let i = ((y * ZL + x) * 4) as usize;
        let c = ZL as f32 / 2.;
        let mut poser = |a: f32, b: [f32; 3]| if a > 0. { for q in 0..3 { o[i + q] = (o[i + q] as f32 * (1. - a) + b[q] * a) as u8; } };
        for s in [-1f32, 1.] {
            let (ex, ey) = (c + s * 21. + regard, 74.);
            let d = ((fx - ex).hypot((fy - ey) * 0.75) / 46.).min(1.);
            poser((1. - d).powi(3) * 0.30 * k, if s < 0. { [192., 122., 255.] } else { [255., 195., 79.] });
        }
        for s in [-1f32, 1.] { poser(pave(fx, fy, c + s * 21. + regard, 74., 15., 38. * k * clin + 2., 8.), [255., 250., 240.]); }
        poser(pave(fx, fy, c, 158., 132., 4., 2.) * 0.22 * k, [255.; 3]);
        let l = 132. * part;
        if l > 1. { poser(pave(fx, fy, c - 66. + l / 2., 158., l, 4., 2.) * k, [255.; 3]); }
    } }
    o
}
fn entete(l: i32, h: i32) -> BITMAPINFO { BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() } }

pub fn lever() {
    std::thread::spawn(|| unsafe {
        let _ = (|| -> Result<()> {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let classe = w!("BriseVoile");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: inst, lpszClassName: classe, ..Default::default() });
            let (l, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let f = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, classe, w!("Brise"), WS_POPUP, 0, 0, l, h, None, None, Some(inst), None)?;
            SetLayeredWindowAttributes(f, COLORREF(0), 255, LWA_ALPHA)?;
            let _ = ShowWindow(f, SW_SHOWNOACTIVATE);
            let dc = GetDC(Some(f));
            PatBlt(dc, 0, 0, l, h, BLACKNESS).ok()?;
            // Le fond d'écran, flouté et assombri : la suite se lit à travers.
            let mut fond = crate::verre::fond_sombre(l as u32, h as u32).unwrap_or_else(|| vec![0; (l * h * 4) as usize]);
            fond.resize((l * h * 4) as usize, 0);
            SetDIBitsToDevice(dc, 0, 0, l as u32, h as u32, 0, 0, 0, h as u32, fond.as_ptr() as _, &entete(l, h), DIB_RGB_COLORS);
            let (zx, zy) = ((l - ZL) / 2, (h - ZH) / 2);
            let coin: Vec<u8> = (0..ZH).flat_map(|y| { let d = (((zy + y) * l + zx) * 4) as usize; fond[d..d + (ZL * 4) as usize].to_vec() }).collect();
            drop(fond);
            let (t0, mut part, mut sortie) = (Instant::now(), 0f32, None::<Instant>);
            loop {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                let t = t0.elapsed().as_secs_f32();
                let pretes = PRETES.load(SeqCst).min(3);
                part += ((0.12 + pretes as f32 / 3. * 0.88) * (0.55 + 0.45 * (t / 1.2).min(1.)) - part) * 0.12;
                let o = dessiner(&coin, t, part.clamp(0., 1.));
                SetDIBitsToDevice(dc, zx, zy, ZL as u32, ZH as u32, 0, 0, 0, ZH as u32, o.as_ptr() as _, &entete(ZL, ZH), DIB_RGB_COLORS);
                if sortie.is_none() && ((pretes >= 3 && part > 0.97 && t > 1.2) || t > 12. || CLIC.load(SeqCst) == 1) { sortie = Some(Instant::now()); crate::journal::noter(&format!("démarrage : prêt en {t:.1} s ({pretes}/3)")); }
                match sortie {
                    Some(s) => { let a = 1. - s.elapsed().as_secs_f32() / 0.45; if a <= 0. { break; } SetLayeredWindowAttributes(f, COLORREF(0), (a * a * (3. - 2. * a) * 255.) as u8, LWA_ALPHA)?; }
                    // La barre Windows et nos propres fenêtres se posent aussi au premier plan : le voile repasse devant.
                    None => { let _ = SetWindowPos(f, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            ReleaseDC(Some(f), dc);
            let _ = DestroyWindow(f);
            Ok(())
        })();
    });
}
