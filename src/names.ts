// Display names for the game's ids (tiers, subjects, grades, upgrades, characters). The rules
// themselves (words per tier, prices, levels) come from the core with get_game.

import type { Grade, Subject, Tier, Upgrade } from "./api";

export const TIERS: Tier[] = ["lessonNotes", "homeworkScroll", "essay", "spellTreatise", "spellbook", "grimoire", "magnumOpus"];

export const TIER_NAME: Record<Tier, string> = {
  lessonNotes: "Lesson notes",
  homeworkScroll: "Homework scroll",
  essay: "Essay",
  spellTreatise: "Spell treatise",
  spellbook: "Spellbook",
  grimoire: "Grimoire",
  magnumOpus: "Magnum opus",
};

export const SUBJECTS: Subject[] = [
  "abjuration", "alchemy", "conjuration", "divination", "enchantment",
  "evocation", "illusion", "necromancy", "sorcery", "transmutation",
];

export const SUBJECT_NAME = (s: Subject) => s[0].toUpperCase() + s.slice(1);

export const GRADE_NAME: Record<Grade, string> = {
  passable: "Passable",
  good: "Good",
  excellent: "Excellent",
  outstanding: "Outstanding",
};

export const UPGRADES: Upgrade[] = ["quill", "insight", "capacity"];

export const UPGRADE_INFO: Record<Upgrade, { short: string; name: string; text: string }> = {
  quill: { short: "Quill", name: "Enchanted quill", text: "More crowns for every word you write." },
  insight: { short: "Insight", name: "Insight", text: "Better grades, so bigger payouts." },
  capacity: { short: "Capacity", name: "Arcane capacity", text: "Unlocks bigger assignments." },
};

export interface CharacterInfo {
  id: string;
  short: string;
  name: string;
  subject: Subject | null;
}

export const CHARACTERS: CharacterInfo[] = [
  { id: "apprentice", short: "Apprentice", name: "The Apprentice", subject: null },
  { id: "aster", short: "Aster", name: "Aster Lysander Vaelorian", subject: "sorcery" },
  { id: "lilian", short: "Lilian", name: "Lilian Vance", subject: "conjuration" },
  { id: "oliv", short: "Oliv", name: "Oliv", subject: "evocation" },
  { id: "bela", short: "Bela", name: "Bela Gan'Kibbreda", subject: "alchemy" },
  { id: "aman", short: "Aman", name: "Aman Gan'Kibbreda", subject: "transmutation" },
];
