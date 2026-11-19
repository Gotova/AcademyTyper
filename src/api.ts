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

export interface Snapshot {
  today: number;
  goal: number;
  lifetime: number;
  paused: boolean;
  /** A counted key was typed since the last update. */
  typed: boolean;
  settings: Settings;
}

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setMode = (mode: Mode) => invoke<void>("set_mode", { mode });
/** Small mode only: hide once fully dissolved (so it can't catch clicks), or show again. */
export const setFaded = (faded: boolean) => invoke<void>("set_faded", { faded });
export const onStats = (cb: (s: Snapshot) => void) => listen<Snapshot>("stats", (e) => cb(e.payload));

export const fmt = (n: number) => n.toLocaleString("en-US");
