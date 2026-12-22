import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Mode = "full" | "mini" | "tray" | "book";

export interface Settings {
  mode: Mode;
  dailyGoal: number;
  dayRolloverHour: number;
  fullscreenAutoHide: boolean;
  paused: boolean;
  startWithWindows: boolean;
}

export type Tier = "lessonNotes" | "homeworkScroll" | "essay" | "spellTreatise" | "spellbook" | "grimoire" | "magnumOpus";
export type Subject =
  | "abjuration" | "alchemy" | "conjuration" | "divination" | "enchantment"
  | "evocation" | "illusion" | "necromancy" | "sorcery" | "transmutation";
export type Upgrade = "quill" | "insight" | "capacity";
export type Grade = "passable" | "good" | "excellent" | "outstanding";

export interface Upgrades {
  quill: number;
  insight: number;
  capacity: number;
}

export interface GameView {
  crowns: number;
  rank: number;
  rankName: string;
  nextRankAt: number | null;
  assignment: { tier: Tier; subject: Subject; words: number; target: number } | null;
  upgrades: Upgrades;
  /** Running focus ritual (times in Unix seconds), or null. */
  ritual: Ritual | null;
  ritualsCompleted: number;
  /** Character at the desk and room shown (ids, always unlocked ones). */
  character: string;
  location: string;
}

export interface Ritual {
  started: number;
  lastWord: number;
  words: number;
}

export type RitualEnd =
  | { outcome: "completed"; crowns: number; words: number; ritual: RitualInfo }
  | { outcome: "broken"; words: number };

/** A completed ritual: what it collected and the numbers worked out from it (by the core). */
export interface RitualInfo {
  /** Which completed ritual it was. */
  number: number;
  /** Unix seconds it started, and how long it ran. */
  started: number;
  seconds: number;
  words: number;
  /** Words in each minute. */
  perMinute: number[];
  keys: number;
  corrections: number;
  letters: number;
  activeSecs: number;
  pauses: number;
  longestPause: number;
  longestFlow: number;
  crowns: number;
  assignmentWords: number;
  finished: number;
  character: string;
  location: string;
  wpm: number;
  bestMinute: number;
  bestFive: number;
  correctionPercent: number;
  wordLengthTenths: number;
  /** The record it set, if any. */
  best: "words" | "bestMinute" | "longestFlow" | null;
}

export interface Finished {
  tier: Tier;
  subject: Subject;
  grade: Grade;
  crowns: number;
  day: string;
}

/** Everything the spellbook needs beyond the snapshot, the game's rules included. */
export interface GameDetails {
  /** Finished assignments. */
  shelf: Finished[];
  /** Words and Arcane Capacity needed per tier, smallest first. */
  tiers: { id: Tier; words: number; capacity: number }[];
  /** Quill, insight, capacity: next level's price (null at the top) and the top level. */
  upgradeCosts: [number | null, number | null, number | null];
  upgradeMax: [number, number, number];
  /** Crowns per word now and after the next Quill level. */
  crownsPerWord: [number, number];
  /** Finished essays (or bigger) per subject, and how many unlock its character. */
  mastery: [Subject, number][];
  masteryForCharacter: number;
  unlockedCharacters: string[];
  /** [duration, warn after, break after, bonus Crowns] in seconds / Crowns. */
  ritualRules: [number, number, number, number];
  /** [id, name, completed rituals needed] in unlock order. */
  locations: [string, string, number][];
}

export interface Stats {
  week: number;
  total: number;
  bestDay: [string, number] | null;
  streak: number;
  bestStreak: number;
  daysWritten: number;
  wpmToday: number;
  wpmAll: number;
  /** Today's day key ("YYYY-MM-DD", after the rollover hour). */
  todayKey: string;
  /** Whole history: words per day key, and the days that met the goal. */
  days: Record<string, number>;
  goalDays: string[];
  /** Presses per physical key (scan code, +0x100 if extended) with its label on the current layout. */
  keys: { code: number; label: string; count: number }[];
}

export interface Snapshot {
  today: number;
  lifetime: number;
  paused: boolean;
  /** A counted key was typed since the last update. */
  typed: boolean;
  settings: Settings;
  game: GameView;
}

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setMode = (mode: Mode) => invoke<void>("set_mode", { mode });
/** Opens spellbook mode, optionally on a page (Back returns to the mode it was opened from). */
export const openSpellbook = (page?: string) => invoke<void>("open_spellbook", { page: page ?? null });
/** Small mode only: hide once fully dissolved (so it can't catch clicks), or show again. */
export const setFaded = (faded: boolean) => invoke<void>("set_faded", { faded });
export const onStats = (cb: (s: Snapshot) => void) => listen<Snapshot>("stats", (e) => cb(e.payload));

export const getGame = () => invoke<GameDetails>("get_game");
/** Debug builds only: the value of ACADEMYTYPER_DEBUG_<name>, for screenshot checks. */
export const debugEnv = (name: "page" | "time" | "scene" | "settings" | "desk") => invoke<string | null>("debug_env", { name });
export const updateSettings = (patch: Partial<Settings>) => invoke<void>("update_settings", { patch });
export const startAssignment = (tier: Tier, subject: Subject) => invoke<void>("start_assignment", { tier, subject });
export const buyUpgrade = (upgrade: Upgrade) => invoke<number>("buy_upgrade", { upgrade });
export const getStats = () => invoke<Stats>("get_stats");
export const startRitual = () => invoke<void>("start_ritual");
export const abandonRitual = () => invoke<void>("abandon_ritual");
export const getRituals = () => invoke<RitualInfo[]>("get_rituals");
export const setCharacter = (id: string) => invoke<void>("set_character", { id });
export const setLocation = (id: string) => invoke<void>("set_location", { id });
export const onRitualEnded = (cb: (e: RitualEnd) => void) => listen<RitualEnd>("ritualEnded", (e) => cb(e.payload));
export const onAssignmentFinished = (cb: (f: Finished) => void) =>
  listen<Finished>("assignmentFinished", (e) => cb(e.payload));

export const fmt = (n: number) => n.toLocaleString("en-US");
