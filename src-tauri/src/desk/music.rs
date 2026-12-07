//! What is playing on the PC, from Windows' media controls (Spotify, browsers and most players
//! report to them), including the album cover in black and white for the display.

use desk_render::cover;
use desk_render::frame::Bitmap;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

/// Size of the cover on the display.
pub const COVER_SIZE: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds into the song and its length (0 when the player doesn't say).
    pub position: u32,
    pub length: u32,
}

/// Call once on a thread before `now_playing` (also starts COM for the cover decoding).
pub fn init_thread() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

/// The current media session, if any player has one (paused counts; stopped does not), and its
/// media properties (for the cover).
pub fn now_playing() -> Option<(NowPlaying, Properties)> {
    let manager = Manager::RequestAsync().ok()?.join().ok()?;
    let session = manager.GetCurrentSession().ok()?;
    let status = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
    let playing = match status {
        Status::Playing => true,
        Status::Paused => false,
        _ => return None,
    };
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = props.Title().ok()?.to_string();
    if title.is_empty() {
        return None;
    }
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    // TimeSpan counts 100-nanosecond ticks.
    let (mut position, mut length) = (0, 0);
    if let Ok(t) = session.GetTimelineProperties() {
        position = (t.Position().map(|p| p.Duration).unwrap_or(0) / 10_000_000).max(0) as u32;
        length = (t.EndTime().map(|p| p.Duration).unwrap_or(0) / 10_000_000).max(0) as u32;
    }
    Some((NowPlaying { title, artist, playing, position, length }, props))
}

/// The song's cover as the display shows it, if the player provides one.
pub fn cover(props: &Properties) -> Option<Bitmap> {
    let bytes = thumbnail_bytes(props)?;
    let (w, h, gray) = decode_gray(&bytes)?;
    Some(cover::dither(&cover::square_gray(&gray, w, h, COVER_SIZE), COVER_SIZE))
}

fn thumbnail_bytes(props: &Properties) -> Option<Vec<u8>> {
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 16 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

/// Any picture Windows can read (JPEG, PNG, …) as grey, one byte per pixel.
fn decode_gray(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter.Initialize(&frame, &GUID_WICPixelFormat8bppGray, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        converter.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return None;
        }
        let mut gray = vec![0u8; (w * h) as usize];
        converter.CopyPixels(std::ptr::null(), w, &mut gray).ok()?;
        Some((w as usize, h as usize, gray))
    }
}
