extern crate std;

use super::*;
use alloc::string::ToString;
use std::cell::Cell;

const AREA: u32 = 0x3E_0000; // the storage partition in firmware/partitions.csv

/// A pretend NOR flash: erase sets 0xFF, a write can only clear bits, offsets must be aligned.
/// `fail_after` cuts the power after that many writes (later writes do nothing).
struct RamFlash {
    bytes: Vec<u8>,
    writes: Cell<usize>,
    fail_after: Option<usize>,
    erased_sectors: usize,
}

impl RamFlash {
    fn new() -> Self {
        Self { bytes: vec![0xFF; AREA as usize], writes: Cell::new(0), fail_after: None, erased_sectors: 0 }
    }
}

impl Flash for &mut RamFlash {
    type Error = ();
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), ()> {
        assert_eq!(offset % 4, 0, "unaligned read");
        buf.copy_from_slice(&self.bytes[offset as usize..offset as usize + buf.len()]);
        Ok(())
    }
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), ()> {
        assert_eq!(offset % 4, 0, "unaligned write");
        let n = self.writes.get();
        self.writes.set(n + 1);
        if self.fail_after.is_some_and(|f| n >= f) {
            return Ok(());
        }
        for (i, b) in data.iter().enumerate() {
            let cell = &mut self.bytes[offset as usize + i];
            assert_eq!(*cell & b, *b, "write over unerased flash at {}", offset as usize + i);
            *cell &= b;
        }
        Ok(())
    }
    fn erase(&mut self, offset: u32, len: u32) -> Result<(), ()> {
        assert_eq!(offset % SECTOR, 0);
        assert_eq!(len % SECTOR, 0);
        self.bytes[offset as usize..(offset + len) as usize].fill(0xFF);
        self.erased_sectors += (len / SECTOR) as usize;
        Ok(())
    }
}

fn config() -> Config {
    let mut c = Config::new(42);
    c.zone = Some(Zone { std: 60, dst: None });
    c.settings = Some(BoardSettings { nickname: "Lilian".into(), daily_goal: 500, ..Default::default() });
    c.add_network("Home".into(), "secret".into());
    c
}

fn progress(words: u32) -> Progress {
    let mut p = Progress::default();
    p.device("pc-1").days.entry("2026-12-10".to_string()).or_default().words = words;
    p
}

#[test]
fn a_new_board_has_nothing() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    assert_eq!(store.load_config(), Ok(None));
    assert_eq!(store.load_progress(0), Ok(None));
}

#[test]
fn config_comes_back_after_saving() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    store.save_config(&config()).unwrap();
    assert_eq!(store.load_config(), Ok(Some(config())));
}

#[test]
fn the_newest_save_wins_and_saves_take_turns() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    for goal in 1..=5 {
        let mut c = config();
        c.settings.as_mut().unwrap().daily_goal = goal;
        store.save_config(&c).unwrap();
        assert_eq!(store.load_config().unwrap().unwrap().settings.unwrap().daily_goal, goal);
    }
}

#[test]
fn a_save_cut_off_keeps_the_older_copy() {
    let mut flash = RamFlash::new();
    {
        let mut store = Store::new(&mut flash, AREA);
        store.save_config(&config()).unwrap();
    }
    // The next save writes its payload, then the power goes before the header.
    flash.fail_after = Some(flash.writes.get() + 1);
    let mut newer = config();
    newer.board_id = 7;
    let mut store = Store::new(&mut flash, AREA);
    store.save_config(&newer).unwrap();
    assert_eq!(store.load_config(), Ok(Some(config())));
}

#[test]
fn a_damaged_copy_is_skipped() {
    let mut flash = RamFlash::new();
    {
        let mut store = Store::new(&mut flash, AREA);
        store.save_config(&config()).unwrap();
        let mut newer = config();
        newer.board_id = 7;
        store.save_config(&newer).unwrap();
    }
    // Flip a payload bit of the newer copy (slot 1).
    flash.bytes[(CONFIG_SLOT + HEADER + 3) as usize] ^= 0x01;
    let mut store = Store::new(&mut flash, AREA);
    assert_eq!(store.load_config(), Ok(Some(config())));
}

#[test]
fn sequence_numbers_wrap_around() {
    assert!(newer(1, 0));
    assert!(newer(0, u32::MAX));
    assert!(!newer(u32::MAX, 0));
}

#[test]
fn progress_lives_in_its_home() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    assert_eq!(store.homes(), 10);
    store.save_progress(0, "Lilian", &progress(300)).unwrap();
    store.save_progress(3, "Mara", &progress(40)).unwrap();
    assert_eq!(store.load_progress(0), Ok(Some(("Lilian".into(), progress(300)))));
    assert_eq!(store.load_progress(3), Ok(Some(("Mara".into(), progress(40)))));
    assert_eq!(store.load_progress(1), Ok(None));
    assert_eq!(store.save_progress(10, "Too many", &progress(1)), Err(Error::NoHome));
}

#[test]
fn only_the_sectors_a_copy_needs_are_erased() {
    let mut flash = RamFlash::new();
    {
        let mut store = Store::new(&mut flash, AREA);
        store.save_progress(0, "Lilian", &progress(300)).unwrap();
    }
    assert_eq!(flash.erased_sectors, 1);
}

#[test]
fn too_big_is_refused() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    let mut c = config();
    c.settings.as_mut().unwrap().nickname = "x".repeat(20_000);
    assert_eq!(store.save_config(&c), Err(Error::TooBig));
}

#[test]
fn reset_forgets_everything() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    store.save_config(&config()).unwrap();
    store.save_config(&config()).unwrap();
    store.save_progress(2, "Lilian", &progress(300)).unwrap();
    store.erase_all().unwrap();
    assert_eq!(store.load_config(), Ok(None));
    assert_eq!(store.load_progress(2), Ok(None));
}

#[test]
fn networks_newest_first_and_known_names_updated() {
    let mut c = Config::new(1);
    c.add_network("Home".into(), "a".into());
    c.add_network("Friend".into(), "b".into());
    c.add_network("Home".into(), "c".into());
    let names: Vec<_> = c.networks.iter().map(|n| (n.ssid.as_str(), n.password.as_str())).collect();
    assert_eq!(names, [("Home", "c"), ("Friend", "b")]);
    for i in 0..20 {
        c.add_network(alloc::format!("Net {i}"), "x".into());
    }
    assert_eq!(c.networks.len(), MAX_NETWORKS);
    assert_eq!(c.networks[0].ssid, "Net 19");
}

#[test]
fn homes_are_claimed_once_per_profile() {
    let mut c = Config::new(1);
    assert_eq!(c.claim_home("Lilian", 2), Some(0));
    assert_eq!(c.claim_home("Mara", 2), Some(1));
    assert_eq!(c.claim_home("Lilian", 2), Some(0));
    assert_eq!(c.claim_home("Third", 2), None);
    assert_eq!(c.home_of("Mara"), Some(1));
    assert_eq!(c.free_home("Lilian"), Some(0));
    assert_eq!(c.free_home("Lilian"), None);
    assert_eq!(c.claim_home("Third", 2), Some(0), "a freed home is taken again");
}

#[test]
fn a_deleted_home_forgets_only_its_profile() {
    let mut flash = RamFlash::new();
    let mut store = Store::new(&mut flash, AREA);
    store.save_progress(0, "Lilian", &progress(300)).unwrap();
    store.save_progress(0, "Lilian", &progress(400)).unwrap();
    store.save_progress(1, "Mara", &progress(50)).unwrap();
    store.erase_home(0).unwrap();
    assert_eq!(store.load_progress(0), Ok(None));
    assert_eq!(store.load_progress(1), Ok(Some(("Mara".into(), progress(50)))));
}

#[test]
fn a_config_in_the_first_format_is_read_and_kept() {
    // What a board with the 2026-12-10 firmware stored: no idle screen yet.
    #[derive(serde::Serialize)]
    struct V1 {
        board_id: u64,
        zone: Option<Zone>,
        settings: Option<BoardSettings>,
        networks: Vec<Network>,
        secret: Option<[u8; 32]>,
        homes: Vec<Option<String>>,
    }
    let old = config();
    let v1 = V1 { board_id: old.board_id, zone: old.zone, settings: old.settings.clone(), networks: old.networks.clone(), secret: Some([3; 32]), homes: vec![Some("Lilian".into())] };
    let bytes = postcard::to_allocvec(&v1).unwrap();
    let mut flash = RamFlash::new();
    {
        // Written by hand the way the first format did: payload, then header with "SGr1".
        let mut f = &mut flash;
        Flash::erase(&mut f, 0, SECTOR).unwrap();
        Flash::write(&mut f, HEADER, &bytes).unwrap();
        let mut header = [0u8; HEADER as usize];
        for (n, w) in [u32::from_le_bytes(*b"SGr1"), 1, bytes.len() as u32, crc32(&bytes)].into_iter().enumerate() {
            header[n * 4..n * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        Flash::write(&mut f, 0, &header).unwrap();
    }
    let mut store = Store::new(&mut flash, AREA);
    let loaded = store.load_config().unwrap().expect("the old config is read");
    assert_eq!((loaded.board_id, loaded.secret, loaded.networks.len(), loaded.idle), (42, Some([3; 32]), 1, Idle::Clock));
    assert_eq!(loaded.homes, vec![Some("Lilian".to_string())]);
    // Saved again, it is in the new format and still all there.
    let mut changed = loaded.clone();
    changed.idle = Idle::Calendar;
    store.save_config(&changed).unwrap();
    assert_eq!(store.load_config().unwrap(), Some(changed));
}
