// Display names for the game's ids (tiers, subjects, grades, upgrades, characters). The rules
// themselves (words per tier, prices, levels) come from the core with get_game.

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

export const UPGRADE_INFO: Record<Upgrade, { short: string; name: string; text: string }> = {
  quill: { short: "QUILL", name: "ENCHANTED QUILL", text: "MORE CROWNS FOR EVERY WORD YOU WRITE." },
  insight: { short: "INSIGHT", name: "INSIGHT", text: "BETTER GRADES, SO BIGGER PAYOUTS." },
  capacity: { short: "CAPACITY", name: "ARCANE CAPACITY", text: "UNLOCKS BIGGER ASSIGNMENTS." },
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
