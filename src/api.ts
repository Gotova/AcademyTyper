import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Mode = "full" | "mini" | "tray";
export type Theme = "light" | "dark" | "auto";

export interface Settings {
  mode: Mode;
  theme: Theme;
  darkFrom: string;
  lightFrom: string;
  dailyGoal: number;
  dayRolloverHour: number;
  fullscreenAutoHide: boolean;
  rankAura: boolean;
  paused: boolean;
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
  rankFrom: number;
  nextRankAt: number | null;
  assignment: { tier: Tier; subject: Subject; words: number; target: number } | null;
  upgrades: Upgrades;
}

export interface Finished {
  tier: Tier;
  subject: Subject;
  grade: Grade;
  crowns: number;
  day: string;
}

export interface GameDetails {
  state: {
    crowns: number;
    assignment: { tier: Tier; subject: Subject; words: number } | null;
    shelf: Finished[];
    upgrades: Upgrades;
    ritualsCompleted: number;
  };
  /** Next level price for quill, insight, capacity (null at max). */
  upgradeCosts: [number | null, number | null, number | null];
  unlockedCharacters: string[];
}

export interface Snapshot {
  today: number;
  goal: number;
  lifetime: number;
  paused: boolean;
  /** A counted key was typed since the last update. */
  typed: boolean;
  settings: Settings;
  game: GameView;
}

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setMode = (mode: Mode) => invoke<void>("set_mode", { mode });
/** Small mode only: hide once fully dissolved (so it can't catch clicks), or show again. */
export const setFaded = (faded: boolean) => invoke<void>("set_faded", { faded });
export const onStats = (cb: (s: Snapshot) => void) => listen<Snapshot>("stats", (e) => cb(e.payload));

export const getGame = () => invoke<GameDetails>("get_game");
export const updateSettings = (patch: Partial<Settings>) => invoke<void>("update_settings", { patch });
export const startAssignment = (tier: Tier, subject: Subject) => invoke<void>("start_assignment", { tier, subject });
export const buyUpgrade = (upgrade: Upgrade) => invoke<number>("buy_upgrade", { upgrade });
export const onAssignmentFinished = (cb: (f: Finished) => void) =>
  listen<Finished>("assignmentFinished", (e) => cb(e.payload));

export const fmt =(n: number) => n.toLocaleString("en-US");
