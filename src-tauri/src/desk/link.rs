//! One conversation with a Sovereign Gate over a byte stream (its USB serial port now, Wi-Fi
//! later): the greeting, the screen, settings, time and the progress sync. It only sees bytes
//! and plain data, never the app, so the tests can talk to a pretend board.
//!
//! - **Screen:** the PC draws every screen while it is connected and sends only what changed
//!   (the rows between the first and the last changed one, or the whole screen). The next screen
//!   waits for the board's answer to the last one, so nothing piles up.
//! - **Settings and time** go when they changed, the time also once an hour.
//! - **Progress:** first the board's copy of the profile comes over and the app merges it (words
//!   from other PCs), then the board gets only what it lacks, in pieces if it is a lot.
//! - **A board that restarts** (it greets again on its own) gets everything again.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use desk_link::{BoardInfo, BoardSettings, FRAME_BYTES, FromBoard, Packet, Press, ProfileInfo, ROW_BYTES, Reader, Sender, ToBoard, Zone};
use progress::Progress;

/// How long the board may take to answer the greeting.
pub const HELLO_WAIT: Duration = Duration::from_secs(3);
/// How long a request (Wi-Fi, reset, the board's progress) may take.
const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// The board's copy is fetched again this often, for the words other PCs of the same profile
/// wrote meanwhile (until 2026-12-22 only once per link, so a PC that linked first never saw them).
const PULL_EVERY: Duration = Duration::from_secs(30);
/// A screen without an answer for this long is sent again in full.
const FRAME_WAIT: Duration = Duration::from_secs(2);
/// The time is sent again after this long.
const TIME_EVERY: Duration = Duration::from_secs(60 * 60);
/// Progress pieces stay well below `desk_link::MAX_PACKET`.
const PROGRESS_PIECE: usize = 12 * 1024;

/// Something the board said that the app acts on.
#[derive(Debug, PartialEq)]
pub enum Event {
    Key(Press),
    /// The BOOT button: short opens the spellbook, long starts a ritual.
    Boot(Press),
    Climate { centi_celsius: i16, permille_humidity: u16 },
    /// The board's copy of a profile: merge it into the app's.
    Progress { profile: String, progress: Box<Progress> },
    /// The board greeted again (it restarted, or Wi-Fi or battery changed).
    Info(BoardInfo),
    /// The board's battery charges (or stopped).
    Charging(bool),
    /// The board refused something it was sent (an older firmware may not know it yet).
    Refused(String),
    Log(String),
    /// The profiles the board keeps (after [`Link::ask_profiles`]).
    Profiles(Vec<ProfileInfo>),
}

pub struct Link<P> {
    port: P,
    reader: Reader,
    sender: Sender,
    events: VecDeque<Event>,
    pub info: BoardInfo,
    /// The screen as the board has it (as far as the PC knows), and the screen packet that has
    /// no answer yet.
    screen: Option<Vec<u8>>,
    frame_pending: Option<(u16, Instant)>,
    settings: Option<BoardSettings>,
    idle: Option<desk_link::Idle>,
    time_sent: Option<Instant>,
    /// The profile being synced and the board's copy of it, as far as the PC knows.
    synced: Option<(String, Progress)>,
    /// The board was asked for this profile's copy (packet, when).
    asked: Option<(String, u16, Instant)>,
    /// When the board's copy was last fetched (the first time, or since).
    pulled: Option<Instant>,
    /// Answers to requests: (packet, refusal if refused).
    answers: Vec<(u16, Result<(), String>)>,
    screenshot: Option<Vec<u8>>,
    /// The Wi-Fi link's secret, once the board sent it (`fetch_secret`).
    secret: Option<[u8; 32]>,
    /// The board was asked for its profiles (asked again after it greets anew).
    profiles_asked: bool,
}

impl<P: Read + Write> Link<P> {
    /// Greets the board and waits for its answer.
    pub fn open(port: P, app_version: &str, wait: Duration) -> io::Result<Link<P>> {
        let mut link = Link {
            port,
            reader: Reader::new(),
            sender: Sender::default(),
            events: VecDeque::new(),
            info: BoardInfo { board_id: 0, firmware_version: String::new(), protocol: 0, online: false, paired: false, battery_percent: None },
            screen: None,
            frame_pending: None,
            settings: None,
            idle: None,
            time_sent: None,
            synced: None,
            asked: None,
            pulled: None,
            answers: Vec::new(),
            screenshot: None,
            secret: None,
            profiles_asked: false,
        };
        link.send(&ToBoard::Hello { app_version: app_version.into() })?;
        let until = Instant::now() + wait;
        while Instant::now() < until {
            link.read()?;
            if link.info.protocol != 0 {
                // The greeting is the board's answer, not news.
                link.events.retain(|e| !matches!(e, Event::Info(_)));
                return Ok(link);
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "the display didn't answer"))
    }

    /// Reads what the board sent and returns what the app should act on.
    pub fn poll(&mut self) -> io::Result<Vec<Event>> {
        self.read()?;
        Ok(self.events.drain(..).collect())
    }

    /// Shows a screen (packed as desk-render's `Frame::packed`): sends what changed since the
    /// last one, once the board has answered that. Returns whether anything was sent.
    pub fn show(&mut self, frame: &[u8]) -> io::Result<bool> {
        if let Some((_, at)) = self.frame_pending {
            if at.elapsed() < FRAME_WAIT {
                return Ok(false);
            }
            // No answer: the board may have missed it, so the next one goes in full.
            self.frame_pending = None;
            self.screen = None;
        }
        let Some(message) = frame_message(self.screen.as_deref(), frame) else {
            return Ok(false);
        };
        let seq = self.send(&message)?;
        self.frame_pending = Some((seq, Instant::now()));
        self.screen = Some(frame.to_vec());
        Ok(true)
    }

    /// Sends the settings if they changed (whether the board takes them or not).
    pub fn set_settings(&mut self, settings: &BoardSettings) -> io::Result<()> {
        if self.settings.as_ref() != Some(settings) {
            self.send(&ToBoard::Settings(settings.clone()))?;
            self.settings = Some(settings.clone());
        }
        Ok(())
    }

    /// Sends the idle screen if it changed. Older firmware skips the message.
    pub fn set_idle(&mut self, idle: desk_link::Idle) -> io::Result<()> {
        if self.idle != Some(idle) {
            self.send(&ToBoard::IdleScreen(idle))?;
            self.idle = Some(idle);
        }
        Ok(())
    }

    /// Whether the board should get the time again.
    pub fn time_due(&self) -> bool {
        self.time_sent.is_none_or(|t| t.elapsed() >= TIME_EVERY)
    }

    pub fn set_time(&mut self, unix_ms: u64, zone: Zone) -> io::Result<()> {
        self.send(&ToBoard::Time { unix_ms, zone })?;
        self.time_sent = Some(Instant::now());
        Ok(())
    }

    /// Keeps the board's copy of the profile up to date: asks for it first (it arrives as
    /// [`Event::Progress`] for the app to merge), afterwards sends only what it lacks.
    pub fn sync_progress(&mut self, profile: &str, current: &Progress) -> io::Result<()> {
        if let Some((_, board)) = self.synced.as_mut().filter(|(name, _)| name == profile) {
            if let Some(delta) = current.changed_since(board) {
                board.merge(&delta);
                for piece in pieces(delta) {
                    self.send(&ToBoard::Progress { profile: profile.into(), progress: Box::new(piece) })?;
                }
            }
            // Now and then the board's copy again: other PCs' words arrive as Event::Progress.
            if self.pulled.is_none_or(|t| t.elapsed() >= PULL_EVERY) {
                self.pulled = Some(Instant::now());
                self.send(&ToBoard::GetProgress { profile: profile.into() })?;
            }
            return Ok(());
        }
        match &self.asked {
            Some((name, _, at)) if name == profile && at.elapsed() < ANSWER_WAIT => {}
            // No answer in time: as if the board had nothing.
            Some((name, _, _)) if name == profile => {
                self.asked = None;
                self.synced = Some((profile.into(), Progress::default()));
            }
            _ => {
                let seq = self.send(&ToBoard::GetProgress { profile: profile.into() })?;
                self.asked = Some((profile.into(), seq, Instant::now()));
                self.pulled = Some(Instant::now());
            }
        }
        Ok(())
    }

    /// Tells the board that someone types at this PC: with several PCs linked over Wi-Fi, it shows
    /// the one typed at last. No answer is waited for.
    pub fn typing(&mut self) -> io::Result<()> {
        self.send(&ToBoard::Typing).map(|_| ())
    }

    /// Asks the board which profiles it keeps, once per greeting; or again with `again` (after
    /// a reset). The answer comes as [`Event::Profiles`]; older firmware skips the question, so
    /// nothing waits for it.
    pub fn ask_profiles(&mut self, again: bool) -> io::Result<()> {
        if !self.profiles_asked || again {
            self.send(&ToBoard::GetProfiles)?;
            self.profiles_asked = true;
        }
        Ok(())
    }

    /// Sends something the board must confirm (Wi-Fi, reset) and waits for its answer: the
    /// refusal's reason if it refused.
    pub fn request(&mut self, message: &ToBoard) -> io::Result<Result<(), String>> {
        let seq = self.send(message)?;
        let until = Instant::now() + ANSWER_WAIT;
        while Instant::now() < until {
            self.read()?;
            if let Some(i) = self.answers.iter().position(|(s, _)| *s == seq) {
                return Ok(self.answers.swap_remove(i).1);
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "the display didn't answer"))
    }

    /// Asks the board for its Wi-Fi secret (over USB): None if it isn't paired.
    pub fn fetch_secret(&mut self) -> io::Result<Option<[u8; 32]>> {
        self.secret = None;
        let seq = self.send(&ToBoard::GetSecret)?;
        let until = Instant::now() + ANSWER_WAIT;
        while Instant::now() < until {
            self.read()?;
            if let Some(secret) = self.secret.take() {
                return Ok(Some(secret));
            }
            if let Some(i) = self.answers.iter().position(|(s, _)| *s == seq) {
                let _refused = self.answers.swap_remove(i);
                return Ok(None);
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "the display didn't answer"))
    }

    /// Sends a new firmware in parts and has the board switch to it (it restarts afterwards).
    /// `progress` hears 0..=1. The board's refusal, if it refuses.
    pub fn update_firmware(&mut self, image: &[u8], mut progress: impl FnMut(f32)) -> io::Result<Result<(), String>> {
        /// Parts of 4 KB: one flash sector each, so the board never waits long on one.
        const PART: usize = 4096;
        let begin = ToBoard::UpdateBegin { size: image.len() as u32, sha256: desk_link::firmware::sha256(image) };
        if let Err(e) = self.request(&begin)? {
            return Ok(Err(e));
        }
        for (i, part) in image.chunks(PART).enumerate() {
            let offset = (i * PART) as u32;
            if let Err(e) = self.request(&ToBoard::UpdateChunk { offset, bytes: part.to_vec() })? {
                return Ok(Err(e));
            }
            progress((offset as usize + part.len()) as f32 / image.len() as f32);
        }
        self.request(&ToBoard::UpdateFinish)
    }

    /// Tells the board the app is still there (no answer is waited for).
    pub fn ping(&mut self) -> io::Result<()> {
        self.send(&ToBoard::Ping).map(|_| ())
    }

    /// What the board shows now, as it says (for checks without looking at it).
    #[allow(dead_code)] // for the developer checks once the boards are here
    pub fn screenshot(&mut self) -> io::Result<Option<Vec<u8>>> {
        self.screenshot = None;
        self.send(&ToBoard::Screenshot)?;
        let until = Instant::now() + ANSWER_WAIT;
        while Instant::now() < until && self.screenshot.is_none() {
            self.read()?;
        }
        Ok(self.screenshot.take())
    }

    fn send(&mut self, message: &ToBoard) -> io::Result<u16> {
        let (seq, bytes) = self.sender.encode(message);
        self.port.write_all(&bytes)?;
        self.port.flush()?;
        Ok(seq)
    }

    fn read(&mut self) -> io::Result<()> {
        let mut buf = [0u8; 4096];
        let n = self.port.read(&mut buf)?;
        let mut packets = Vec::new();
        self.reader.push::<FromBoard>(&buf[..n], |p| packets.push(p));
        for p in packets {
            match p {
                Ok(packet) => self.handle(packet),
                Err(desk_link::Error::Version(v)) => return Err(io::Error::other(format!("the display speaks protocol {v}, the app {}", desk_link::PROTOCOL))),
                // A damaged or unknown packet is skipped; whatever it was is sent again later.
                Err(e) => self.events.push_back(Event::Log(format!("skipped a packet: {e:?}"))),
            }
        }
        Ok(())
    }

    fn handle(&mut self, packet: Packet<FromBoard>) {
        match packet.message {
            FromBoard::Hello(info) => {
                if self.info.protocol != 0 {
                    // Greeted again on its own: it may have restarted and lost what it had.
                    self.screen = None;
                    self.frame_pending = None;
                    self.settings = None;
                    self.idle = None;
                    self.time_sent = None;
                    self.synced = None;
                    self.asked = None;
                    self.pulled = None;
                    self.profiles_asked = false;
                }
                self.info = info.clone();
                self.events.push_back(Event::Info(info));
            }
            FromBoard::Ack { seq } => {
                if self.frame_pending.is_some_and(|(s, _)| s == seq) {
                    self.frame_pending = None;
                }
                self.answers.push((seq, Ok(())));
            }
            FromBoard::Refused { seq, reason } => {
                if self.frame_pending.is_some_and(|(s, _)| s == seq) {
                    self.frame_pending = None;
                    self.screen = None;
                }
                if let Some((profile, _, _)) = self.asked.take_if(|(_, s, _)| *s == seq) {
                    self.synced = Some((profile, Progress::default()));
                }
                self.events.push_back(Event::Refused(reason.clone()));
                self.answers.push((seq, Err(reason)));
            }
            FromBoard::Progress { profile, progress } => {
                if self.asked.as_ref().is_some_and(|(name, _, _)| *name == profile) {
                    self.asked = None;
                    self.synced = Some((profile.clone(), (*progress).clone()));
                } else if let Some((_, board)) = self.synced.as_mut().filter(|(name, _)| *name == profile) {
                    // A later fetch (or a further piece): the board has all of it.
                    board.merge(&progress);
                }
                self.events.push_back(Event::Progress { profile, progress });
            }
            FromBoard::Key(press) => self.events.push_back(Event::Key(press)),
            FromBoard::Boot(press) => self.events.push_back(Event::Boot(press)),
            FromBoard::Climate { centi_celsius, permille_humidity } => self.events.push_back(Event::Climate { centi_celsius, permille_humidity }),
            FromBoard::Screenshot(bits) => self.screenshot = Some(bits),
            FromBoard::Secret(secret) => self.secret = Some(secret),
            FromBoard::Battery { percent, charging } => {
                self.info.battery_percent = percent;
                self.events.push_back(Event::Info(self.info.clone()));
                self.events.push_back(Event::Charging(charging));
            }
            FromBoard::Log(line) => self.events.push_back(Event::Log(line)),
            FromBoard::Profiles(list) => self.events.push_back(Event::Profiles(list)),
        }
        // Answers nobody asked for (screens, settings) are not kept.
        if self.answers.len() > 32 {
            self.answers.drain(..16);
        }
    }
}

/// What to send to turn the board's screen `old` into `new`: nothing if they are the same, the
/// changed rows if those are less than half of it, otherwise the whole screen.
fn frame_message(old: Option<&[u8]>, new: &[u8]) -> Option<ToBoard> {
    debug_assert_eq!(new.len(), FRAME_BYTES);
    let Some(old) = old.filter(|o| o.len() == new.len()) else {
        return Some(ToBoard::Frame(new.to_vec()));
    };
    let differs = |row: &usize| old[row * ROW_BYTES..(row + 1) * ROW_BYTES] != new[row * ROW_BYTES..(row + 1) * ROW_BYTES];
    let rows = FRAME_BYTES / ROW_BYTES;
    let first = (0..rows).find(differs)?;
    let last = (0..rows).rev().find(differs)?;
    let bits = &new[first * ROW_BYTES..(last + 1) * ROW_BYTES];
    if bits.len() * 2 > FRAME_BYTES {
        Some(ToBoard::Frame(new.to_vec()))
    } else {
        Some(ToBoard::Rows { top: first as u16, bits: bits.to_vec() })
    }
}

/// Splits a progress copy into pieces that each fit a packet (each merges on its own).
fn pieces(progress: Progress) -> Vec<Progress> {
    let size = |p: &Progress| desk_link::encode(0, &ToBoard::Progress { profile: String::new(), progress: Box::new(p.clone()) }).len();
    progress.into_pieces(|p| size(p) <= PROGRESS_PIECE)
}

#[cfg(test)]
mod tests;
