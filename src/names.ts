// Display names (all wording shown in the app lives here).

import type { Grade, Subject, Tier, Upgrade } from "./api";

export const TIERS: Tier[] = ["lessonNotes", "homeworkScroll", "essay", "spellTreatise", "spellbook", "grimoire", "magnumOpus"];

export const TIER_NAME: Record<Tier, string> = {
  lessonNotes: "LESSON NOTES",
  homeworkScroll: "HOMEWORK SCROLL",
  essay: "ESSAY",
  spellTreatise: "SPELL TREATISE",
  spellbook: "SPELLBOOK",
  grimoire: "GRIMOIRE",
  magnumOpus: "MAGNUM OPUS",
};

export const TIER_WORDS: Record<Tier, number> = {
  lessonNotes: 300,
  homeworkScroll: 1_000,
  essay: 3_000,
  spellTreatise: 10_000,
  spellbook: 30_000,
  grimoire: 80_000,
  magnumOpus: 200_000,
};

export const TIER_CAPACITY: Record<Tier, number> = {
  lessonNotes: 0,
  homeworkScroll: 0,
  essay: 1,
  spellTreatise: 2,
  spellbook: 3,
  grimoire: 4,
  magnumOpus: 5,
};

export const SUBJECTS: Subject[] = [
  "abjuration", "alchemy", "conjuration", "divination", "enchantment",
  "evocation", "illusion", "necromancy", "sorcery", "transmutation",
];

export const SUBJECT_NAME = (s: Subject) => s.toUpperCase();

export const GRADE_NAME: Record<Grade, string> = {
  passable: "PASSABLE",
  good: "GOOD",
  excellent: "EXCELLENT",
  outstanding: "OUTSTANDING",
};

export const UPGRADES: Upgrade[] = ["quill", "insight", "capacity"];

export const UPGRADE_INFO: Record<Upgrade, { short: string; name: string; text: string; max: number }> = {
  quill: { short: "QUILL", name: "ENCHANTED QUILL", text: "MORE CROWNS FOR EVERY WORD YOU WRITE.", max: 10 },
  insight: { short: "INSIGHT", name: "INSIGHT", text: "BETTER GRADES, SO BIGGER PAYOUTS.", max: 10 },
  capacity: { short: "CAPACITY", name: "ARCANE CAPACITY", text: "UNLOCKS BIGGER ASSIGNMENTS.", max: 5 },
};

export interface CharacterInfo {
  id: string;
  short: string;
  name: string;
  subject: Subject | null;
}

export const CHARACTERS: CharacterInfo[] = [
  { id: "apprentice", short: "APPRENTICE", name: "THE APPRENTICE", subject: null },
  { id: "aster", short: "ASTER", name: "ASTER LYSANDER VAELORIAN", subject: "sorcery" },
  { id: "lilian", short: "LILIAN", name: "LILIAN VANCE", subject: "conjuration" },
  { id: "oliv", short: "OLIV", name: "OLIV", subject: "evocation" },
  { id: "bela", short: "BELA", name: "BELA GAN'KIBBREDA", subject: "alchemy" },
  { id: "aman", short: "AMAN", name: "AMAN GAN'KIBBREDA", subject: "transmutation" },
];

export const MASTERY_FOR_CHARACTER = 5;

/** Crowns per word at a Quill level (mirrors game.rs). */
export const crownsPerWord = (quill: number) => 0.1 * (1 + 0.25 * quill);
