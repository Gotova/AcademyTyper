//! What the PC app and the board say to each other.
//!
//! The PC renders everything while it is connected; the board shows what it gets. On its own
//! (no PC) the board draws its idle screens from what it was sent last: settings, profiles and
//! progress, Wi-Fi, time zone.
//!
//! New messages go at the end of each enum, so older builds can still read the ones before (an
//! unknown one fails as [`crate::Error::Unreadable`] and is skipped). Changing or reordering a
//! message needs a new [`crate::PROTOCOL`].

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// One screen packed the way the display takes it (see desk-render's `Frame`): 1 bit per pixel,
/// rows top to bottom, leftmost pixel in the highest bit, 1 = ink.
pub const FRAME_BYTES: usize = 400 / 8 * 300;
pub const ROW_BYTES: usize = 400 / 8;

/// From the PC app to the board.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum ToBoard {
    /// First message after connecting. The board answers with [`FromBoard::Hello`].
    Hello { app_version: String },
    /// A whole screen ([`FRAME_BYTES`]).
    Frame(Vec<u8>),
    /// Rows `top..top + n` of the screen, when only part of it changed ([`ROW_BYTES`] per row).
    Rows { top: u16, bits: Vec<u8> },
    /// The time, to set the board's clock chip, and the PC's time zone.
    Time { unix_ms: u64, zone: Zone },
    /// What the idle screens need when the board is on its own.
    Settings(BoardSettings),
    /// The network to join. Sent over USB only, never over Wi-Fi.
    Wifi { ssid: String, password: String },
    /// A shared secret for the Wi-Fi link (USB only): Wi-Fi packets will be signed with it, so
    /// nobody else on the network can talk to the board.
    Pair { secret: [u8; 32] },
    /// A profile's progress. The board merges it into its copy (`Progress::merge`), so a copy
    /// holding only what changed since the last sync works as well as the whole thing.
    Progress { profile: String, progress: Box<progress::Progress> },
    /// Ask for the board's copy of a profile's progress ([`FromBoard::Progress`]).
    GetProgress { profile: String },
    /// Ask for what the board shows ([`FromBoard::Screenshot`]); for testing without looking.
    Screenshot,
    /// Forget Wi-Fi, pairing, calendars and profiles (settings → "Reset display").
    Reset,
    /// Are you there? Answered with [`FromBoard::Ack`].
    Ping,
    /// Ask for the Wi-Fi link's secret ([`FromBoard::Secret`]), so a PC can reach an already
    /// paired board over Wi-Fi too. USB only: whoever has the board at hand may have it.
    GetSecret,
    /// What the board shows when nobody types (and on its own, without a PC). A message of its own
    /// rather than a field of [`BoardSettings`], so older builds on either side still read Settings.
    IdleScreen(Idle),
    /// A new firmware is coming: `size` bytes (an ESP-IDF app image) with this SHA-256. The board
    /// gets its second program slot ready and shows the update screen; Refused if it can't.
    UpdateBegin { size: u32, sha256: [u8; 32] },
    /// The next part of the firmware, at `offset` (parts come in order, each answered).
    UpdateChunk { offset: u32, bytes: Vec<u8> },
    /// All parts sent: the board checks the SHA-256, switches to the new slot and restarts (it
    /// answers before restarting). Refused if the check fails; the old firmware stays.
    UpdateFinish,
    /// Which profiles the board keeps ([`FromBoard::Profiles`]), so a new PC can offer them in
    /// its setup instead of asking for a nickname. Older firmware skips it and never answers.
    GetProfiles,
    /// Forget a profile and its progress (settings → delete profile). Older firmware skips it and
    /// never answers.
    DeleteProfile(String),
    /// Someone types at this PC (sent every few seconds while they do): with several apps linked
    /// over Wi-Fi, the board shows the one typed at last. Older firmware skips it.
    Typing,
}

/// The screen shown when nobody types.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Idle {
    #[default]
    Clock,
    Calendar,
}

/// From the board to the PC app.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum FromBoard {
    /// Answer to [`ToBoard::Hello`], and sent unasked when the board starts.
    Hello(BoardInfo),
    /// The packet `seq` was handled.
    Ack { seq: u16 },
    /// The packet `seq` was refused.
    Refused { seq: u16, reason: String },
    /// The KEY button.
    Key(Press),
    /// What the screen shows ([`FRAME_BYTES`]).
    Screenshot(Vec<u8>),
    /// Room climate from the board's sensor.
    Climate { centi_celsius: i16, permille_humidity: u16 },
    /// The board's copy of a profile's progress.
    Progress { profile: String, progress: Box<progress::Progress> },
    /// A line from the board's log, for the developer tools.
    Log(String),
    /// The Wi-Fi link's secret (answer to [`ToBoard::GetSecret`], over USB only).
    Secret([u8; 32]),
    /// The battery level in percent and whether it charges, whenever either changes (None: the
    /// level can't be measured).
    Battery { percent: Option<u8>, charging: bool },
    /// The profiles the board keeps (answer to [`ToBoard::GetProfiles`]).
    Profiles(Vec<ProfileInfo>),
    /// The BOOT button (after start-up a free button). Last, so older apps skip it as an unknown packet.
    Boot(Press),
}

/// A profile on the board, as the setup on a new PC offers it ("Are you Alex? 12,345 words").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ProfileInfo {
    pub name: String,
    /// All words of the profile, every device together (`Progress::lifetime`).
    pub words: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BoardInfo {
    /// Random at the board's first start, kept until a reset. Lets the PC tell its boards apart
    /// and notice a new one (to open the setup window).
    pub board_id: u64,
    pub firmware_version: String,
    /// The protocol the board speaks (it may be newer than the app's).
    pub protocol: u8,
    /// Joined a Wi-Fi network.
    pub online: bool,
    /// Paired with a PC (has a Wi-Fi secret).
    pub paired: bool,
    /// Battery level, when a battery is fitted.
    pub battery_percent: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Short,
    Long,
}

/// A time zone as desk-render's `Zone` holds it: standard offset and an optional yearly
/// daylight-saving rule (kept separate so this crate doesn't need the renderer).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Zone {
    /// Minutes east of UTC in standard time.
    pub std: i32,
    pub dst: Option<Dst>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dst {
    pub offset: i32,
    pub start: Transition,
    pub end: Transition,
}

/// The `week`-th `weekday` (0 = Sunday) of `month` at `minute` past midnight; week 5 = last.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub month: u8,
    pub week: u8,
    pub weekday: u8,
    pub minute: u16,
}

/// What the board needs to draw its idle screens without the PC.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct BoardSettings {
    /// "de" or "en".
    pub language: String,
    pub nickname: String,
    /// "HH:MM": the character sleeps and the moon shows in between.
    pub night_from: String,
    pub night_to: String,
    pub show_goal_markers: bool,
    pub daily_goal: u32,
    /// Hour (0-23) at which a new writing day starts.
    pub day_rollover_hour: u8,
    pub place: Option<Place>,
    pub calendars: Vec<Calendar>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub latitude: f32,
    pub longitude: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Calendar {
    pub name: String,
    /// The private ICS link (https:// or webcal://).
    pub url: String,
}
