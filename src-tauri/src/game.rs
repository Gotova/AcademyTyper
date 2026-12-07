//! Progression rules: ranks, assignments, grades, Crowns and upgrades.
//!
//! Words are never changed by anything here. Every typed word counts 1:1 toward the active
//! assignment and the rank. Upgrades only change Crowns (and which assignment sizes exist).
//! All balance numbers live in this file as constants so they're easy to tune.

use serde::{Deserialize, Serialize};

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

// ---------------------------------------------------------------------------------------------
// Assignments
// ---------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    LessonNotes,
    HomeworkScroll,
    Essay,
    SpellTreatise,
    Spellbook,
    Grimoire,
    MagnumOpus,
}

impl Tier {
    pub const ALL: [Tier; 7] = [
        Tier::LessonNotes,
        Tier::HomeworkScroll,
        Tier::Essay,
        Tier::SpellTreatise,
        Tier::Spellbook,
        Tier::Grimoire,
        Tier::MagnumOpus,
    ];

    pub fn words(self) -> u32 {
        match self {
            Tier::LessonNotes => 300,
            Tier::HomeworkScroll => 1_000,
            Tier::Essay => 3_000,
            Tier::SpellTreatise => 10_000,
            Tier::Spellbook => 30_000,
            Tier::Grimoire => 80_000,
            Tier::MagnumOpus => 200_000,
        }
    }

    /// Arcane Capacity level needed to start this tier.
    pub fn required_capacity(self) -> u32 {
        match self {
            Tier::LessonNotes | Tier::HomeworkScroll => 0,
            Tier::Essay => 1,
            Tier::SpellTreatise => 2,
            Tier::Spellbook => 3,
            Tier::Grimoire => 4,
            Tier::MagnumOpus => 5,
        }
    }

    /// Crowns paid for a "Good" grade.
    pub fn base_payout(self) -> u64 {
        match self {
            Tier::LessonNotes => 20,
            Tier::HomeworkScroll => 60,
            Tier::Essay => 200,
            Tier::SpellTreatise => 700,
            Tier::Spellbook => 2_200,
            Tier::Grimoire => 6_000,
            Tier::MagnumOpus => 16_000,
        }
    }

    /// Counts toward subject mastery (character unlocks).
    pub fn counts_for_mastery(self) -> bool {
        self >= Tier::Essay
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Subject {
    Abjuration,
    Alchemy,
    Conjuration,
    Divination,
    Enchantment,
    Evocation,
    Illusion,
    Necromancy,
    Sorcery,
    Transmutation,
}

impl Subject {
    pub const ALL: [Subject; 10] = [
        Subject::Abjuration,
        Subject::Alchemy,
        Subject::Conjuration,
        Subject::Divination,
        Subject::Enchantment,
        Subject::Evocation,
        Subject::Illusion,
        Subject::Necromancy,
        Subject::Sorcery,
        Subject::Transmutation,
    ];

    /// The character this subject unlocks, if any (otherwise it unlocks decorations).
    pub fn character(self) -> Option<&'static str> {
        match self {
            Subject::Sorcery => Some("aster"),
            Subject::Conjuration => Some("lilian"),
            Subject::Evocation => Some("oliv"),
            Subject::Alchemy => Some("bela"),
            Subject::Transmutation => Some("aman"),
            _ => None,
        }
    }
}

/// Finished Essay-or-larger assignments in a subject needed to unlock its character.
pub const MASTERY_FOR_CHARACTER: u32 = 5;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Grade {
    Passable,
    Good,
    Excellent,
    Outstanding,
}

impl Grade {
    fn payout_multiplier(self) -> f64 {
        match self {
            Grade::Passable => 0.8,
            Grade::Good => 1.0,
            Grade::Excellent => 1.3,
            Grade::Outstanding => 1.7,
        }
    }

    /// `roll` in 0..1; every Insight level shifts the odds toward better grades.
    fn from_roll(roll: f64, insight: u32) -> Self {
        let score = roll + insight as f64 * 0.08;
        if score < 0.45 {
            Grade::Passable
        } else if score < 0.8 {
            Grade::Good
        } else if score < 1.05 {
            Grade::Excellent
        } else {
            Grade::Outstanding
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub tier: Tier,
    pub subject: Subject,
    pub words: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finished {
    pub tier: Tier,
    pub subject: Subject,
    pub grade: Grade,
    pub crowns: u64,
    /// Day key ("YYYY-MM-DD") it was finished on.
    pub day: String,
}

// ---------------------------------------------------------------------------------------------
// Crowns and upgrades
// ---------------------------------------------------------------------------------------------

const BASE_CROWNS_PER_WORD: f64 = 0.1;
const QUILL_BONUS_PER_LEVEL: f64 = 0.25;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Upgrade {
    /// More Crowns per word.
    Quill,
    /// Better grades, so bigger payouts.
    Insight,
    /// Unlocks bigger assignment tiers.
    Capacity,
}

impl Upgrade {
    pub fn max_level(self) -> u32 {
        match self {
            Upgrade::Quill | Upgrade::Insight => 10,
            Upgrade::Capacity => 5,
        }
    }

    /// Price of going from `level` to `level + 1`, or None at the maximum.
    pub fn cost(self, level: u32) -> Option<u64> {
        if level >= self.max_level() {
            return None;
        }
        Some(match self {
            Upgrade::Quill => (100.0 * 2.2f64.powi(level as i32)).round() as u64,
            Upgrade::Insight => (150.0 * 2.3f64.powi(level as i32)).round() as u64,
            Upgrade::Capacity => [250, 1_000, 4_000, 15_000, 50_000][level as usize],
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Upgrades {
    pub quill: u32,
    pub insight: u32,
    pub capacity: u32,
}

impl Upgrades {
    pub fn level(&self, u: Upgrade) -> u32 {
        match u {
            Upgrade::Quill => self.quill,
            Upgrade::Insight => self.insight,
            Upgrade::Capacity => self.capacity,
        }
    }

    fn level_mut(&mut self, u: Upgrade) -> &mut u32 {
        match u {
            Upgrade::Quill => &mut self.quill,
            Upgrade::Insight => &mut self.insight,
            Upgrade::Capacity => &mut self.capacity,
        }
    }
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

/// A running ritual. Times are Unix seconds so it survives restarts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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

// ---------------------------------------------------------------------------------------------
// Game state
// ---------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GameState {
    pub crowns: u64,
    /// Fraction of a Crown not paid out yet (Crowns per word are fractional).
    pub crown_fraction: f64,
    pub assignment: Option<Assignment>,
    /// Every finished assignment, oldest first.
    pub shelf: Vec<Finished>,
    pub upgrades: Upgrades,
    /// Completed one-hour focus rituals (unlock locations).
    pub rituals_completed: u32,
    /// The ritual in progress, if any.
    pub ritual: Option<Ritual>,
    /// The character at the desk and the room shown (ids; both must be unlocked).
    pub character: String,
    pub location: String,
    /// State of the small random generator used for grades.
    pub rng: u64,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            crowns: 0,
            crown_fraction: 0.0,
            assignment: Some(Assignment { tier: Tier::LessonNotes, subject: Subject::Sorcery, words: 0 }),
            shelf: Vec::new(),
            upgrades: Upgrades::default(),
            rituals_completed: 0,
            ritual: None,
            character: "apprentice".into(),
            location: "dorm".into(),
            rng: 0x2545_F491_4F6C_DD1D,
        }
    }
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

/// Crowns per word at a Quill level.
pub fn crowns_per_word_at(quill: u32) -> f64 {
    BASE_CROWNS_PER_WORD * (1.0 + QUILL_BONUS_PER_LEVEL * quill as f64)
}

impl GameState {
    pub fn start_ritual(&mut self, now: u64) -> Result<(), GameError> {
        if self.ritual.is_some() {
            return Err(GameError::RitualRunning);
        }
        self.ritual = Some(Ritual { started: now, last_word: now, words: 0 });
        Ok(())
    }

    /// Words typed during a ritual keep it alive.
    pub fn ritual_words(&mut self, n: u32, now: u64) {
        if let Some(r) = self.ritual.as_mut()
            && now < r.started + RITUAL_SECS {
                r.words += n;
                r.last_word = now;
            }
    }

    /// Ends the ritual when its hour is up (completed) or after a too-long silence (broken).
    /// Safe to call at any interval: gaps are measured from the last word.
    pub fn check_ritual(&mut self, now: u64) -> Option<RitualEnd> {
        let r = self.ritual.clone()?;
        let end = r.started + RITUAL_SECS;
        let silent_until = now.min(end);
        let end = if silent_until.saturating_sub(r.last_word) >= RITUAL_BREAK_SECS {
            Some(RitualEnd::Broken { words: r.words })
        } else if now >= end {
            self.rituals_completed += 1;
            self.crowns += RITUAL_CROWNS;
            Some(RitualEnd::Completed { crowns: RITUAL_CROWNS, words: r.words })
        } else {
            None
        };
        if end.is_some() {
            self.ritual = None;
        }
        end
    }

    pub fn abandon_ritual(&mut self) -> Result<RitualEnd, GameError> {
        let r = self.ritual.take().ok_or(GameError::NoRitual)?;
        Ok(RitualEnd::Broken { words: r.words })
    }
}

impl GameState {
    pub fn crowns_per_word(&self) -> f64 {
        crowns_per_word_at(self.upgrades.quill)
    }

    /// Counts `n` real words: earns Crowns and fills the active assignment. A finished
    /// assignment goes on the shelf and the student waits for the next one to be picked; words
    /// typed meanwhile still count for the day, the rank and Crowns.
    pub fn add_words(&mut self, n: u32, day: &str) -> Option<Finished> {
        let earned = n as f64 * self.crowns_per_word() + self.crown_fraction;
        self.crowns += earned.floor() as u64;
        self.crown_fraction = earned.fract();

        let a = self.assignment.as_mut()?;
        let target = a.tier.words();
        a.words = (a.words + n).min(target);
        if a.words < target {
            return None;
        }
        let (tier, subject) = (a.tier, a.subject);
        self.assignment = None;
        let grade = Grade::from_roll(self.next_random(), self.upgrades.insight);
        let crowns = (tier.base_payout() as f64 * grade.payout_multiplier()).round() as u64;
        self.crowns += crowns;
        let done = Finished { tier, subject, grade, crowns, day: day.to_string() };
        self.shelf.push(done.clone());
        Some(done)
    }

    /// Starts a new assignment. Progress on the current one is dropped (its words still
    /// counted for the day, the rank and Crowns).
    pub fn start_assignment(&mut self, tier: Tier, subject: Subject) -> Result<(), GameError> {
        if self.upgrades.capacity < tier.required_capacity() {
            return Err(GameError::TierLocked);
        }
        self.assignment = Some(Assignment { tier, subject, words: 0 });
        Ok(())
    }

    pub fn buy_upgrade(&mut self, upgrade: Upgrade) -> Result<u32, GameError> {
        let level = self.upgrades.level(upgrade);
        let cost = upgrade.cost(level).ok_or(GameError::MaxLevel)?;
        if self.crowns < cost {
            return Err(GameError::NotEnoughCrowns);
        }
        self.crowns -= cost;
        *self.upgrades.level_mut(upgrade) += 1;
        Ok(level + 1)
    }

    /// Finished Essay-or-larger assignments in this subject.
    pub fn mastery(&self, subject: Subject) -> u32 {
        self.shelf.iter().filter(|f| f.subject == subject && f.tier.counts_for_mastery()).count() as u32
    }

    pub fn unlocked_characters(&self) -> Vec<&'static str> {
        let mut out = vec!["apprentice"];
        out.extend(
            Subject::ALL
                .iter()
                .filter(|s| self.mastery(**s) >= MASTERY_FOR_CHARACTER)
                .filter_map(|s| s.character()),
        );
        out
    }

    pub fn unlocked_locations(&self) -> Vec<&'static str> {
        LOCATIONS.iter().filter(|l| self.rituals_completed >= l.2).map(|l| l.0).collect()
    }

    pub fn select_character(&mut self, id: &str) -> Result<(), GameError> {
        if !self.unlocked_characters().contains(&id) {
            return Err(GameError::Locked);
        }
        self.character = id.to_string();
        Ok(())
    }

    pub fn select_location(&mut self, id: &str) -> Result<(), GameError> {
        if !self.unlocked_locations().contains(&id) {
            return Err(GameError::Locked);
        }
        self.location = id.to_string();
        Ok(())
    }

    /// The chosen character and room, falling back to the start ones if a save names
    /// something that isn't (or is no longer) unlocked.
    fn shown(&self) -> (String, String) {
        let c = if self.unlocked_characters().contains(&self.character.as_str()) { &self.character } else { "apprentice" };
        let l = if self.unlocked_locations().contains(&self.location.as_str()) { &self.location } else { "dorm" };
        (c.to_string(), l.to_string())
    }

    /// xorshift64*: plenty for grade rolls, and it keeps the save file deterministic.
    fn next_random(&mut self) -> f64 {
        let mut x = self.rng.max(1);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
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

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentView {
    pub tier: Tier,
    pub subject: Subject,
    pub words: u32,
    pub target: u32,
}

impl GameState {
    pub fn view(&self, lifetime_words: u64) -> GameView {
        let rank = rank_index(lifetime_words);
        let (character, location) = self.shown();
        GameView {
            crowns: self.crowns,
            rank,
            rank_name: RANKS[rank].0,
            next_rank_at: RANKS.get(rank + 1).map(|r| r.1),
            rank_from: RANKS[rank].1,
            assignment: self.assignment.as_ref().map(|a| AssignmentView {
                tier: a.tier,
                subject: a.subject,
                words: a.words,
                target: a.tier.words(),
            }),
            upgrades: self.upgrades.clone(),
            ritual: self.ritual.clone(),
            rituals_completed: self.rituals_completed,
            character,
            location,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_follow_lifetime_words() {
        assert_eq!(RANKS[rank_index(0)].0, "Apprentice");
        assert_eq!(RANKS[rank_index(19_999)].0, "Apprentice");
        assert_eq!(RANKS[rank_index(20_000)].0, "Mage");
        assert_eq!(RANKS[rank_index(10_000_000)].0, "Pinnacle mage");
    }

    #[test]
    fn words_fill_the_assignment_one_to_one() {
        let mut g = GameState::default();
        assert!(g.add_words(299, "d").is_none());
        assert_eq!(g.assignment.as_ref().unwrap().words, 299);
        assert!(g.add_words(1, "d").is_some());
    }

    #[test]
    fn finished_assignment_waits_for_the_next_pick() {
        let mut g = GameState::default();
        assert!(g.add_words(700, "d").is_some());
        assert!(g.assignment.is_none());
        assert_eq!(g.shelf.len(), 1);
        // words keep earning Crowns while nothing is assigned
        let before = g.crowns;
        assert!(g.add_words(100, "d").is_none());
        assert_eq!(g.crowns, before + 10);
    }

    #[test]
    fn crowns_accumulate_fractions() {
        let mut g = GameState::default();
        g.assignment = None;
        for _ in 0..25 {
            g.add_words(1, "d");
        }
        assert_eq!(g.crowns, 2); // 25 * 0.1 = 2.5
        assert!((g.crown_fraction - 0.5).abs() < 1e-9);
    }

    #[test]
    fn quill_increases_crowns_but_never_words() {
        let mut g = GameState::default();
        g.upgrades.quill = 4; // x2
        g.add_words(100, "d");
        assert_eq!(g.assignment.as_ref().unwrap().words, 100);
        assert_eq!(g.crowns, 20);
    }

    #[test]
    fn bigger_tiers_need_capacity() {
        let mut g = GameState::default();
        assert_eq!(g.start_assignment(Tier::Essay, Subject::Evocation), Err(GameError::TierLocked));
        g.upgrades.capacity = 1;
        assert_eq!(g.start_assignment(Tier::Essay, Subject::Evocation), Ok(()));
    }

    #[test]
    fn upgrades_cost_crowns() {
        let mut g = GameState::default();
        assert_eq!(g.buy_upgrade(Upgrade::Quill), Err(GameError::NotEnoughCrowns));
        g.crowns = 100;
        assert_eq!(g.buy_upgrade(Upgrade::Quill), Ok(1));
        assert_eq!(g.crowns, 0);
        g.upgrades.capacity = 5;
        assert_eq!(g.buy_upgrade(Upgrade::Capacity), Err(GameError::MaxLevel));
    }

    #[test]
    fn insight_improves_grades() {
        assert_eq!(Grade::from_roll(0.3, 0), Grade::Passable);
        assert_eq!(Grade::from_roll(0.3, 7), Grade::Excellent);
        assert_eq!(Grade::from_roll(0.99, 10), Grade::Outstanding);
    }

    #[test]
    fn only_unlocked_characters_and_locations_can_be_chosen() {
        let mut g = GameState::default();
        assert_eq!(g.select_character("aster"), Err(GameError::Locked));
        assert_eq!(g.select_location("library"), Err(GameError::Locked));
        g.rituals_completed = 3;
        assert_eq!(g.select_location("library"), Ok(()));
        assert_eq!(g.view(0).location, "library");
        // A save naming something locked falls back to the start room and character.
        g.location = "office".into();
        g.character = "aster".into();
        let v = g.view(0);
        assert_eq!((v.character.as_str(), v.location.as_str()), ("apprentice", "dorm"));
    }

    #[test]
    fn characters_unlock_through_subject_mastery() {
        let mut g = GameState::default();
        g.upgrades.capacity = 1;
        for _ in 0..4 {
            g.start_assignment(Tier::Essay, Subject::Evocation).unwrap();
            g.add_words(3_000, "d");
        }
        assert!(!g.unlocked_characters().contains(&"oliv"));
        g.start_assignment(Tier::Essay, Subject::Evocation).unwrap();
        g.add_words(3_000, "d");
        assert!(g.unlocked_characters().contains(&"oliv"));
    }

    #[test]
    fn ritual_completes_after_an_hour_of_writing() {
        let mut g = GameState::default();
        g.start_ritual(1000).unwrap();
        for t in (1000..1000 + RITUAL_SECS).step_by(60) {
            g.ritual_words(5, t);
            assert_eq!(g.check_ritual(t), None);
        }
        let end = g.check_ritual(1000 + RITUAL_SECS + 5);
        assert!(matches!(end, Some(RitualEnd::Completed { crowns: RITUAL_CROWNS, .. })));
        assert_eq!(g.rituals_completed, 1);
        assert!(g.ritual.is_none());
    }

    #[test]
    fn ritual_breaks_after_five_silent_minutes() {
        let mut g = GameState::default();
        g.start_ritual(0).unwrap();
        g.ritual_words(3, 100);
        assert_eq!(g.check_ritual(100 + RITUAL_BREAK_SECS - 1), None);
        assert!(matches!(g.check_ritual(100 + RITUAL_BREAK_SECS), Some(RitualEnd::Broken { words: 3 })));
        assert_eq!(g.rituals_completed, 0);
    }

    #[test]
    fn silence_at_the_very_end_still_counts() {
        let mut g = GameState::default();
        g.start_ritual(0).unwrap();
        g.ritual_words(1, RITUAL_SECS - 200); // quiet for the last 200 s: fine
        assert!(matches!(g.check_ritual(RITUAL_SECS + 1000), Some(RitualEnd::Completed { .. })));
        g.start_ritual(10_000).unwrap();
        g.ritual_words(1, 10_000 + RITUAL_SECS - 400); // quiet for the last 400 s: broken
        assert!(matches!(g.check_ritual(10_000 + RITUAL_SECS + 10), Some(RitualEnd::Broken { .. })));
    }

    #[test]
    fn only_one_ritual_at_a_time() {
        let mut g = GameState::default();
        g.start_ritual(0).unwrap();
        assert_eq!(g.start_ritual(5), Err(GameError::RitualRunning));
        assert!(g.abandon_ritual().is_ok());
        assert_eq!(g.abandon_ritual(), Err(GameError::NoRitual));
    }

    #[test]
    fn old_saves_without_game_data_load() {
        let g: GameState = serde_json::from_str("{}").unwrap();
        assert_eq!(g.assignment.unwrap().tier, Tier::LessonNotes);
    }
}
