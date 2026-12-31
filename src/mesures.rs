//! Processeur, mémoire, disque et carte graphique. Lus seulement quand le panneau est ouvert.
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::GetDiskFreeSpaceExW, System::{LibraryLoader::*, SystemInformation::*, Threading::GetSystemTimes}}};

#[derive(Serialize, Default)]
pub struct Mesures { cpu: f32, ram: f32, ram_go: f32, ram_total: f32, disque: f32, disque_libre: f32, gpu: Option<Gpu> }
#[derive(Serialize, Clone, Copy)]
pub struct Gpu { charge: u32, temp: u32, mem_go: f32 }

fn cpu() -> f32 {
    static AVANT: Mutex<(u64, u64)> = Mutex::new((0, 0));
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_err() { return 0.; }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let (repos, total) = (n(i), n(k) + n(u));
    let mut a = AVANT.lock().unwrap();
    let (r, t) = (repos - a.0, total - a.1);
    let premier = a.1 == 0;
    *a = (repos, total);
    if premier || t == 0 { 0. } else { (1. - r as f32 / t as f32).clamp(0., 1.) * 100. }
}
// NVIDIA : la bibliothèque du pilote, si elle est là.
#[repr(C)] #[derive(Default)] struct Charge { gpu: u32, mem: u32 }
#[repr(C)] #[derive(Default)] struct Memoire { total: u64, libre: u64, prise: u64 }
struct Nvml { carte: usize, charge: unsafe extern "C" fn(usize, *mut Charge) -> i32, temp: unsafe extern "C" fn(usize, u32, *mut u32) -> i32, mem: unsafe extern "C" fn(usize, *mut Memoire) -> i32 }
fn nvml() -> Option<&'static Nvml> {
    static N: OnceLock<Option<Nvml>> = OnceLock::new();
    N.get_or_init(|| unsafe {
        let l = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! f { ($n:literal) => { std::mem::transmute(GetProcAddress(l, s!($n))?) } }
        let init: unsafe extern "C" fn() -> i32 = f!("nvmlInit_v2");
        let par_rang: unsafe extern "C" fn(u32, *mut usize) -> i32 = f!("nvmlDeviceGetHandleByIndex_v2");
        let mut carte = 0;
        if init() != 0 || par_rang(0, &mut carte) != 0 { return None; }
        Some(Nvml { carte, charge: f!("nvmlDeviceGetUtilizationRates"), temp: f!("nvmlDeviceGetTemperature"), mem: f!("nvmlDeviceGetMemoryInfo") })
    }).as_ref()
}
fn gpu() -> Option<Gpu> {
    let n = nvml()?;
    let (mut c, mut t, mut m) = (Charge::default(), 0, Memoire::default());
    unsafe { ((n.charge)(n.carte, &mut c) == 0 && (n.temp)(n.carte, 0, &mut t) == 0 && (n.mem)(n.carte, &mut m) == 0).then_some(Gpu { charge: c.gpu, temp: t, mem_go: m.prise as f32 / 1e9 }) }
}
pub fn lire() -> Mesures {
    const GO: f32 = 1073741824.;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let (mut libre, mut total) = (0u64, 1u64);
    unsafe { let _ = GlobalMemoryStatusEx(&mut m); let _ = GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut libre), Some(&mut total), None); }
    Mesures { cpu: cpu(), ram: m.dwMemoryLoad as f32, ram_go: (m.ullTotalPhys - m.ullAvailPhys) as f32 / GO, ram_total: m.ullTotalPhys as f32 / GO, disque: (1. - libre as f32 / total as f32) * 100., disque_libre: libre as f32 / GO, gpu: gpu() }
}
