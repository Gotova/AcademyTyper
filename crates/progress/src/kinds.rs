//! The game's kinds of things (assignment sizes, subjects, grades, upgrades) with their tables.
//! The rules that use them (Crowns per word, grade rolls, rituals) stay in the PC app.

use serde::{Deserialize, Serialize};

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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Grade {
    Passable,
    Good,
    Excellent,
    Outstanding,
}

impl Grade {
    pub fn payout_multiplier(self) -> f64 {
        match self {
            Grade::Passable => 0.8,
            Grade::Good => 1.0,
            Grade::Excellent => 1.3,
            Grade::Outstanding => 1.7,
        }
    }

    /// `roll` in 0..1; every Insight level shifts the odds toward better grades.
    pub fn from_roll(roll: f64, insight: u32) -> Self {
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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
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
    pub const ALL: [Upgrade; 3] = [Upgrade::Quill, Upgrade::Insight, Upgrade::Capacity];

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
            Upgrade::Quill => pow_round(100.0, 2.2, level),
            Upgrade::Insight => pow_round(150.0, 2.3, level),
            Upgrade::Capacity => [250, 1_000, 4_000, 15_000, 50_000][level as usize],
        })
    }
}

/// `base * factor^n`, rounded (no_std has no powi).
fn pow_round(base: f64, factor: f64, n: u32) -> u64 {
    let mut v = base;
    for _ in 0..n {
        v *= factor;
    }
    (v + 0.5) as u64
}

/// Upgrade levels, as the windows and the display show them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_match_the_old_powi_ones() {
        // The values the app had with f64::powi.
        assert_eq!(Upgrade::Quill.cost(0), Some(100));
        assert_eq!(Upgrade::Quill.cost(4), Some(2343));
        assert_eq!(Upgrade::Insight.cost(9), Some(270_173));
        assert_eq!(Upgrade::Capacity.cost(5), None);
    }

    #[test]
    fn insight_improves_grades() {
        assert_eq!(Grade::from_roll(0.3, 0), Grade::Passable);
        assert_eq!(Grade::from_roll(0.3, 7), Grade::Excellent);
        assert_eq!(Grade::from_roll(0.99, 10), Grade::Outstanding);
    }
}
