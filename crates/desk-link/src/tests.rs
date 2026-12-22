use super::*;
use alloc::string::{String, ToString};
use alloc::vec;

fn frame() -> Vec<u8> {
    // Every byte value, zeros included, so COBS has work to do.
    (0..FRAME_BYTES).map(|i| (i * 7 % 256) as u8).collect()
}

fn all_to_board() -> Vec<ToBoard> {
    let mut progress = progress::Progress::default();
    progress.device("pc-1").lifetime = 12_345;
    vec![
        ToBoard::Hello { app_version: "0.7.0".into() },
        ToBoard::Frame(frame()),
        ToBoard::Rows { top: 120, bits: vec![0xAA; ROW_BYTES * 3] },
        ToBoard::Time {
            unix_ms: 1_796_000_000_000,
            zone: Zone {
                std: 60,
                dst: Some(Dst {
                    offset: 120,
                    start: Transition { month: 3, week: 5, weekday: 0, minute: 120 },
                    end: Transition { month: 10, week: 5, weekday: 0, minute: 180 },
                }),
            },
        },
        ToBoard::Settings(BoardSettings {
            language: "de".into(),
            nickname: "Alex".into(),
            night_from: "21:00".into(),
            night_to: "07:00".into(),
            show_goal_markers: true,
            daily_goal: 500,
            day_rollover_hour: 4,
            place: Some(Place { name: "Berlin".into(), latitude: 52.52, longitude: 13.405 }),
            calendars: vec![Calendar { name: "Arbeit".into(), url: "https://example.com/a.ics".into() }],
        }),
        ToBoard::Wifi { ssid: "Netz".into(), password: "geheim".into() },
        ToBoard::Pair { secret: [7; 32] },
        ToBoard::Progress { profile: "Alex".into(), progress: progress.into() },
        ToBoard::GetProgress { profile: "Alex".into() },
        ToBoard::Screenshot,
        ToBoard::Reset,
        ToBoard::Ping,
        ToBoard::GetSecret,
        ToBoard::IdleScreen(Idle::Calendar),
        ToBoard::UpdateBegin { size: 1_234_567, sha256: [7; 32] },
        ToBoard::UpdateChunk { offset: 4096, bytes: vec![1, 2, 3] },
        ToBoard::UpdateFinish,
        ToBoard::GetProfiles,
        ToBoard::DeleteProfile("Kim".into()),
        ToBoard::Typing,
    ]
}

#[test]
fn cobs_round_trip() {
    let cases: Vec<Vec<u8>> = vec![
        vec![],
        vec![0],
        vec![0, 0],
        vec![1, 2, 3],
        vec![1, 0, 2, 0],
        (1..=254).collect(),
        (1..=255).collect(),
        (0..1000).map(|i| (i % 256) as u8).collect(),
        vec![0xFF; 600],
    ];
    for data in cases {
        let enc = cobs::encode(&data);
        assert!(!enc.contains(&0), "zero in {enc:?}");
        assert_eq!(cobs::decode(&enc).as_deref(), Some(&data[..]), "{data:?}");
    }
}

#[test]
fn crc_matches_the_standard() {
    assert_eq!(crc::crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc::crc32(b""), 0);
}

#[test]
fn every_message_round_trips() {
    for (i, m) in all_to_board().into_iter().enumerate() {
        let bytes = encode(i as u16, &m);
        assert_eq!(bytes.last(), Some(&0));
        assert!(!bytes[..bytes.len() - 1].contains(&0));
        let back: Packet<ToBoard> = decode(&bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(back, Packet { seq: i as u16, message: m });
    }
    let answers = [
        FromBoard::Hello(BoardInfo {
            board_id: 0xDEAD_BEEF,
            firmware_version: "0.1.0".into(),
            protocol: PROTOCOL,
            online: false,
            paired: false,
            battery_percent: None,
        }),
        FromBoard::Ack { seq: 3 },
        FromBoard::Refused { seq: 4, reason: "busy".into() },
        FromBoard::Key(Press::Long),
        FromBoard::Screenshot(frame()),
        FromBoard::Climate { centi_celsius: 2150, permille_humidity: 455 },
        FromBoard::Log("started".into()),
        FromBoard::Secret([5; 32]),
        FromBoard::Battery { percent: Some(73), charging: true },
        FromBoard::Profiles(vec![ProfileInfo { name: "Alex".into(), words: 12_345 }, ProfileInfo { name: "Kim".into(), words: 0 }]),
        FromBoard::Boot(Press::Short),
    ];
    for m in answers {
        let bytes = encode(9, &m);
        let back: Packet<FromBoard> = decode(&bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(back.message, m);
    }
}

#[test]
fn a_full_frame_stays_small() {
    let bytes = encode(0, &ToBoard::Frame(frame()));
    // 15,000 bytes of pixels, a few for the header, length and checksum, ~60 for COBS.
    assert!(bytes.len() < FRAME_BYTES + 100, "{}", bytes.len());
}

#[test]
fn damaged_packets_are_caught() {
    let mut bytes = encode(1, &ToBoard::Ping);
    bytes.pop();
    for i in 0..bytes.len() {
        let mut broken = bytes.clone();
        broken[i] ^= 0x10;
        if broken[i] == 0 {
            continue;
        }
        assert!(decode::<ToBoard>(&broken).is_err(), "byte {i} flipped went through");
    }
    assert_eq!(decode::<ToBoard>(&[]), Err(Error::Damaged));
}

#[test]
fn other_versions_are_reported() {
    let mut raw = vec![PROTOCOL + 1, 0, 0];
    raw = postcard::to_extend(&ToBoard::Ping, raw).unwrap();
    let crc = crc::crc32(&raw);
    raw.extend_from_slice(&crc.to_le_bytes());
    assert_eq!(decode::<ToBoard>(&cobs::encode(&raw)), Err(Error::Version(PROTOCOL + 1)));
}

#[test]
fn unknown_messages_are_skipped() {
    // A message number past the end, as a newer app might send.
    let mut raw = vec![PROTOCOL, 5, 0, 200];
    let crc = crc::crc32(&raw);
    raw.extend_from_slice(&crc.to_le_bytes());
    let mut stream = cobs::encode(&raw);
    stream.push(0);
    stream.extend(encode(6, &ToBoard::Ping));
    let mut got = Vec::new();
    Reader::new().push::<ToBoard>(&stream, |p| got.push(p));
    assert_eq!(got, vec![Err(Error::Unreadable), Ok(Packet { seq: 6, message: ToBoard::Ping })]);
}

/// Bytes arrive in odd pieces, starting mid-packet, with junk between packets.
#[test]
fn reader_finds_packets_in_a_stream() {
    let messages = all_to_board();
    let mut stream = vec![0x13, 0x37, 0x42]; // tail of a packet sent before we listened
    stream.push(0);
    let mut sender = Sender::default();
    for m in &messages {
        stream.extend(sender.encode(m).1);
        stream.push(0); // extra separators are harmless
    }
    let mut got = Vec::new();
    let mut reader = Reader::new();
    for piece in stream.chunks(37) {
        reader.push::<ToBoard>(piece, |p| got.push(p));
    }
    assert_eq!(got.len(), messages.len() + 1);
    assert_eq!(got[0], Err(Error::Damaged));
    for (i, (p, m)) in got[1..].iter().zip(&messages).enumerate() {
        assert_eq!(p, &Ok(Packet { seq: i as u16, message: m.clone() }));
    }
}

#[test]
fn overlong_packets_are_dropped() {
    let mut stream = vec![1u8; MAX_PACKET * 2];
    stream.push(0);
    stream.extend(encode(2, &ToBoard::Ping));
    let mut got = Vec::new();
    Reader::new().push::<ToBoard>(&stream, |p| got.push(p));
    assert_eq!(got, vec![Err(Error::TooLong), Ok(Packet { seq: 2, message: ToBoard::Ping })]);
}

/// A pretend board: answers Hello with its info and everything else with Ack, keeps the frame
/// and merges progress, as the real firmware will.
struct FakeBoard {
    reader: Reader,
    sender: Sender,
    screen: Vec<u8>,
    progress: progress::Progress,
    wifi: Option<String>,
}

impl FakeBoard {
    fn new() -> Self {
        Self { reader: Reader::new(), sender: Sender::default(), screen: vec![0; FRAME_BYTES], progress: Default::default(), wifi: None }
    }

    fn receive(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut packets = Vec::new();
        self.reader.push::<ToBoard>(bytes, |p| packets.push(p));
        let mut out = Vec::new();
        for p in packets {
            let Ok(Packet { seq, message }) = p else { continue };
            let answer = match message {
                ToBoard::Hello { .. } => FromBoard::Hello(BoardInfo {
                    board_id: 42,
                    firmware_version: "test".into(),
                    protocol: PROTOCOL,
                    online: self.wifi.is_some(),
                    paired: false,
                    battery_percent: None,
                }),
                ToBoard::Frame(bits) if bits.len() == FRAME_BYTES => {
                    self.screen = bits;
                    FromBoard::Ack { seq }
                }
                ToBoard::Rows { top, bits } if bits.len() % ROW_BYTES == 0 && top as usize * ROW_BYTES + bits.len() <= FRAME_BYTES => {
                    let at = top as usize * ROW_BYTES;
                    self.screen[at..at + bits.len()].copy_from_slice(&bits);
                    FromBoard::Ack { seq }
                }
                ToBoard::Frame(_) | ToBoard::Rows { .. } => FromBoard::Refused { seq, reason: "wrong size".to_string() },
                ToBoard::Wifi { ssid, .. } => {
                    self.wifi = Some(ssid);
                    FromBoard::Ack { seq }
                }
                ToBoard::Progress { progress, .. } => {
                    self.progress.merge(&progress);
                    FromBoard::Ack { seq }
                }
                ToBoard::Screenshot => FromBoard::Screenshot(self.screen.clone()),
                _ => FromBoard::Ack { seq },
            };
            out.extend(self.sender.encode(&answer).1);
        }
        out
    }
}

#[test]
fn talking_to_a_fake_board() {
    let mut board = FakeBoard::new();
    let mut pc = Sender::default();
    let mut from_board = Reader::new();
    let mut ask = |board: &mut FakeBoard, m: ToBoard| -> (u16, FromBoard) {
        let (seq, bytes) = pc.encode(&m);
        let reply = board.receive(&bytes);
        let mut got = Vec::new();
        from_board.push::<FromBoard>(&reply, |p| got.push(p.unwrap().message));
        assert_eq!(got.len(), 1);
        (seq, got.pop().unwrap())
    };

    let (_, hello) = ask(&mut board, ToBoard::Hello { app_version: "0.7.0".into() });
    assert!(matches!(hello, FromBoard::Hello(BoardInfo { board_id: 42, online: false, .. })));

    let (seq, ack) = ask(&mut board, ToBoard::Frame(frame()));
    assert_eq!(ack, FromBoard::Ack { seq });
    let (seq, ack) = ask(&mut board, ToBoard::Rows { top: 299, bits: vec![0xFF; ROW_BYTES] });
    assert_eq!(ack, FromBoard::Ack { seq });
    let (seq, refused) = ask(&mut board, ToBoard::Rows { top: 299, bits: vec![0xFF; ROW_BYTES * 2] });
    assert!(matches!(refused, FromBoard::Refused { seq: s, .. } if s == seq));

    let (_, shot) = ask(&mut board, ToBoard::Screenshot);
    let mut expected = frame();
    expected[299 * ROW_BYTES..].fill(0xFF);
    assert_eq!(shot, FromBoard::Screenshot(expected));

    // Two PCs send what they counted; the board ends up with both.
    let mut a = progress::Progress::default();
    a.device("pc-a").lifetime = 100;
    let mut b = progress::Progress::default();
    b.device("pc-b").lifetime = 50;
    ask(&mut board, ToBoard::Progress { profile: "Alex".into(), progress: a.into() });
    ask(&mut board, ToBoard::Progress { profile: "Alex".into(), progress: b.into() });
    assert_eq!(board.progress.lifetime(), 150);

    ask(&mut board, ToBoard::Wifi { ssid: "Netz".into(), password: "x".into() });
    let (_, hello) = ask(&mut board, ToBoard::Hello { app_version: "0.7.0".into() });
    assert!(matches!(hello, FromBoard::Hello(BoardInfo { online: true, .. })));
}

#[test]
fn discovery_answers_carry_the_id() {
    let a = discovery::answer(0x1CFD_3A78_FD0B_6410);
    assert_eq!(discovery::read_answer(&a), Some(0x1CFD_3A78_FD0B_6410));
    assert_eq!(discovery::read_answer(discovery::ASK), None);
    assert_eq!(discovery::read_answer(&a[..20]), None);
}
