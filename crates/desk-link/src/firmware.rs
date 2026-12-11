//! The firmware images the app hands to the board (`ToBoard::UpdateBegin` and the parts after it):
//! ESP-IDF app images as `espflash save-image` writes them.

use alloc::string::String;

/// Marks the app description that starts the image's first segment.
const APP_DESC_MAGIC: u32 = 0xABCD_5432;

/// The version written into an app image (its `esp_app_desc_t`), e.g. "0.2.0".
pub fn version(image: &[u8]) -> Option<String> {
    // Image header (24 bytes, magic 0xE9), the first segment's header (8), then the app
    // description: magic, secure version, two reserved words, the version (32 bytes, zero-padded).
    if image.first() != Some(&0xE9) || image.len() < 80 {
        return None;
    }
    let magic = u32::from_le_bytes(image[32..36].try_into().ok()?);
    if magic != APP_DESC_MAGIC {
        return None;
    }
    let raw = &image[48..80];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    core::str::from_utf8(&raw[..end]).ok().map(String::from)
}

/// The SHA-256 the board checks the whole image against.
pub fn sha256(image: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(image).into()
}

/// Whether version `a` ("major.minor.patch") is newer than `b`. Anything unreadable is never newer.
pub fn newer(a: &str, b: &str) -> bool {
    match (parts(a), parts(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn parts(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().split('.').map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn image(version: &str) -> alloc::vec::Vec<u8> {
        let mut img = vec![0u8; 256];
        img[0] = 0xE9;
        img[32..36].copy_from_slice(&APP_DESC_MAGIC.to_le_bytes());
        img[48..48 + version.len()].copy_from_slice(version.as_bytes());
        img
    }

    #[test]
    fn reads_the_version_of_an_image() {
        assert_eq!(version(&image("0.2.0")).as_deref(), Some("0.2.0"));
        let mut bad = image("0.2.0");
        bad[0] = 0;
        assert_eq!(version(&bad), None, "not an app image");
        bad = image("0.2.0");
        bad[33] ^= 1;
        assert_eq!(version(&bad), None, "no app description");
        assert_eq!(version(&[0xE9; 10]), None, "too short");
    }

    #[test]
    fn compares_versions() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.3"), "numbers, not text");
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
        assert!(!newer("garbage", "0.1.0"));
        assert!(!newer("0.2.0", "garbage"), "an unreadable board version gets no update");
    }
}
