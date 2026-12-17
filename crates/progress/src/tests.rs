use super::*;
use alloc::string::ToString;

fn write(p: &mut Progress, dev: &str, day: &str, words: u32, goal: u32) {
    let d = p.device(dev);
    let c = d.days.entry(day.to_string()).or_default();
    c.words += words;
    c.active_ms += words as u64 * 1000;
    c.goal = goal;
    d.lifetime += words as u64;
    d.crowns_milli += words as i64 * 100;
    p.refresh_goal_days();
}

fn merged(a: &Progress, b: &Progress) -> Progress {
    let mut m = a.clone();
    m.merge(b);
    m
}

#[test]
fn words_from_two_offline_pcs_add_up() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    write(&mut a, "pc-a", "2026-12-08", 300, 500);
    write(&mut b, "pc-b", "2026-12-08", 300, 500);
    assert!(a.goal_days.is_empty() && b.goal_days.is_empty(), "neither reached 500 alone");
    let m = merged(&a, &b);
    assert_eq!(m.day_words("2026-12-08"), 600);
    assert_eq!(m.lifetime(), 600);
    assert!(m.goal_days.contains("2026-12-08"), "together they did");
}

#[test]
fn merging_is_order_free_and_repeatable() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    write(&mut a, "pc-a", "2026-12-07", 800, 500);
    write(&mut b, "pc-b", "2026-12-08", 200, 500);
    let ab = merged(&a, &b);
    assert_eq!(ab, merged(&b, &a));
    assert_eq!(merged(&ab, &a), ab, "sending the same copy twice changes nothing");
    assert_eq!(merged(&ab, &ab), ab);
    // An older copy of a device never takes words away.
    let old = a.clone();
    write(&mut a, "pc-a", "2026-12-07", 50, 500);
    assert_eq!(merged(&a, &old).day_words("2026-12-07"), 850);
}

#[test]
fn offline_days_bring_the_streak_back() {
    let mut board = Progress::default();
    write(&mut board, "pc-a", "2026-12-01", 600, 500);
    let mut laptop = board.clone();
    for day in ["2026-12-02", "2026-12-03", "2026-12-04"] {
        write(&mut laptop, "laptop", day, 700, 500);
    }
    assert_eq!(board.goal_days.len(), 1, "the board doesn't know yet");
    board.merge(&laptop);
    assert_eq!(board.goal_days.len(), 4);
}

#[test]
fn a_lower_goal_later_does_not_rewrite_old_days() {
    let mut p = Progress::default();
    write(&mut p, "pc-a", "2026-12-01", 400, 500);
    write(&mut p, "pc-a", "2026-12-02", 400, 300);
    assert!(!p.goal_days.contains("2026-12-01"));
    assert!(p.goal_days.contains("2026-12-02"));
}

#[test]
fn the_same_upgrade_bought_twice_offline_is_paid_once() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    a.upgrades.insert((Upgrade::Quill, 1));
    b.upgrades.insert((Upgrade::Quill, 1));
    b.upgrades.insert((Upgrade::Insight, 1));
    let m = merged(&a, &b);
    assert_eq!(m.spent(), 100 + 150);
    assert_eq!(m.levels(), Upgrades { quill: 1, insight: 1, capacity: 0 });
}

#[test]
fn the_latest_choice_wins_everywhere() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    a.character.set("aster".into(), 1000, "pc-a");
    b.character.set("lilian".into(), 2000, "pc-b");
    assert_eq!(merged(&a, &b).character.value, "lilian");
    assert_eq!(merged(&b, &a).character.value, "lilian");
    // A clock that is behind still moves the choice forward on the same copy.
    let mut c = merged(&a, &b);
    c.character.set("aster".into(), 500, "pc-a");
    assert_eq!(c.character.value, "aster");
}

#[test]
fn fresh_copies_agree_on_the_first_assignment() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    a.device("pc-a").assignment_words.insert(0, 120);
    b.device("pc-b").assignment_words.insert(0, 100);
    let m = merged(&a, &b);
    assert_eq!(m.assignment.value, Some(FIRST_ASSIGNMENT));
    assert_eq!(m.assignment_words(0), 220);
}

#[test]
fn an_assignment_finished_on_two_devices_is_on_the_shelf_once() {
    let finished = |grade, crowns| Finished { tier: Tier::Essay, subject: Subject::Alchemy, grade, crowns, day: "2026-12-08".into(), at: 5 };
    let mut a = Progress::default();
    let mut b = Progress::default();
    a.shelf.insert(7, finished(Grade::Good, 200));
    b.shelf.insert(7, finished(Grade::Excellent, 260));
    assert_eq!(merged(&a, &b).shelf.len(), 1);
    assert_eq!(merged(&a, &b).shelf[&7].crowns, 260);
    assert_eq!(merged(&b, &a), merged(&a, &b));
}

#[test]
fn the_same_payout_on_two_devices_settles_on_one_record() {
    let finished = |day: &str, at| Finished { tier: Tier::Essay, subject: Subject::Alchemy, grade: Grade::Good, crowns: 200, day: day.into(), at };
    let mut a = Progress::default();
    let mut b = Progress::default();
    a.shelf.insert(7, finished("2026-12-08", 5));
    b.shelf.insert(7, finished("2026-12-09", 9));
    let (ab, ba) = (merged(&a, &b), merged(&b, &a));
    assert_eq!(ab, ba);
    // Once both hold the merged copy, neither has anything new to send.
    assert_eq!(ab.changed_since(&ba), None);
}

#[test]
fn saves_round_trip_through_json() {
    let mut p = Progress::default();
    write(&mut p, "pc-a", "2026-12-08", 42, 500);
    p.device("pc-a").keys.insert(0x1e, 9);
    p.upgrades.insert((Upgrade::Capacity, 2));
    let text = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Progress>(&text).unwrap(), p);
    // Missing fields fall back to a fresh profile.
    let empty: Progress = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Progress::default());
}

#[test]
fn only_changes_travel() {
    let mut board = Progress::default();
    write(&mut board, "pc-a", "2026-12-01", 600, 500);
    write(&mut board, "laptop", "2026-12-01", 100, 500);
    let mut pc = board.clone();
    assert_eq!(pc.changed_since(&board), None, "nothing new");
    write(&mut pc, "pc-a", "2026-12-02", 50, 500);
    pc.upgrades.insert((Upgrade::Quill, 1));
    let delta = pc.changed_since(&board).unwrap();
    assert_eq!(delta.devices.len(), 1, "the laptop didn't change");
    assert_eq!(delta.devices["pc-a"].days.len(), 1, "only the new day");
    assert_eq!(delta.upgrades.len(), 1);
    assert_eq!(merged(&board, &delta), pc);
    // A new choice alone is a change too.
    let mut moved = pc.clone();
    moved.location.set("library".into(), 9, "pc-a");
    assert_eq!(merged(&pc, &moved.changed_since(&pc).unwrap()), moved);
}

#[test]
fn big_copies_split_into_pieces_that_merge_back() {
    let mut p = Progress::default();
    for day in 1..=28 {
        write(&mut p, "pc-a", &alloc::format!("2026-02-{day:02}"), 100 * day, 500);
    }
    for id in 0..5 {
        p.shelf.insert(id, Finished { tier: Tier::Essay, subject: Subject::Alchemy, grade: Grade::Good, crowns: id, day: "2026-02-01".into(), at: id });
    }
    let mut rest = p.clone();
    let mut pieces = Vec::new();
    while let Some(piece) = rest.split_off_half() {
        pieces.push(piece);
    }
    assert!(pieces.len() > 4);
    let mut back = Progress::default();
    back.merge(&rest);
    for piece in &pieces {
        back.merge(piece);
    }
    assert_eq!(back, p);
}

fn ritual(started: u64, per_minute: &[u16], flow: u32) -> RitualRecord {
    RitualRecord { started, seconds: per_minute.len() as u32 * 60, words: per_minute.iter().map(|m| *m as u32).sum(), per_minute: per_minute.to_vec(), longest_flow: flow, keys: 600, corrections: 42, letters: 510, ..Default::default() }
}

#[test]
fn rituals_are_kept_once_and_numbered_in_order() {
    let mut a = Progress::default();
    let mut b = Progress::default();
    // Two rituals from before records were kept.
    a.device("pc").rituals = 3;
    a.device("pc").ritual_log.insert(500, ritual(500, &[10, 20], 60));
    b.device("laptop").rituals = 1;
    b.device("laptop").ritual_log.insert(300, ritual(300, &[5], 30));
    let m = merged(&a, &b);
    assert_eq!(merged(&m, &a), m, "merging again changes nothing");
    assert_eq!(m.ritual_log().iter().map(|r| r.started).collect::<Vec<_>>(), [300, 500]);
    assert_eq!((m.ritual_number(300), m.ritual_number(500)), (3, 4));
    // Only the new ritual travels.
    let mut later = m.clone();
    later.device("pc").rituals = 4;
    later.device("pc").ritual_log.insert(900, ritual(900, &[1], 0));
    assert_eq!(later.changed_since(&m).unwrap().devices["pc"].ritual_log.len(), 1);
}

#[test]
fn ritual_numbers_and_records() {
    let r = ritual(0, &[10, 20, 30, 40, 50, 60, 0], 600);
    assert_eq!(r.words, 210);
    assert_eq!(r.wpm(), 30);
    assert_eq!(r.best_minute(), 60);
    assert_eq!(r.best_five(), (20 + 30 + 40 + 50 + 60) / 5);
    assert_eq!(r.correction_percent(), 7);
    assert_eq!(r.word_length_tenths(), 24);
    let older = ritual(0, &[50, 50, 50, 50], 900);
    assert_eq!(r.best(&[]), None, "nothing to beat in the first ritual");
    assert_eq!(r.best(&[&older]), Some(RitualBest::Words));
    let strong = ritual(0, &[100, 100, 100], 100);
    assert_eq!(r.best(&[&strong]), Some(RitualBest::LongestFlow));
    assert_eq!(older.best(&[&r]), Some(RitualBest::LongestFlow));
    assert_eq!(ritual(0, &[1], 1).best(&[&r]), None);
}
