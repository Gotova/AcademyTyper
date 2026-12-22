//! The link against a pretend board: it reads the app's packets the way the firmware does,
//! keeps what a real board keeps (screen, settings, time, Wi-Fi, a progress copy per profile)
//! and answers at once. It can also act like today's firmware, which refuses what it doesn't
//! know yet.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Board {
    reader: Reader,
    sender: Sender,
    out: VecDeque<u8>,
    screen: Vec<u8>,
    settings: Option<BoardSettings>,
    time: Option<(u64, Zone)>,
    wifi: Option<(String, String)>,
    profiles: BTreeMap<String, Progress>,
    /// What the app sent, by kind, in order.
    got: Vec<&'static str>,
    /// Encoded size of each progress packet.
    progress_sizes: Vec<usize>,
    /// Kinds it refuses, as the first firmware does ("not supported yet").
    refuses: BTreeSet<&'static str>,
    /// Doesn't answer the greeting.
    silent: bool,
    /// Skips what it can't read without a word, as firmware older than the message does.
    skips: BTreeSet<&'static str>,
    app_version: String,
    /// The Wi-Fi link's secret, once paired.
    secret: Option<[u8; 32]>,
    /// A firmware update: (expected SHA-256, bytes so far), and the image once finished.
    update: Option<([u8; 32], Vec<u8>)>,
    firmware: Option<Vec<u8>>,
}

fn kind(m: &ToBoard) -> &'static str {
    match m {
        ToBoard::Hello { .. } => "hello",
        ToBoard::Frame(_) => "frame",
        ToBoard::Rows { .. } => "rows",
        ToBoard::Time { .. } => "time",
        ToBoard::Settings(_) => "settings",
        ToBoard::Wifi { .. } => "wifi",
        ToBoard::Pair { .. } => "pair",
        ToBoard::Progress { .. } => "progress",
        ToBoard::GetProgress { .. } => "get-progress",
        ToBoard::Screenshot => "screenshot",
        ToBoard::Reset => "reset",
        ToBoard::Ping => "ping",
        ToBoard::GetSecret => "get-secret",
        ToBoard::IdleScreen(_) => "idle",
        ToBoard::UpdateBegin { .. } => "update-begin",
        ToBoard::UpdateChunk { .. } => "update-part",
        ToBoard::UpdateFinish => "update-finish",
        ToBoard::GetProfiles => "get-profiles",
        ToBoard::DeleteProfile(_) => "delete-profile",
        ToBoard::Typing => "typing",
    }
}

impl Board {
    fn new() -> Self {
        Board { screen: vec![0; FRAME_BYTES], ..Default::default() }
    }

    fn info() -> BoardInfo {
        BoardInfo { board_id: 0x30AE_A4FF_0102, firmware_version: "0.1.0".into(), protocol: desk_link::PROTOCOL, online: false, paired: false, battery_percent: None }
    }

    fn say(&mut self, m: &FromBoard) {
        let (_, bytes) = self.sender.encode(m);
        self.out.extend(bytes);
    }

    fn handle(&mut self, seq: u16, m: ToBoard) {
        let k = kind(&m);
        self.got.push(k);
        if (k == "hello" && self.silent) || self.skips.contains(k) {
            return;
        }
        if self.refuses.contains(k) {
            return self.say(&FromBoard::Refused { seq, reason: "not supported yet".into() });
        }
        let answer = match m {
            ToBoard::Hello { app_version } => {
                self.app_version = app_version;
                FromBoard::Hello(Self::info())
            }
            ToBoard::Frame(bits) => {
                self.screen = bits;
                FromBoard::Ack { seq }
            }
            ToBoard::Rows { top, bits } => {
                let at = top as usize * ROW_BYTES;
                self.screen[at..at + bits.len()].copy_from_slice(&bits);
                FromBoard::Ack { seq }
            }
            ToBoard::Time { unix_ms, zone } => {
                self.time = Some((unix_ms, zone));
                FromBoard::Ack { seq }
            }
            ToBoard::Settings(s) => {
                self.settings = Some(s);
                FromBoard::Ack { seq }
            }
            ToBoard::Wifi { ssid, password } => {
                self.wifi = Some((ssid, password));
                FromBoard::Ack { seq }
            }
            ToBoard::Progress { profile, progress } => {
                self.progress_sizes.push(desk_link::encode(seq, &ToBoard::Progress { profile: profile.clone(), progress: progress.clone() }).len());
                self.profiles.entry(profile).or_default().merge(&progress);
                FromBoard::Ack { seq }
            }
            ToBoard::GetProgress { profile } => match self.profiles.get(&profile) {
                Some(p) => FromBoard::Progress { profile, progress: Box::new(p.clone()) },
                None => FromBoard::Refused { seq, reason: "no such profile".into() },
            },
            ToBoard::Screenshot => FromBoard::Screenshot(self.screen.clone()),
            ToBoard::Reset => {
                (self.settings, self.wifi) = (None, None);
                self.profiles.clear();
                FromBoard::Ack { seq }
            }
            ToBoard::Pair { secret } => {
                self.secret = Some(secret);
                FromBoard::Ack { seq }
            }
            ToBoard::GetSecret => match self.secret {
                Some(s) => FromBoard::Secret(s),
                None => FromBoard::Refused { seq, reason: "not paired".into() },
            },
            ToBoard::UpdateBegin { sha256, .. } => {
                self.update = Some((sha256, Vec::new()));
                FromBoard::Ack { seq }
            }
            ToBoard::UpdateChunk { offset, bytes } => match self.update.as_mut() {
                Some((_, got)) if got.len() == offset as usize => {
                    got.extend_from_slice(&bytes);
                    FromBoard::Ack { seq }
                }
                _ => FromBoard::Refused { seq, reason: "part out of order".into() },
            },
            ToBoard::UpdateFinish => match self.update.take() {
                Some((sha, got)) if desk_link::firmware::sha256(&got) == sha => {
                    self.firmware = Some(got);
                    FromBoard::Ack { seq }
                }
                _ => FromBoard::Refused { seq, reason: "checksum wrong".into() },
            },
            ToBoard::IdleScreen(_) | ToBoard::Ping => FromBoard::Ack { seq },
            ToBoard::GetProfiles => FromBoard::Profiles(self.profiles.iter().map(|(name, p)| ProfileInfo { name: name.clone(), words: p.lifetime() }).collect()),
            ToBoard::DeleteProfile(name) => {
                self.profiles.remove(&name);
                FromBoard::Ack { seq }
            }
            ToBoard::Typing => FromBoard::Ack { seq },
        };
        self.say(&answer);
    }

    /// The board restarts: it forgets the screen and greets on its own.
    fn restart(&mut self) {
        self.screen = vec![0; FRAME_BYTES];
        self.say(&FromBoard::Hello(Self::info()));
    }
}

/// The app's end of the cable, wired straight to the pretend board.
struct Cable<'a>(&'a mut Board);

impl Write for Cable<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut packets = Vec::new();
        self.0.reader.push::<ToBoard>(buf, |p| packets.push(p));
        for p in packets {
            let p = p.expect("the app sends good packets");
            self.0.handle(p.seq, p.message);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Cable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.0.out.len());
        for (slot, b) in buf.iter_mut().zip(self.0.out.drain(..n)) {
            *slot = b;
        }
        Ok(n)
    }
}

fn open(board: &mut Board) -> Link<Cable<'_>> {
    Link::open(Cable(board), "0.8.0", Duration::from_millis(200)).expect("greeting")
}

/// The pretend board behind the link (the link holds the only reference).
fn board<'a>(link: &'a mut Link<Cable<'_>>) -> &'a mut Board {
    link.port.0
}

fn screen_with(rows: &[(usize, u8)]) -> Vec<u8> {
    let mut s = vec![0u8; FRAME_BYTES];
    for &(row, v) in rows {
        s[row * ROW_BYTES..(row + 1) * ROW_BYTES].fill(v);
    }
    s
}

fn write(p: &mut Progress, device: &str, day: &str, words: u32) {
    let d = p.device(device);
    d.days.entry(day.into()).or_default().words += words;
    d.lifetime += words as u64;
}

#[test]
fn greeting() {
    let mut b = Board::new();
    let link = open(&mut b);
    assert_eq!(link.info.board_id, 0x30AE_A4FF_0102);
    assert_eq!(link.port.0.app_version, "0.8.0");
}

#[test]
fn a_silent_board_times_out() {
    let mut b = Board { silent: true, ..Board::new() };
    let err = Link::open(Cable(&mut b), "0.8.0", Duration::from_millis(50)).err().expect("no answer");
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn only_what_changed_goes_over() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    let first = screen_with(&[(10, 0xff), (200, 0x0f)]);
    assert!(link.show(&first).unwrap());
    assert!(!link.show(&first).unwrap(), "waits for the answer");
    link.poll().unwrap();
    assert!(!link.show(&first).unwrap(), "nothing changed");
    // The clock's minute: a few rows.
    let minute = screen_with(&[(10, 0xff), (200, 0x0f), (20, 0xaa), (24, 0x55)]);
    assert!(link.show(&minute).unwrap());
    link.poll().unwrap();
    assert_eq!(board(&mut link).got, ["hello", "frame", "rows"]);
    assert_eq!(board(&mut link).screen, minute);
    // A new screen altogether.
    let other = screen_with(&[(0, 0x11), (299, 0x22)]);
    link.show(&other).unwrap();
    link.poll().unwrap();
    assert_eq!(board(&mut link).got.last(), Some(&"frame"));
    assert_eq!(link.screenshot().unwrap(), Some(other));
}

#[test]
fn settings_go_when_they_change() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    let mut s = BoardSettings { language: "de".into(), nickname: "Alex".into(), daily_goal: 500, ..Default::default() };
    link.set_settings(&s).unwrap();
    link.set_settings(&s).unwrap();
    s.daily_goal = 600;
    link.set_settings(&s).unwrap();
    assert!(link.time_due());
    link.set_time(1_765_000_000_000, Zone { std: 60, dst: None }).unwrap();
    assert!(!link.time_due());
    link.poll().unwrap();
    let b = board(&mut link);
    assert_eq!(b.got, ["hello", "settings", "settings", "time"]);
    assert_eq!(b.settings.as_ref().map(|s| s.daily_goal), Some(600));
    assert_eq!(b.time.map(|t| t.1.std), Some(60));
}

#[test]
fn progress_comes_over_then_only_what_the_board_lacks_goes_back() {
    // The board already knows Alex's words from the laptop.
    let mut on_board = Progress::default();
    write(&mut on_board, "laptop", "2026-12-08", 700);
    let mut b = Board::new();
    b.profiles.insert("Alex".into(), on_board.clone());
    let mut link = open(&mut b);

    let mut pc = Progress::default();
    for day in 0..60 {
        write(&mut pc, "pc", &format!("2026-{:02}-{:02}", 10 + day / 30, 1 + day % 30), 300);
    }
    write(&mut pc, "pc", "2026-12-08", 300);
    link.sync_progress("Alex", &pc).unwrap();
    let events = link.poll().unwrap();
    let Some(Event::Progress { profile, progress }) = events.into_iter().find(|e| matches!(e, Event::Progress { .. })) else { panic!("the board's copy") };
    assert_eq!(profile, "Alex");
    pc.merge(&progress);
    assert_eq!(pc.day_words("2026-12-08"), 1000, "the laptop's words are on this PC now");

    link.sync_progress("Alex", &pc).unwrap();
    link.poll().unwrap();
    assert_eq!(board(&mut link).profiles["Alex"], pc, "the board has everything");
    link.sync_progress("Alex", &pc).unwrap();
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "progress").count(), 1, "nothing new, nothing sent");

    // One more word today: only that day travels.
    let whole = board(&mut link).progress_sizes[0];
    write(&mut pc, "pc", "2026-12-09", 1);
    link.sync_progress("Alex", &pc).unwrap();
    let b = board(&mut link);
    assert_eq!(b.profiles["Alex"], pc);
    let small = *b.progress_sizes.last().unwrap();
    assert!(small < whole / 3, "{small} bytes for one day, {whole} for the first sync");
}

#[test]
fn words_another_pc_writes_later_arrive_with_the_next_fetch() {
    // The laptop links first and syncs; the desktop PC's words reach the board afterwards.
    let mut b = Board::new();
    let mut link = open(&mut b);
    let mut laptop = Progress::default();
    write(&mut laptop, "laptop", "2026-12-22", 100);
    link.sync_progress("Alex", &laptop).unwrap();
    link.poll().unwrap();
    link.sync_progress("Alex", &laptop).unwrap();
    let mut desktop = Progress::default();
    write(&mut desktop, "desktop", "2026-12-22", 400);
    board(&mut link).profiles.get_mut("Alex").unwrap().merge(&desktop);

    // Before the next fetch nothing comes; after it, the desktop's words do.
    link.sync_progress("Alex", &laptop).unwrap();
    assert!(!link.poll().unwrap().iter().any(|e| matches!(e, Event::Progress { .. })));
    link.pulled = Some(Instant::now() - PULL_EVERY);
    link.sync_progress("Alex", &laptop).unwrap();
    for e in link.poll().unwrap() {
        if let Event::Progress { progress, .. } = e {
            laptop.merge(&progress);
        }
    }
    assert_eq!(laptop.day_words("2026-12-22"), 500, "both PCs' words on the laptop");
    // The board's copy is known in full, so nothing goes back.
    let sent = board(&mut link).got.iter().filter(|k| **k == "progress").count();
    link.sync_progress("Alex", &laptop).unwrap();
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "progress").count(), sent);
}

#[test]
fn a_new_profile_starts_on_the_board_and_years_go_in_pieces() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    let mut pc = Progress::default();
    for day in 0..3 * 365 {
        let d = pc.device("pc");
        d.days.insert(format!("day-{day:04}"), progress::DayCount { words: 1000 + day, active_ms: 3_600_000, goal: 500 });
    }
    // The app keeps its goal days up to date; the board works them out when it merges.
    pc.refresh_goal_days();
    link.sync_progress("Kim", &pc).unwrap();
    link.poll().unwrap();
    link.sync_progress("Kim", &pc).unwrap();
    let b = board(&mut link);
    assert!(b.progress_sizes.len() > 1, "three years don't fit one packet");
    assert!(b.progress_sizes.iter().all(|n| *n <= PROGRESS_PIECE), "{:?}", b.progress_sizes);
    assert_eq!(b.profiles["Kim"], pc);
}

#[test]
fn the_first_firmware_refuses_and_nothing_repeats() {
    let mut b = Board::new();
    b.refuses = ["settings", "time", "wifi", "progress", "get-progress", "reset"].into();
    let mut link = open(&mut b);
    let s = BoardSettings::default();
    link.set_settings(&s).unwrap();
    let mut pc = Progress::default();
    write(&mut pc, "pc", "2026-12-09", 10);
    link.sync_progress("Alex", &pc).unwrap();
    let events = link.poll().unwrap();
    assert!(events.contains(&Event::Refused("not supported yet".into())));
    link.sync_progress("Alex", &pc).unwrap();
    link.sync_progress("Alex", &pc).unwrap();
    link.set_settings(&s).unwrap();
    let answer = link.request(&ToBoard::Wifi { ssid: "Net".into(), password: "pw".into() }).unwrap();
    assert_eq!(answer, Err("not supported yet".into()));
    assert_eq!(board(&mut link).got, ["hello", "settings", "get-progress", "progress", "wifi"]);
}

#[test]
fn wifi_and_reset_wait_for_the_answer() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    assert_eq!(link.request(&ToBoard::Wifi { ssid: "Net".into(), password: "pw".into() }).unwrap(), Ok(()));
    assert_eq!(board(&mut link).wifi.as_ref().map(|w| w.0.as_str()), Some("Net"));
    assert_eq!(link.request(&ToBoard::Reset).unwrap(), Ok(()));
    assert!(board(&mut link).wifi.is_none());
}

#[test]
fn key_presses_and_room_climate_arrive() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    board(&mut link).say(&FromBoard::Key(Press::Short));
    board(&mut link).say(&FromBoard::Boot(Press::Long));
    board(&mut link).say(&FromBoard::Climate { centi_celsius: 2150, permille_humidity: 455 });
    let events = link.poll().unwrap();
    assert_eq!(events, [Event::Key(Press::Short), Event::Boot(Press::Long), Event::Climate { centi_celsius: 2150, permille_humidity: 455 }]);
}

#[test]
fn a_restarted_board_gets_everything_again() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    let screen = screen_with(&[(5, 0xff)]);
    link.show(&screen).unwrap();
    link.set_settings(&BoardSettings::default()).unwrap();
    link.set_time(1, Zone::default()).unwrap();
    link.poll().unwrap();
    board(&mut link).restart();
    let events = link.poll().unwrap();
    assert!(matches!(events[..], [Event::Info(_)]));
    assert!(link.time_due());
    link.show(&screen).unwrap();
    link.set_settings(&BoardSettings::default()).unwrap();
    link.poll().unwrap();
    assert_eq!(board(&mut link).screen, screen);
    assert_eq!(&board(&mut link).got[4..], ["frame", "settings"]);
}

#[test]
fn noise_on_the_line_is_skipped() {
    let mut b = Board::new();
    b.out.extend([0x13, 0x37, 0xfe, 0x00, 0x42, 0x00]);
    let mut link = open(&mut b);
    board(&mut link).say(&FromBoard::Key(Press::Long));
    let events = link.poll().unwrap();
    assert!(events.contains(&Event::Key(Press::Long)), "{events:?}");
}

#[test]
fn changed_rows_or_the_whole_screen() {
    let old = screen_with(&[]);
    assert_eq!(frame_message(Some(&old), &old), None);
    let Some(ToBoard::Rows { top, bits }) = frame_message(Some(&old), &screen_with(&[(7, 1), (9, 1)])) else { panic!("rows") };
    assert_eq!((top, bits.len()), (7, 3 * ROW_BYTES));
    assert!(matches!(frame_message(Some(&old), &screen_with(&[(0, 1), (299, 1)])), Some(ToBoard::Frame(_))));
    assert!(matches!(frame_message(None, &old), Some(ToBoard::Frame(_))));
}

#[test]
fn the_secret_comes_only_from_a_paired_board() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    assert_eq!(link.fetch_secret().unwrap(), None, "not paired yet");
    assert_eq!(link.request(&ToBoard::Pair { secret: [9; 32] }).unwrap(), Ok(()));
    assert_eq!(link.fetch_secret().unwrap(), Some([9; 32]));
}

#[test]
fn the_idle_screen_goes_once_and_again_after_a_restart() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    link.set_idle(desk_link::Idle::Calendar).unwrap();
    link.set_idle(desk_link::Idle::Calendar).unwrap();
    link.poll().unwrap();
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "idle").count(), 1, "sent only when it changes");
    board(&mut link).restart();
    link.poll().unwrap();
    link.set_idle(desk_link::Idle::Calendar).unwrap();
    link.poll().unwrap();
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "idle").count(), 2, "a restarted board gets it again");
}

#[test]
fn a_new_pc_hears_the_boards_profiles_once_per_greeting() {
    // The laptop wrote as Alex; this PC has no nickname yet.
    let mut alex = Progress::default();
    write(&mut alex, "laptop", "2026-12-08", 12_345);
    let mut b = Board::new();
    b.profiles.insert("Alex".into(), alex);
    b.profiles.insert("Kim".into(), Progress::default());
    let mut link = open(&mut b);
    link.ask_profiles(false).unwrap();
    link.ask_profiles(false).unwrap();
    let events = link.poll().unwrap();
    let expected = vec![ProfileInfo { name: "Alex".into(), words: 12_345 }, ProfileInfo { name: "Kim".into(), words: 0 }];
    assert_eq!(events, [Event::Profiles(expected.clone())]);
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "get-profiles").count(), 1, "asked once");
    // After a reset the app asks again on purpose; after a restart (a new greeting) by itself.
    assert_eq!(link.request(&ToBoard::Reset).unwrap(), Ok(()));
    link.ask_profiles(true).unwrap();
    assert_eq!(link.poll().unwrap(), [Event::Profiles(Vec::new())]);
    board(&mut link).profiles.insert("Alex".into(), Progress::default());
    board(&mut link).restart();
    link.poll().unwrap();
    link.ask_profiles(false).unwrap();
    assert_eq!(link.poll().unwrap(), [Event::Profiles(vec![ProfileInfo { name: "Alex".into(), words: 0 }])]);
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "get-profiles").count(), 3);
}

#[test]
fn older_firmware_skips_the_profile_question_and_the_link_goes_on() {
    let mut b = Board { skips: ["get-profiles"].into(), ..Board::new() };
    let mut link = open(&mut b);
    link.ask_profiles(false).unwrap();
    assert_eq!(link.poll().unwrap(), []);
    link.set_settings(&BoardSettings::default()).unwrap();
    link.poll().unwrap();
    link.ask_profiles(false).unwrap();
    assert_eq!(board(&mut link).got, ["hello", "get-profiles", "settings"], "not asked again");
}

#[test]
fn a_firmware_goes_over_in_parts_and_arrives_whole() {
    let mut b = Board::new();
    let mut link = open(&mut b);
    let image: Vec<u8> = (0..10_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let mut seen = Vec::new();
    assert_eq!(link.update_firmware(&image, |p| seen.push(p)).unwrap(), Ok(()));
    assert_eq!(board(&mut link).firmware.as_deref(), Some(&image[..]));
    assert_eq!(board(&mut link).got.iter().filter(|k| **k == "update-part").count(), 3, "4 KB parts");
    assert_eq!(seen.last().copied(), Some(1.0));
}
