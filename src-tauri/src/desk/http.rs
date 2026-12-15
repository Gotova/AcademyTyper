//! Plain HTTPS downloads through Windows' own WinHTTP (system certificates and proxy
//! settings, no extra libraries).

use std::ffi::c_void;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, PWSTR, w};

/// Largest download accepted (calendar files can be big, but not this big).
const MAX_BYTES: usize = 8 * 1024 * 1024;

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn check(h: *mut c_void, what: &str) -> Result<Handle, String> {
    if h.is_null() { Err(format!("{what} failed: {}", windows::core::Error::from_thread())) } else { Ok(Handle(h)) }
}

/// Downloads a URL. Always over HTTPS: webcal:// and http:// links are read as https://, so a
/// private calendar link never goes over the network unencrypted. Blocking: call it off the main
/// thread.
pub fn get(url: &str) -> Result<Vec<u8>, String> {
    let url = secure(url).ok_or("only https, http and webcal links are supported")?;
    let wide: Vec<u16> = url.encode_utf16().collect();
    let mut host = vec![0u16; 512];
    let mut path = vec![0u16; 8192];
    let mut extra = vec![0u16; 8192];
    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host.as_mut_ptr()),
        dwHostNameLength: host.len() as u32,
        lpszUrlPath: PWSTR(path.as_mut_ptr()),
        dwUrlPathLength: path.len() as u32,
        lpszExtraInfo: PWSTR(extra.as_mut_ptr()),
        dwExtraInfoLength: extra.len() as u32,
        ..Default::default()
    };
    unsafe {
        WinHttpCrackUrl(&wide, 0, &mut parts).map_err(|e| format!("not a valid link: {e}"))?;
        let host_name = PCWSTR(host.as_ptr());
        let mut object: Vec<u16> = path[..parts.dwUrlPathLength as usize].to_vec();
        object.extend_from_slice(&extra[..parts.dwExtraInfoLength as usize]);
        object.push(0);

        let session = check(WinHttpOpen(w!("AcademyTyper"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0), "WinHttpOpen")?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000).map_err(|e| format!("timeouts: {e}"))?;
        // Unpack gzip answers: iCloud sends calendars gzipped even to clients that don't ask. Only
        // gzip is offered: Open-Meteo answers "deflate" with zlib data when that is offered too, and
        // WinHTTP aborts reading it (0x80004004, 2026-12-15).
        let unpack = WINHTTP_DECOMPRESSION_FLAG_GZIP.to_ne_bytes();
        WinHttpSetOption(Some(session.0 as *const c_void), WINHTTP_OPTION_DECOMPRESSION, Some(&unpack)).map_err(|e| format!("decompression: {e}"))?;
        let connect = check(WinHttpConnect(session.0, host_name, parts.nPort, 0), "connect")?;
        if parts.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err("only https links are supported".into());
        }
        let flags = WINHTTP_FLAG_SECURE;
        let request = check(
            WinHttpOpenRequest(connect.0, w!("GET"), PCWSTR(object.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags),
            "request",
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| format!("could not reach the server: {e}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| format!("no answer: {e}"))?;

        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("status: {e}"))?;
        if status != 200 {
            return Err(format!("the server answered {status}"));
        }

        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut available).map_err(|e| format!("reading: {e}"))?;
            if available == 0 {
                break;
            }
            let start = body.len();
            body.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(request.0, body[start..].as_mut_ptr() as *mut c_void, available, &mut read).map_err(|e| format!("reading: {e}"))?;
            body.truncate(start + read as usize);
            if body.len() > MAX_BYTES {
                return Err("the file is too big".into());
            }
        }
        Ok(body)
    }
}

/// The link with an https:// scheme (from https, http or webcal, any case); None for anything else.
fn secure(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    ["https", "http", "webcal"].iter().any(|s| scheme.eq_ignore_ascii_case(s)).then(|| format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::secure;

    /// Needs the internet: `cargo test icloud -- --ignored`. iCloud answers gzipped whatever the client asks.
    #[test]
    #[ignore]
    fn icloud_calendars_arrive_unpacked() {
        let body = super::get("webcal://calendars.icloud.com/holidays/de_de.ics").unwrap();
        assert!(body.starts_with(b"BEGIN:VCALENDAR"), "{:?}", &body[..body.len().min(16)]);
    }

    #[test]
    fn links_always_go_over_https() {
        assert_eq!(secure(" webcal://a.example/cal.ics ").as_deref(), Some("https://a.example/cal.ics"));
        assert_eq!(secure("http://a.example/cal.ics").as_deref(), Some("https://a.example/cal.ics"));
        assert_eq!(secure("HTTPS://a.example/x?y=1").as_deref(), Some("https://a.example/x?y=1"));
        assert_eq!(secure("ftp://a.example/cal.ics"), None);
        assert_eq!(secure("file:///C:/cal.ics"), None);
        assert_eq!(secure("a.example/cal.ics"), None);
    }
}
