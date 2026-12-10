//! Finding the Sovereign Gate among the PC's serial ports and talking to it.
//!
//! The board's ESP32-S3 brings its own USB serial port (USB-Serial-JTAG), which Windows shows
//! as a COM port with Espressif's USB vendor id. Only those ports are ever opened: the app never
//! sends anything to other serial devices.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::AsRawHandle;

use windows::Win32::Devices::Communication::{CLRRTS, COMMTIMEOUTS, EscapeCommFunction, PURGE_RXCLEAR, PurgeComm, SETDTR, SetCommTimeouts};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DICS_FLAG_GLOBAL, DIGCF_PRESENT, DIREG_DEV, GUID_DEVCLASS_PORTS, SP_DEVINFO_DATA, SPDRP_HARDWAREID, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW, SetupDiOpenDevRegKey,
};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Registry::{KEY_READ, RegCloseKey, RegQueryValueExW};
use windows::core::{PCWSTR, w};

/// Espressif's USB vendor id (the ESP32-S3's own USB port).
const ESPRESSIF_VID: &str = "VID_303A";

/// Whether a port's hardware ids (as Windows lists them) belong to an Espressif chip.
fn is_board(hardware_ids: &str) -> bool {
    hardware_ids.to_ascii_uppercase().split(['\\', '&', '\0']).any(|part| part == ESPRESSIF_VID)
}

/// The COM ports (like "COM5") of every Sovereign Gate plugged in now.
pub fn board_ports() -> Vec<String> {
    all_ports().into_iter().filter(|(ids, _)| is_board(ids)).map(|(_, port)| port).collect()
}

/// Every serial port present: (hardware ids, port name).
fn all_ports() -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_PORTS), PCWSTR::null(), None, DIGCF_PRESENT) else {
            return out;
        };
        for i in 0.. {
            let mut dev = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut dev).is_err() {
                break;
            }
            let mut buf = [0u8; 1024];
            if SetupDiGetDeviceRegistryPropertyW(set, &dev, SPDRP_HARDWAREID, None, Some(&mut buf), None).is_err() {
                continue;
            }
            let ids = wide_to_string(&buf);
            let Ok(key) = SetupDiOpenDevRegKey(set, &dev, DICS_FLAG_GLOBAL.0, 0, DIREG_DEV, KEY_READ.0) else {
                continue;
            };
            let mut name = [0u8; 64];
            let mut len = name.len() as u32;
            let read = RegQueryValueExW(key, w!("PortName"), None, None, Some(name.as_mut_ptr()), Some(&mut len));
            let _ = RegCloseKey(key);
            if read.is_ok() {
                let port = wide_to_string(&name[..len as usize]);
                if port.starts_with("COM") {
                    out.push((ids, port));
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// UTF-16 bytes from the registry (one or more strings, each ending in 0) as text, the strings
/// joined by 0 characters.
fn wide_to_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

/// An open serial port. Reads return what has arrived within 50 ms (possibly nothing), writes
/// give up after 2 seconds if the board stops taking data.
pub struct Port(File);

impl Port {
    pub fn open(name: &str) -> io::Result<Port> {
        let file = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\{name}"))?;
        let handle = HANDLE(file.as_raw_handle());
        let timeouts = COMMTIMEOUTS {
            // Return at once with what is there, or wait up to 50 ms for the first byte.
            ReadIntervalTimeout: u32::MAX,
            ReadTotalTimeoutMultiplier: u32::MAX,
            ReadTotalTimeoutConstant: 50,
            WriteTotalTimeoutMultiplier: 0,
            WriteTotalTimeoutConstant: 2000,
        };
        unsafe {
            SetCommTimeouts(handle, &timeouts).map_err(io::Error::other)?;
            // RTS resets the ESP32-S3 through its USB port (that is how the flasher restarts it),
            // so it stays off. DTR on tells the board someone is listening.
            EscapeCommFunction(handle, CLRRTS).map_err(io::Error::other)?;
            EscapeCommFunction(handle, SETDTR).map_err(io::Error::other)?;
            let _ = PurgeComm(handle, PURGE_RXCLEAR);
        }
        Ok(Port(file))
    }
}

impl Read for Port {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Port {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.0.write(buf)? {
            // The write timed out: the board isn't reading any more.
            0 if !buf.is_empty() => Err(io::Error::new(io::ErrorKind::TimedOut, "the display stopped reading")),
            n => Ok(n),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espressif_ports_only() {
        assert!(is_board("USB\\VID_303A&PID_1001&REV_0101&MI_00\0USB\\VID_303A&PID_1001&MI_00\0"));
        assert!(is_board("usb\\vid_303a&pid_4001"));
        assert!(!is_board("USB\\VID_10C4&PID_EA60\0"), "a CP210x adapter is not the display");
        assert!(!is_board("ACPI\\PNP0501"));
        assert!(!is_board("USB\\VID_1303A&PID_0001"));
    }

    #[test]
    fn registry_strings() {
        let bytes: Vec<u8> = "COM7\0".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(wide_to_string(&bytes), "COM7");
    }

    /// Lists every serial port and the displays among them
    /// (`cargo test list_ports -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn list_ports() {
        println!("all: {:?}", all_ports());
        println!("displays: {:?}", board_ports());
    }
}
