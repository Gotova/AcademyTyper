//! Wi-Fi for the Sovereign Gate: the networks this PC can see (to pick the display's network from a
//! list) and this PC's own network on request.
//!
//! The password is never written to disk. A typed one stays in memory until the app closes; one
//! taken from this PC is read from Windows again when it is needed. (Storing it encrypted made the
//! app look like a password stealer to Windows Defender.)
//!
//! Nothing here runs on its own: only when the settings window asks (SOVEREIGN_GATE.md: Wi-Fi is
//! taken from the PC only on a button press).

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::core::{GUID, PCWSTR, PWSTR};

/// What the display should connect to. Only the name and where the password comes from are saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct WifiSettings {
    pub ssid: String,
    /// The password is this PC's own for that network, read from Windows when it is sent.
    pub from_pc: bool,
    /// A typed password (or one just taken over): memory only, gone when the app closes.
    #[serde(skip)]
    pub password: Option<String>,
}

impl WifiSettings {
    /// The password to send to the display, if there is one.
    #[allow(dead_code)] // used once the display link exists (SOVEREIGN_GATE.md, phase 4)
    pub fn password_now(&self) -> Option<String> {
        if self.password.is_some() || !self.from_pc {
            return self.password.clone();
        }
        match this_pc() {
            Ok((ssid, password)) if ssid == self.ssid => password,
            _ => None,
        }
    }
}

/// A network nearby, as the settings list shows it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub ssid: String,
    /// 0-100.
    pub signal: u32,
    /// Sends on 2.4 GHz (the only band the display's chip can use).
    pub usable: bool,
    /// This PC is connected to it.
    pub connected: bool,
}

/// Why the networks can't be listed; the settings window explains each.
pub const NO_WIFI: &str = "no-wifi";
pub const NO_PERMISSION: &str = "no-permission";

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_SERVICE_NOT_ACTIVE: u32 = 1062;

/// An open WLAN client handle, closed on drop.
struct Client(HANDLE);

impl Client {
    fn open() -> Result<Self, String> {
        let (mut version, mut handle) = (0u32, HANDLE::default());
        match unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) } {
            0 => Ok(Client(handle)),
            ERROR_SERVICE_NOT_ACTIVE => Err(NO_WIFI.into()),
            e => Err(format!("WLAN error {e}")),
        }
    }

    /// The first Wi-Fi adapter.
    fn interface(&self) -> Result<GUID, String> {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        check(unsafe { WlanEnumInterfaces(self.0, None, &mut list) })?;
        let guid = unsafe {
            let l = &*list;
            let g = (l.dwNumberOfItems > 0).then(|| l.InterfaceInfo[0].InterfaceGuid);
            WlanFreeMemory(list as _);
            g
        };
        guid.ok_or_else(|| NO_WIFI.to_string())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

fn check(code: u32) -> Result<(), String> {
    match code {
        0 => Ok(()),
        // Since Windows 11 24H2, listing networks needs location access for desktop apps.
        ERROR_ACCESS_DENIED => Err(NO_PERMISSION.into()),
        ERROR_SERVICE_NOT_ACTIVE => Err(NO_WIFI.into()),
        e => Err(format!("WLAN error {e}")),
    }
}

fn ssid_text(s: &DOT11_SSID) -> String {
    String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned()
}

fn is_2_4_ghz(center_khz: u32) -> bool {
    (2_400_000..2_500_000).contains(&center_khz)
}

/// Asks the adapter to look for networks again (results arrive within a few seconds).
pub fn rescan() -> Result<(), String> {
    let client = Client::open()?;
    let guid = client.interface()?;
    check(unsafe { WlanScan(client.0, &guid, None, None, None) })
}

/// The networks from the adapter's last scan, strongest first; hidden ones are left out.
pub fn networks() -> Result<Vec<Network>, String> {
    let client = Client::open()?;
    let guid = client.interface()?;
    let mut out: Vec<Network> = Vec::new();

    // Every access point with its frequency: decides which networks the display can use.
    let mut bss: *mut WLAN_BSS_LIST = std::ptr::null_mut();
    check(unsafe { WlanGetNetworkBssList(client.0, &guid, None, dot11_BSS_type_any, false, None, &mut bss) })?;
    unsafe {
        let list = &*bss;
        let entries = std::slice::from_raw_parts(list.wlanBssEntries.as_ptr(), list.dwNumberOfItems as usize);
        for e in entries {
            let ssid = ssid_text(&e.dot11Ssid);
            if ssid.is_empty() {
                continue;
            }
            let usable = is_2_4_ghz(e.ulChCenterFrequency);
            match out.iter_mut().find(|n| n.ssid == ssid) {
                Some(n) => {
                    n.signal = n.signal.max(e.uLinkQuality);
                    n.usable |= usable;
                }
                None => out.push(Network { ssid, signal: e.uLinkQuality, usable, connected: false }),
            }
        }
        WlanFreeMemory(bss as _);
    }

    // Which one this PC is on.
    let mut avail: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
    if unsafe { WlanGetAvailableNetworkList(client.0, &guid, 0, None, &mut avail) } == 0 {
        unsafe {
            let list = &*avail;
            let nets = std::slice::from_raw_parts(list.Network.as_ptr(), list.dwNumberOfItems as usize);
            for a in nets.iter().filter(|a| a.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0) {
                let ssid = ssid_text(&a.dot11Ssid);
                if let Some(n) = out.iter_mut().find(|n| n.ssid == ssid) {
                    n.connected = true;
                }
            }
            WlanFreeMemory(avail as _);
        }
    }

    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.usable.cmp(&a.usable)).then(b.signal.cmp(&a.signal)));
    Ok(out)
}

/// The network this PC is connected to, and its password if Windows hands it out (it may only do
/// so for administrators; then the user types it).
pub fn this_pc() -> Result<(String, Option<String>), String> {
    let client = Client::open()?;
    let guid = client.interface()?;
    let (mut size, mut data) = (0u32, std::ptr::null_mut());
    check(unsafe { WlanQueryInterface(client.0, &guid, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None) })
        .map_err(|e| if e.starts_with("WLAN error") { "not-connected".into() } else { e })?;
    let (ssid, profile) = unsafe {
        let c = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
        let r = (ssid_text(&c.wlanAssociationAttributes.dot11Ssid), c.strProfileName);
        WlanFreeMemory(data);
        r
    };
    let mut xml = PWSTR::null();
    let mut flags = WLAN_PROFILE_GET_PLAINTEXT_KEY;
    let password = if unsafe { WlanGetProfile(client.0, &guid, PCWSTR(profile.as_ptr()), None, &mut xml, Some(&mut flags), None) } == 0 {
        let text = unsafe { xml.to_string().unwrap_or_default() };
        unsafe { WlanFreeMemory(xml.0 as _) };
        plain_key(&text)
    } else {
        None
    };
    Ok((ssid, password))
}

/// The key from a WLAN profile, when it isn't encrypted.
fn plain_key(xml: &str) -> Option<String> {
    let tag = |name: &str| {
        let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
        let end = xml[start..].find(&format!("</{name}>"))? + start;
        Some(xml[start..end].to_string())
    };
    if tag("protected").as_deref() == Some("true") {
        return None;
    }
    tag("keyMaterial")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_never_saved() {
        let w = WifiSettings { ssid: "Home".into(), from_pc: false, password: Some("geheim".into()) };
        let text = serde_json::to_string(&w).unwrap();
        assert!(!text.contains("geheim"), "{text}");
        // Old saves with an encrypted password load without it.
        let old: WifiSettings = serde_json::from_str(r#"{"ssid":"Home","password":"00ff"}"#).unwrap();
        assert_eq!(old, WifiSettings { ssid: "Home".into(), from_pc: false, password: None });
    }

    #[test]
    fn key_only_when_not_encrypted() {
        let open = "<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>abc</keyMaterial></sharedKey>";
        let locked = "<sharedKey><keyType>passPhrase</keyType><protected>true</protected><keyMaterial>01000000D08C</keyMaterial></sharedKey>";
        assert_eq!(plain_key(open).as_deref(), Some("abc"));
        assert_eq!(plain_key(locked), None);
    }

    #[test]
    fn bands() {
        assert!(is_2_4_ghz(2_437_000));
        assert!(!is_2_4_ghz(5_180_000));
        assert!(!is_2_4_ghz(5_955_000));
    }

    /// Needs a Wi-Fi adapter; prints names only (no passwords).
    #[test]
    #[ignore]
    fn lists_networks() {
        for n in networks().unwrap() {
            println!("{n:?}");
        }
        let (ssid, password) = this_pc().unwrap();
        println!("this PC: {ssid}, password readable: {}", password.is_some());
    }
}
