//! What the Sovereign Gate fetches by itself once it is on Wi-Fi (SOVEREIGN_GATE.md 6): the pieces
//! that need no network to test, so they run on the PC.
//!
//! - [`Link`]: an https link split into host and path (`http://` and `webcal://` are read as
//!   `https://`, as in the app: downloads always go over HTTPS);
//! - [`request`] / [`parse`]: a plain HTTP/1.1 GET and its answer (length or chunked body, gzip unpacked);
//! - [`weather`]: the Open-Meteo link for a place and its answer.

#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub mod weather;

/// An https link: host and path (with the query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub host: String,
    pub path: String,
}

impl Link {
    pub fn parse(url: &str) -> Option<Link> {
        let url = url.trim();
        let rest = ["https://", "http://", "webcal://"].iter().find_map(|p| strip_prefix_ignore_case(url, p))?;
        let (host, path) = match rest.find(['/', '?']) {
            Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], &rest[i..]),
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let path = if path.starts_with('?') { format!("/{path}") } else { path.to_string() };
        // A port or user info is not supported (none of the calendar or weather services uses one).
        if host.is_empty() || host.contains(['@', ':']) {
            return None;
        }
        Some(Link { host: host.to_ascii_lowercase(), path })
    }
}

fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

/// The GET request for a link. The connection closes after the answer.
pub fn request(link: &Link) -> Vec<u8> {
    format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: SovereignGate/1\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        link.path, link.host
    )
    .into_bytes()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Where a redirect points.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// More bytes are needed.
    Incomplete,
    Done(Response),
    Bad(&'static str),
}

/// Reads an answer from what arrived so far. `closed`: the server closed the connection (then a
/// body without length ends there).
pub fn parse(raw: &[u8], closed: bool) -> Parsed {
    let head = match Head::read(raw) {
        Ok(Some(head)) => head,
        Ok(None) => return if closed { Parsed::Bad("no header") } else { Parsed::Incomplete },
        Err(e) => return Parsed::Bad(e),
    };
    let Head { status, length, chunked, location, gzipped, body_at } = head;
    let body = &raw[body_at..];
    let body = if chunked {
        match dechunk(body) {
            Some(Ok(b)) => b,
            Some(Err(e)) => return Parsed::Bad(e),
            None if closed => return Parsed::Bad("cut off"),
            None => return Parsed::Incomplete,
        }
    } else if let Some(n) = length {
        if body.len() < n {
            return if closed { Parsed::Bad("cut off") } else { Parsed::Incomplete };
        }
        body[..n].to_vec()
    } else if closed || status == 204 || status == 304 || (300..400).contains(&status) {
        body.to_vec()
    } else {
        return Parsed::Incomplete;
    };
    let body = if gzipped {
        match gunzip(&body) {
            Ok(b) => b,
            Err(e) => return Parsed::Bad(e),
        }
    } else {
        body
    };
    Parsed::Done(Response { status, location, body })
}

/// The header of an answer.
struct Head {
    status: u16,
    length: Option<usize>,
    chunked: bool,
    location: Option<String>,
    gzipped: bool,
    /// Where the body starts in the raw answer.
    body_at: usize,
}

impl Head {
    /// The header, or None while it hasn't fully arrived.
    fn read(raw: &[u8]) -> Result<Option<Head>, &'static str> {
        let Some(head_end) = find(raw, b"\r\n\r\n") else { return Ok(None) };
        let head = core::str::from_utf8(&raw[..head_end]).map_err(|_| "header not text")?;
        let mut lines = head.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let mut parts = status_line.split(' ');
        if !parts.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
            return Err("not HTTP/1.x");
        }
        let status = parts.next().and_then(|s| s.parse::<u16>().ok()).ok_or("no status")?;
        let (mut length, mut chunked, mut location, mut gzipped) = (None, false, None, false);
        for line in lines {
            let Some((name, value)) = line.split_once(':') else { continue };
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                length = value.parse::<usize>().ok();
            } else if name.eq_ignore_ascii_case("transfer-encoding") {
                chunked = value.to_ascii_lowercase().contains("chunked");
            } else if name.eq_ignore_ascii_case("content-encoding") {
                gzipped = value.to_ascii_lowercase().contains("gzip");
            } else if name.eq_ignore_ascii_case("location") {
                location = Some(value.to_string());
            }
        }
        Ok(Some(Head { status, length, chunked, location, gzipped, body_at: head_end + 4 }))
    }
}

/// Whether the answer may have fully arrived, checked cheaply (only the header and the last
/// bytes), so a download calls [`parse`] once at the end instead of after every piece. A body
/// without length and a chunked body that ends with trailers only end when the server closes.
pub fn may_be_whole(raw: &[u8]) -> bool {
    match Head::read(raw) {
        Ok(None) => false,
        // parse says what is wrong.
        Err(_) => true,
        Ok(Some(head)) => {
            let body = &raw[head.body_at..];
            if head.chunked {
                body == b"0\r\n\r\n" || body.ends_with(b"\r\n0\r\n\r\n")
            } else if let Some(n) = head.length {
                body.len() >= n
            } else {
                head.status == 204 || head.status == 304 || (300..400).contains(&head.status)
            }
        }
    }
}

/// The most an unpacked answer may grow to.
pub const MAX_UNPACKED: usize = 4 * 1024 * 1024;

/// A gzip body (RFC 1952) unpacked: the header skipped, the deflate data inflated, the length checked.
pub fn gunzip(b: &[u8]) -> Result<Vec<u8>, &'static str> {
    if b.len() < 18 || b[0] != 0x1f || b[1] != 0x8b || b[2] != 8 {
        return Err("not gzip");
    }
    let flags = b[3];
    let mut at = 10;
    if flags & 0x04 != 0 {
        let extra = *b.get(at).ok_or("gzip cut off")? as usize | (*b.get(at + 1).ok_or("gzip cut off")? as usize) << 8;
        at += 2 + extra;
    }
    for flag in [0x08, 0x10] {
        if flags & flag != 0 {
            at += b.get(at..).ok_or("gzip cut off")?.iter().position(|&c| c == 0).ok_or("gzip cut off")? + 1;
        }
    }
    if flags & 0x02 != 0 {
        at += 2;
    }
    let data = b.get(at..b.len() - 8).ok_or("gzip cut off")?;
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_UNPACKED).map_err(|_| "gzip broken or too big")?;
    let size = u32::from_le_bytes([b[b.len() - 4], b[b.len() - 3], b[b.len() - 2], b[b.len() - 1]]);
    if size != out.len() as u32 {
        return Err("gzip length wrong");
    }
    Ok(out)
}

/// A chunked body: None until the last chunk arrived.
fn dechunk(mut b: &[u8]) -> Option<Result<Vec<u8>, &'static str>> {
    let mut out = Vec::new();
    loop {
        let line_end = find(b, b"\r\n")?;
        let Ok(size_text) = core::str::from_utf8(&b[..line_end]) else { return Some(Err("bad chunk size")) };
        let size_text = size_text.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_text, 16) else { return Some(Err("bad chunk size")) };
        b = &b[line_end + 2..];
        if size == 0 {
            return Some(Ok(out));
        }
        // A huge size would overflow on the 32-bit board below.
        if size > MAX_UNPACKED - out.len() {
            return Some(Err("too big"));
        }
        if b.len() < size + 2 {
            return None;
        }
        out.extend_from_slice(&b[..size]);
        b = &b[size + 2..];
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests;
