//! Batterie, réseau, Bluetooth, son et luminosité.
use crate::systeme;
use serde::Serialize;
use windows::{core::*, Devices::Radios::*, Networking::Connectivity::NetworkInformation, Win32::{Foundation::*, Storage::FileSystem::*, System::{Power::*, IO::DeviceIoControl}}};

#[derive(Serialize, Clone, PartialEq, Default)]
pub struct Statut {
    batterie: Option<u8>, charge: bool, minutes: Option<u32>,
    reseau: String, cable: bool, barres: u8, wifi: Option<bool>, bluetooth: Option<bool>,
    volume: u8, muet: bool, luminosite: Option<u8>,
}
fn radio(k: RadioKind) -> Result<Radio> {
    let l = Radio::GetRadiosAsync()?.get()?;
    for i in 0..l.Size()? { let r = l.GetAt(i)?; if r.Kind()? == k { return Ok(r); } }
    Err(E_FAIL.into())
}
fn allumee(k: RadioKind) -> Option<bool> { radio(k).and_then(|r| r.State()).ok().map(|s| s == RadioState::On) }
pub fn regler_radio(nom: &str, oui: bool) { let k = if nom == "wifi" { RadioKind::WiFi } else { RadioKind::Bluetooth }; if allumee(k).is_some_and(|a| a != oui) { basculer_radio(nom); } }
pub fn basculer_radio(nom: &str) -> bool {
    let k = if nom == "wifi" { RadioKind::WiFi } else { RadioKind::Bluetooth };
    (|| -> Result<bool> {
        Radio::RequestAccessAsync()?.get()?;
        let r = radio(k)?;
        let n = if r.State()? == RadioState::On { RadioState::Off } else { RadioState::On };
        Ok(r.SetStateAsync(n)?.get()? == RadioAccessStatus::Allowed)
    })().unwrap_or(false)
}
fn reseau() -> Result<(String, bool, u8)> {
    let p = NetworkInformation::GetInternetConnectionProfile()?;
    let nom = p.ProfileName()?.to_string();
    let sans_fil = p.IsWlanConnectionProfile()?;
    Ok((nom, !sans_fil, p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4)))
}
/// L'écran du portable, par le pilote d'affichage. `None` si l'écran ne le permet pas.
fn ecran<T>(f: impl FnOnce(HANDLE) -> Result<T>) -> Result<T> {
    unsafe {
        let h = CreateFileW(w!("\\\\.\\LCD"), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)?;
        let r = f(h);
        let _ = CloseHandle(h);
        r
    }
}
fn alimentation() -> SYSTEM_POWER_STATUS { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { let _ = GetSystemPowerStatus(&mut s); } s }
fn luminosite() -> Result<u8> {
    ecran(|h| unsafe {
        let mut b = [0u8; 3];
        let mut n = 0;
        DeviceIoControl(h, 0x230498, None, 0, Some(b.as_mut_ptr() as _), 3, Some(&mut n), None)?;
        if n < 3 { return Err(E_FAIL.into()); }
        Ok(if alimentation().ACLineStatus == 1 { b[1] } else { b[2] })
    })
}
pub fn regler_luminosite(v: u8) {
    let v = v.clamp(5, 100);
    let _ = ecran(|h| unsafe { let b = [3u8, v, v]; DeviceIoControl(h, 0x23049C, Some(b.as_ptr() as _), 3, None, 0, None, None) });
}
/// (niveau, sur secteur)
pub fn batterie() -> Option<(u8, bool)> { let a = alimentation(); (a.BatteryFlag & 128 == 0 && a.BatteryLifePercent <= 100).then_some((a.BatteryLifePercent, a.ACLineStatus == 1)) }
/// Branché. Un PC fixe, sans batterie, l'est toujours.
pub fn secteur() -> bool {
    // Essais : un fichier « pile » remplace le débranchement.
    if cfg!(debug_assertions) && crate::config::dossier().join("pile").exists() { return false; }
    let a = alimentation(); a.ACLineStatus == 1 || a.BatteryFlag == 128 || (a.ACLineStatus == 255 && a.BatteryFlag == 255)
}
pub fn lire() -> Statut {
    let a = alimentation();
    let (reseau, cable, barres) = reseau().unwrap_or_default();
    let (volume, muet) = systeme::lire_volume();
    Statut {
        batterie: (a.BatteryFlag & 128 == 0 && a.BatteryLifePercent <= 100).then_some(a.BatteryLifePercent),
        charge: a.ACLineStatus == 1,
        minutes: (a.BatteryLifeTime != u32::MAX).then_some(a.BatteryLifeTime / 60),
        reseau, cable, barres, wifi: allumee(RadioKind::WiFi), bluetooth: allumee(RadioKind::Bluetooth),
        volume, muet, luminosite: luminosite().ok(),
    }
}
