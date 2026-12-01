// Focus ritual visuals: little runes rising from the open book while a ritual runs. They
// flicker when no word has come for a while (the warning) and stop when the ritual ends.

import type { Ritual } from "./api";
import type { PixelCanvas } from "./pixel";

/** Rules as sent by the core: [duration, warn after, break after, bonus] (seconds / Crowns). */
export type RitualRules = [number, number, number, number];
export const DEFAULT_RULES: RitualRules = [3600, 120, 300, 150];

export const nowSecs = () => Date.now() / 1000;

export function secondsLeft(r: Ritual, rules: RitualRules, now = nowSecs()): number {
  return Math.max(0, r.started + rules[0] - now);
}

export function isWarning(r: Ritual, rules: RitualRules, now = nowSecs()): boolean {
  return now - r.lastWord >= rules[1];
}

export const formatClock = (secs: number) => {
  const s = Math.ceil(secs);
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};

const RUNES = [
  ["#.#", ".#.", "#.#", ".#."],
  ["###", "#..", "##.", "#.."],
  [".#.", "###", ".#.", ".#."],
  ["#..", "##.", "#.#", "##."],
  ["##.", "..#", ".#.", "###"],
  ["#.#", "###", "#.#", "#.#"],
];

/** Where the runes come from: the open book on the desk (scene pixels). */
const BOOK_X = 124;
const BOOK_Y = 98;
const RISE = 40;

/**
 * Draws the rising runes. They're inverted against whatever is behind them, so they read on
 * both the light wall and dark furniture.
 */
/** `dx` moves the runes with the desk (0 = the dorm desk position). */
export function drawRunes(pc: PixelCanvas, ms: number, warning: boolean, dx = 0): void {
  const frame = Math.floor(ms / 125);
  if (warning && frame % 4 === 0) return; // flicker
  for (let r = 0; r < 4; r++) {
    const life = ((ms / 1000 + r * 0.8) % 3.2) / 3.2;
    if (life > 0.85 && frame % 2) continue; // fade out at the top
    const x = BOOK_X + dx + ((r * 13) % 20) - 6 + Math.round(Math.sin(ms / 400 + r) * 2);
    const y = Math.round(BOOK_Y - life * RISE);
    const glyph = RUNES[(r + Math.floor(ms / 3200)) % RUNES.length];
    glyph.forEach((row, j) => [...row].forEach((ch, i) => ch === "#" && pc.invert(x + i, y + j, 1, 1)));
  }
}
