//! Progression rules: ranks, assignments, grades, Crowns and upgrades, applied to the shared
//! progress (crates/progress), which several PCs and the desk display merge.
//!
//! Words are never changed by anything here. Every typed word counts 1:1 toward the active
//! assignment and the rank. Upgrades only change Crowns (and which assignment sizes exist).
//! Balance numbers live here and in the progress crate's tables, so they're easy to tune.

use serde::Serialize;

pub use progress::{Current, Finished, Grade, Progress, Subject, Tier, Upgrade, Upgrades};

// ---------------------------------------------------------------------------------------------
// Ranks (long-term goals, by lifetime words)
// ---------------------------------------------------------------------------------------------

pub const RANKS: [(&str, u64); 9] = [
    ("Apprentice", 0),
    ("Mage", 20_000),
    ("Logos mage", 75_000),
    ("Foundation mage", 200_000),
    ("Spirit manifestation mage", 400_000),
    ("Spirit unification mage", 700_000),
    ("Microcosm mage", 1_100_000),
    ("Oversoul mage", 1_600_000),
    ("Pinnacle mage", 2_500_000),
];

pub fn rank_index(lifetime_words: u64) -> usize {
    RANKS.iter().rposition(|&(_, at)| lifetime_words >= at).unwrap_or(0)
}

/// Finished Essay-or-larger assignments in a subject needed to unlock its character.
pub const MASTERY_FOR_CHARACTER: u32 = 5;

// ---------------------------------------------------------------------------------------------
// Crowns
// ---------------------------------------------------------------------------------------------

/// Crowns per word at a Quill level: 0.1, plus a quarter of that per level.
pub fn crowns_per_word_at(quill: u32) -> f64 {
    crowns_milli_per_word(quill) as f64 / 1000.0
}

/// The same in thousandths of a Crown (exact, so devices can add them up).
pub fn crowns_milli_per_word(quill: u32) -> i64 {
    100 + 25 * quill as i64
}

/// Crowns to spend: earned by words, assignments and rituals, minus upgrades bought. Two PCs
/// buying different upgrades offline can push it below zero; it shows as 0 until earned back.
pub fn crowns(p: &Progress) -> i64 {
    let payouts: u64 = p.shelf.values().map(|f| f.crowns).sum();
    p.crowns_milli_from_words().div_euclid(1000) + payouts as i64 + (p.rituals() as u64 * RITUAL_CROWNS) as i64 - p.spent() as i64
}

// ---------------------------------------------------------------------------------------------
// Focus ritual
// ---------------------------------------------------------------------------------------------

/// One hour, no pausing.
pub const RITUAL_SECS: u64 = 60 * 60;
/// No word for this long: the magic flickers (shown by the UI).
pub const RITUAL_WARN_SECS: u64 = 2 * 60;
/// No word for this long: the ritual breaks.
pub const RITUAL_BREAK_SECS: u64 = 5 * 60;
/// Bonus for completing a ritual.
pub const RITUAL_CROWNS: u64 = 150;

/// Locations as (id, name, completed rituals needed), in unlock order. The id names the
/// background art (`public/sprites/locations/<id>.png`) and is what the save file stores.
pub const LOCATIONS: [(&str, &str, u32); 7] = [
    ("dorm", "Dorm room", 0),
    ("library", "Library", 3),
    ("alchemy", "Alchemy lab", 10),
    ("greenhouse", "Greenhouse", 20),
    ("tower", "Astronomy tower", 35),
    ("hall", "Great hall", 50),
    ("office", "Principal's office", 200),
];

/// A running ritual (on this PC only). Times are Unix seconds so it survives restarts.
#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ritual {
    pub started: u64,
    pub last_word: u64,
    pub words: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum RitualEnd {
    Completed { crowns: u64, words: u32 },
    Broken { words: u32 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum GameError {
    TierLocked,
    MaxLevel,
    NotEnoughCrowns,
    RitualRunning,
    NoRitual,
    Locked,
}

/// Commands report errors as text; this lets `?` turn a game error into one.
impl From<GameError> for String {
    fn from(e: GameError) -> String {
        format!("{e:?}")
    }
}

pub fn unix_now() -> u64 {
    unix_ms() / 1000
}

pub fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// Changes (this PC)
// ---------------------------------------------------------------------------------------------

/// This PC's hands on the game: the shared progress, this PC's id in it, and its ritual.
pub struct Game<'a> {
    pub p: &'a mut Progress,
    pub device: &'a str,
    pub ritual: &'a mut Option<Ritual>,
}

impl Game<'_> {
    /// Counts `n` real words on `day`: the day (with `active_ms` more writing time and the day's
    /// goal), the rank, Crowns, the ritual and the assignment. Returns the assignment they
    /// finished, if any. The student then waits for the next pick; words typed meanwhile still
    /// count for the day, the rank and Crowns.
    pub fn add_words(&mut self, n: u32, day: &str, active_ms: u64, goal: u32, now: u64) -> Option<Finished> {
        let rate = crowns_milli_per_word(self.p.level(Upgrade::Quill));
        let current = self.p.assignment.value;
        let d = self.p.device(self.device);
        let c = d.days.entry(day.to_string()).or_default();
        c.words += n;
        c.active_ms += active_ms;
        c.goal = goal;
        d.lifetime += n as u64;
        d.crowns_milli += n as i64 * rate;
        if let Some(cur) = current {
            *d.assignment_words.entry(cur.id).or_default() += n;
        }
        if let Some(r) = self.ritual.as_mut()
            && now < r.started + RITUAL_SECS {
                r.words += n;
                r.last_word = now;
            }
        self.p.refresh_goal_days();
        self.finish_due(day, now)
    }

    /// Finishes the current assignment once all devices' words together reach its size (after
    /// new words or a merge). Its grade comes from its id, so every PC rolls the same one.
    pub fn finish_due(&mut self, day: &str, now: u64) -> Option<Finished> {
        let cur = self.p.assignment.value?;
        if self.p.shelf.contains_key(&cur.id) {
            // Another device finished it.
            self.p.assignment.set(None, now * 1000, self.device);
            return None;
        }
        if self.p.assignment_words(cur.id) < cur.tier.words() {
            return None;
        }
        let grade = Grade::from_roll(roll(cur.id), self.p.level(Upgrade::Insight));
        let crowns = (cur.tier.base_payout() as f64 * grade.payout_multiplier()).round() as u64;
        let done = Finished { tier: cur.tier, subject: cur.subject, grade, crowns, day: day.to_string(), at: now };
        self.p.shelf.insert(cur.id, done.clone());
        self.p.assignment.set(None, now * 1000, self.device);
        Some(done)
    }

    /// Starts a new assignment. Words on the current one stay counted for the day, the rank
    /// and Crowns.
    pub fn start_assignment(&mut self, tier: Tier, subject: Subject, now_ms: u64) -> Result<(), GameError> {
        if self.p.level(Upgrade::Capacity) < tier.required_capacity() {
            return Err(GameError::TierLocked);
        }
        let id = new_id(self.device, now_ms);
        self.p.assignment.set(Some(Current { id, tier, subject }), now_ms, self.device);
        Ok(())
    }

    pub fn buy_upgrade(&mut self, upgrade: Upgrade) -> Result<u32, GameError> {
        let level = self.p.level(upgrade);
        let cost = upgrade.cost(level).ok_or(GameError::MaxLevel)?;
        if crowns(self.p) < cost as i64 {
            return Err(GameError::NotEnoughCrowns);
        }
        self.p.upgrades.insert((upgrade, level + 1));
        Ok(level + 1)
    }

    pub fn select_character(&mut self, id: &str, now_ms: u64) -> Result<(), GameError> {
        if !unlocked_characters(self.p).contains(&id) {
            return Err(GameError::Locked);
        }
        self.p.character.set(id.to_string(), now_ms, self.device);
        Ok(())
    }

    pub fn select_location(&mut self, id: &str, now_ms: u64) -> Result<(), GameError> {
        if !unlocked_locations(self.p).contains(&id) {
            return Err(GameError::Locked);
        }
        self.p.location.set(id.to_string(), now_ms, self.device);
        Ok(())
    }

    pub fn start_ritual(&mut self, now: u64) -> Result<(), GameError> {
        if self.ritual.is_some() {
            return Err(GameError::RitualRunning);
        }
        *self.ritual = Some(Ritual { started: now, last_word: now, words: 0 });
        Ok(())
    }

    /// Ends the ritual when its hour is up (completed) or after a too-long silence (broken).
    /// Safe to call at any interval: gaps are measured from the last word.
    pub fn check_ritual(&mut self, now: u64) -> Option<RitualEnd> {
        let r = self.ritual.clone()?;
        let end = r.started + RITUAL_SECS;
        let silent_until = now.min(end);
        let result = if silent_until.saturating_sub(r.last_word) >= RITUAL_BREAK_SECS {
            Some(RitualEnd::Broken { words: r.words })
        } else if now >= end {
            self.p.device(self.device).rituals += 1;
            Some(RitualEnd::Completed { crowns: RITUAL_CROWNS, words: r.words })
        } else {
            None
        };
        if result.is_some() {
            *self.ritual = None;
        }
        result
    }

    pub fn abandon_ritual(&mut self) -> Result<RitualEnd, GameError> {
        let r = self.ritual.take().ok_or(GameError::NoRitual)?;
        Ok(RitualEnd::Broken { words: r.words })
    }
}

/// A new assignment id: unique across devices (never 0, the first assignment's).
fn new_id(device: &str, now_ms: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (device, now_ms, std::time::Instant::now()).hash(&mut h);
    h.finish().max(1)
}

/// The grade roll for an assignment, in 0..1, from its id (splitmix64).
fn roll(id: u64) -> f64 {
    let mut z = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// Finished Essay-or-larger assignments in this subject.
pub fn mastery(p: &Progress, subject: Subject) -> u32 {
    p.shelf.values().filter(|f| f.subject == subject && f.tier.counts_for_mastery()).count() as u32
}

pub fn unlocked_characters(p: &Progress) -> Vec<&'static str> {
    let mut out = vec!["apprentice"];
    out.extend(Subject::ALL.iter().filter(|s| mastery(p, **s) >= MASTERY_FOR_CHARACTER).filter_map(|s| s.character()));
    out
}

pub fn unlocked_locations(p: &Progress) -> Vec<&'static str> {
    let rituals = p.rituals();
    LOCATIONS.iter().filter(|l| rituals >= l.2).map(|l| l.0).collect()
}

/// What the windows need to show progression.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub crowns: u64,
    pub rank: usize,
    pub rank_name: &'static str,
    /// Lifetime words needed for the next rank (None at Pinnacle).
    pub next_rank_at: Option<u64>,
    pub rank_from: u64,
    pub assignment: Option<AssignmentView>,
    pub upgrades: Upgrades,
    pub ritual: Option<Ritual>,
    pub rituals_completed: u32,
    pub character: String,
    pub location: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentView {
    pub tier: Tier,
    pub subject: Subject,
    pub words: u32,
    pub target: u32,
}

pub fn view(p: &Progress, ritual: &Option<Ritual>) -> GameView {
    let rank = rank_index(p.lifetime());
    // A choice that isn't (or is no longer) unlocked shows the start character and room.
    let pick = |chosen: &str, unlocked: Vec<&'static str>, start: &str| if unlocked.contains(&chosen) { chosen.to_string() } else { start.to_string() };
    GameView {
        crowns: crowns(p).max(0) as u64,
        rank,
        rank_name: RANKS[rank].0,
        next_rank_at: RANKS.get(rank + 1).map(|r| r.1),
        rank_from: RANKS[rank].1,
        assignment: p.assignment.value.map(|a| AssignmentView {
            tier: a.tier,
            subject: a.subject,
            words: p.assignment_words(a.id).min(a.tier.words()),
            target: a.tier.words(),
        }),
        upgrades: p.levels(),
        ritual: ritual.clone(),
        rituals_completed: p.rituals(),
        character: pick(&p.character.value, unlocked_characters(p), "apprentice"),
        location: pick(&p.location.value, unlocked_locations(p), "dorm"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pc {
        p: Progress,
        ritual: Option<Ritual>,
        id: &'static str,
    }

    impl Pc {
        fn new(id: &'static str) -> Self {
            Self { p: Progress::default(), ritual: None, id }
        }
        fn game(&mut self) -> Game<'_> {
            Game { p: &mut self.p, device: self.id, ritual: &mut self.ritual }
        }
        fn words(&mut self, n: u32) -> Option<Finished> {
            self.game().add_words(n, "2026-12-08", 0, 500, 1_000)
        }
        fn crowns(&self) -> i64 {
            crowns(&self.p)
        }
        fn earn(&mut self, crowns: i64) {
            self.p.device(self.id).crowns_milli += crowns * 1000;
        }
    }

    #[test]
    fn ranks_follow_lifetime_words() {
        assert_eq!(RANKS[rank_index(0)].0, "Apprentice");
        assert_eq!(RANKS[rank_index(19_999)].0, "Apprentice");
        assert_eq!(RANKS[rank_index(20_000)].0, "Mage");
        assert_eq!(RANKS[rank_index(10_000_000)].0, "Pinnacle mage");
    }

    #[test]
    fn words_fill_the_assignment_one_to_one() {
        let mut pc = Pc::new("a");
        assert!(pc.words(299).is_none());
        assert_eq!(view(&pc.p, &None).assignment.unwrap().words, 299);
        assert!(pc.words(1).is_some());
    }

    #[test]
    fn finished_assignment_waits_for_the_next_pick() {
        let mut pc = Pc::new("a");
        assert!(pc.words(700).is_some());
        assert!(pc.p.assignment.value.is_none());
        assert_eq!(pc.p.shelf.len(), 1);
        // words keep earning Crowns while nothing is assigned
        let before = pc.crowns();
        assert!(pc.words(100).is_none());
        assert_eq!(pc.crowns(), before + 10);
    }

    #[test]
    fn crowns_accumulate_fractions() {
        let mut pc = Pc::new("a");
        for _ in 0..25 {
            pc.words(1);
        }
        assert_eq!(pc.crowns(), 2); // 25 * 0.1 = 2.5
    }

    #[test]
    fn quill_increases_crowns_but_never_words() {
        let mut pc = Pc::new("a");
        pc.p.upgrades.extend((1..=4).map(|l| (Upgrade::Quill, l)));
        pc.earn(pc.p.spent() as i64); // as if the upgrades were paid for
        pc.words(100);
        assert_eq!(view(&pc.p, &None).assignment.unwrap().words, 100);
        assert_eq!(pc.crowns(), 20); // x2
    }

    #[test]
    fn bigger_tiers_need_capacity() {
        let mut pc = Pc::new("a");
        assert_eq!(pc.game().start_assignment(Tier::Essay, Subject::Evocation, 1), Err(GameError::TierLocked));
        pc.p.upgrades.insert((Upgrade::Capacity, 1));
        assert_eq!(pc.game().start_assignment(Tier::Essay, Subject::Evocation, 1), Ok(()));
    }

    #[test]
    fn upgrades_cost_crowns() {
        let mut pc = Pc::new("a");
        assert_eq!(pc.game().buy_upgrade(Upgrade::Quill), Err(GameError::NotEnoughCrowns));
        pc.earn(100);
        assert_eq!(pc.game().buy_upgrade(Upgrade::Quill), Ok(1));
        assert_eq!(pc.crowns(), 0);
        pc.p.upgrades.extend((1..=5).map(|l| (Upgrade::Capacity, l)));
        assert_eq!(pc.game().buy_upgrade(Upgrade::Capacity), Err(GameError::MaxLevel));
    }

    #[test]
    fn the_same_upgrade_bought_on_two_offline_pcs_is_refunded() {
        let mut a = Pc::new("a");
        a.earn(150);
        let mut b = Pc { p: a.p.clone(), ritual: None, id: "b" };
        assert_eq!(a.game().buy_upgrade(Upgrade::Quill), Ok(1));
        assert_eq!(b.game().buy_upgrade(Upgrade::Quill), Ok(1));
        a.p.merge(&b.p);
        assert_eq!(a.p.level(Upgrade::Quill), 1);
        assert_eq!(a.crowns(), 50, "paid once");
    }

    #[test]
    fn an_assignment_split_over_two_offline_pcs_finishes_after_the_merge() {
        let mut a = Pc::new("a");
        let mut b = Pc::new("b");
        assert!(a.words(200).is_none());
        assert!(b.words(200).is_none());
        a.p.merge(&b.p);
        let done = a.game().finish_due("2026-12-08", 2_000).expect("400 of 300 words");
        // The other PC rolls the same grade for it.
        b.p.merge(&a.p);
        b.p.shelf.clear();
        b.p.assignment.value = Some(progress::FIRST_ASSIGNMENT);
        assert_eq!(b.game().finish_due("2026-12-08", 2_000).unwrap().grade, done.grade);
    }

    #[test]
    fn a_pc_that_missed_the_finish_moves_on_after_the_merge() {
        let mut a = Pc::new("a");
        let mut b = Pc::new("b");
        a.words(300);
        b.p.merge(&a.p);
        assert_eq!(b.game().finish_due("2026-12-08", 3_000), None);
        assert!(b.p.assignment.value.is_none());
    }

    #[test]
    fn only_unlocked_characters_and_locations_can_be_chosen() {
        let mut pc = Pc::new("a");
        assert_eq!(pc.game().select_character("aster", 1), Err(GameError::Locked));
        assert_eq!(pc.game().select_location("library", 1), Err(GameError::Locked));
        pc.p.device("a").rituals = 3;
        assert_eq!(pc.game().select_location("library", 1), Ok(()));
        assert_eq!(view(&pc.p, &None).location, "library");
        // A choice naming something locked falls back to the start room and character.
        pc.p.location.value = "office".into();
        pc.p.character.value = "aster".into();
        let v = view(&pc.p, &None);
        assert_eq!((v.character.as_str(), v.location.as_str()), ("apprentice", "dorm"));
    }

    #[test]
    fn characters_unlock_through_subject_mastery() {
        let mut pc = Pc::new("a");
        pc.p.upgrades.insert((Upgrade::Capacity, 1));
        for i in 0..5 {
            assert!(!unlocked_characters(&pc.p).contains(&"oliv"));
            pc.game().start_assignment(Tier::Essay, Subject::Evocation, 10 + i).unwrap();
            assert!(pc.words(3_000).is_some());
        }
        assert!(unlocked_characters(&pc.p).contains(&"oliv"));
    }

    #[test]
    fn ritual_completes_after_an_hour_of_writing() {
        let mut pc = Pc::new("a");
        pc.game().start_ritual(1000).unwrap();
        for t in (1000..1000 + RITUAL_SECS).step_by(60) {
            pc.game().add_words(5, "d", 0, 500, t);
            assert_eq!(pc.game().check_ritual(t), None);
        }
        let end = pc.game().check_ritual(1000 + RITUAL_SECS + 5);
        assert!(matches!(end, Some(RitualEnd::Completed { crowns: RITUAL_CROWNS, .. })));
        assert_eq!(pc.p.rituals(), 1);
        assert!(pc.ritual.is_none());
    }

    #[test]
    fn ritual_breaks_after_five_silent_minutes() {
        let mut pc = Pc::new("a");
        pc.game().start_ritual(0).unwrap();
        pc.game().add_words(3, "d", 0, 500, 100);
        assert_eq!(pc.game().check_ritual(100 + RITUAL_BREAK_SECS - 1), None);
        assert!(matches!(pc.game().check_ritual(100 + RITUAL_BREAK_SECS), Some(RitualEnd::Broken { words: 3 })));
        assert_eq!(pc.p.rituals(), 0);
    }

    #[test]
    fn silence_at_the_very_end_still_counts() {
        let mut pc = Pc::new("a");
        pc.game().start_ritual(0).unwrap();
        pc.game().add_words(1, "d", 0, 500, RITUAL_SECS - 200); // quiet for the last 200 s: fine
        assert!(matches!(pc.game().check_ritual(RITUAL_SECS + 1000), Some(RitualEnd::Completed { .. })));
        pc.game().start_ritual(10_000).unwrap();
        pc.game().add_words(1, "d", 0, 500, 10_000 + RITUAL_SECS - 400); // quiet for the last 400 s: broken
        assert!(matches!(pc.game().check_ritual(10_000 + RITUAL_SECS + 10), Some(RitualEnd::Broken { .. })));
    }

    #[test]
    fn only_one_ritual_at_a_time() {
        let mut pc = Pc::new("a");
        pc.game().start_ritual(0).unwrap();
        assert_eq!(pc.game().start_ritual(5), Err(GameError::RitualRunning));
        assert!(pc.game().abandon_ritual().is_ok());
        assert_eq!(pc.game().abandon_ritual(), Err(GameError::NoRitual));
    }

    #[test]
    fn grade_rolls_spread_over_the_range() {
        let rolls: Vec<f64> = (1..2000u64).map(roll).collect();
        assert!(rolls.iter().all(|r| (0.0..1.0).contains(r)));
        let low = rolls.iter().filter(|r| **r < 0.45).count();
        assert!((700..1100).contains(&low), "{low}");
    }
}
