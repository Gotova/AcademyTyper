// Focus ritual visuals: little runes rising from the open book while a ritual runs. They
// flicker when no word has come for a while (the warning) and stop when the ritual ends.

import { type Ritual, type RitualInfo, fmt } from "./api";
import { textWidth } from "./font";
import type { PixelCanvas } from "./pixel";
import { drawSnow } from "./scene";
import { CLEAR, INK, type Sprite } from "./sprites";

/** Rules as sent by the core: [duration, warn after, break after, bonus] (seconds / Crowns). */
export type RitualRules = [number, number, number, number];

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
    pc.icon(glyph, x, y, "invert");
  }
}

// ------------------------------------------------------------------------------------------
// The ritual in full mode, as on the Sovereign Gate (decided 2026-12-09): while it runs only the
// writing student (twice as big) and the time left; at its end a shockwave inverts the window
// from the middle, a second one uncovers the ritual's numbers, which stay for 10 seconds or
// until clicked.
// ------------------------------------------------------------------------------------------

/** Each wave takes this long, with a short pause between them (the same as on the display). */
export const WAVE_MS = 1800;
export const WAVE_PAUSE_MS = 500;
export const SHOCKWAVE_MS = 2 * WAVE_MS + WAVE_PAUSE_MS;
/** How long the numbers stay after the shockwave. */
export const AFTER_MS = 10_000;

/** Where a sprite's ink is over all its frames, so a centred animation doesn't jump. */
export function inkBox(s: Sprite): { x0: number; y0: number; x1: number; y1: number } {
  let x0 = s.w, y0 = s.h, x1 = -1, y1 = -1;
  for (const px of s.pixels) {
    for (let j = 0; j < s.h; j++)
      for (let i = 0; i < s.w; i++) {
        if (px[j * s.w + i] !== INK) continue;
        x0 = Math.min(x0, i); y0 = Math.min(y0, j); x1 = Math.max(x1, i); y1 = Math.max(y1, j);
      }
  }
  return x1 < 0 ? { x0: 0, y0: 0, x1: s.w - 1, y1: s.h - 1 } : { x0, y0, x1, y1 };
}

/**
 * The focus screen: the writing student at 2x in the middle, the time left below it, nothing
 * else. `snowMs` lets Lilian's snow fall around her.
 */
export function drawFocus(pc: PixelCanvas, typing: Sprite | undefined, frame: number, left: number, snowMs: number | null): void {
  const scale = 2;
  const clock = formatClock(left);
  if (!typing) {
    pc.text(clock, pc.w / 2, (pc.h - 14) / 2, "center", 1, "big", 2);
    return;
  }
  const b = inkBox(typing);
  const w = (b.x1 - b.x0 + 1) * scale, h = (b.y1 - b.y0 + 1) * scale;
  const gap = 8;
  const top = Math.floor((pc.h - (h + gap + 14)) / 2);
  const x = Math.floor((pc.w - w) / 2);
  const px = typing.pixels[((frame % typing.frames) + typing.frames) % typing.frames];
  for (let j = b.y0; j <= b.y1; j++)
    for (let i = b.x0; i <= b.x1; i++) {
      const v = px[j * typing.w + i];
      if (v !== CLEAR) pc.rect(x + (i - b.x0) * scale, top + (j - b.y0) * scale, scale, scale, v === INK ? 1 : 0);
    }
  if (snowMs !== null) drawSnow(pc, x - b.x0 * scale, top - b.y0 * scale, snowMs, scale);
  pc.text(clock, pc.w / 2, top + h + gap, "center", 1, "big", 2);
}

/**
 * The window `ms` after the ritual ended: the first circle inverts `before`, the second uncovers
 * `after` (each wave `waveMs` long, `pauseMs` between them).
 */
export function shockwave(before: Uint8Array, after: Uint8Array, ms: number, w: number, h: number, waveMs = WAVE_MS, pauseMs = WAVE_PAUSE_MS): Uint8Array {
  const reach = Math.hypot(w / 2, h / 2) + 1;
  const radius = (t: number) => (Math.min(Math.max(t, 0), waveMs) / waveMs) * reach;
  const r1 = radius(ms) ** 2, r2 = radius(ms - waveMs - pauseMs) ** 2;
  const out = new Uint8Array(w * h);
  const cx = (w - 1) / 2, cy = (h - 1) / 2;
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      const d = (x - cx) ** 2 + (y - cy) ** 2;
      out[i] = d < r2 ? after[i] : d < r1 ? 1 - before[i] : before[i];
    }
  return out;
}

const DAYS = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const MONTHS = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const hhmm = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** "WED 9 DEC 21:04 - 22:04" */
export function ritualWhen(r: RitualInfo): string {
  const a = new Date(r.started * 1000), b = new Date((r.started + r.seconds) * 1000);
  return `${DAYS[a.getDay()]} ${a.getDate()} ${MONTHS[a.getMonth()]}  ${hhmm(a)} - ${hhmm(b)}`;
}

const BEST_NAME = { words: "WORDS", bestMinute: "BEST MINUTE", longestFlow: "LONGEST FLOW" } as const;
const mins = (secs: number) => `${Math.round(secs / 60)} MIN`;

/** The nine details under the graph: (label, value). */
export function ritualDetails(r: RitualInfo, room: string): [string, string][] {
  return [
    ["KEYSTROKES", fmt(r.keys)],
    ["CORRECTIONS", `${r.correctionPercent}%`],
    ["BEST 5 MINUTES", `${r.bestFive} / MIN`],
    ["LONGEST FLOW", mins(r.longestFlow)],
    ["PAUSES", r.pauses === 0 ? "0" : `${r.pauses} (MAX ${formatClock(r.longestPause)})`],
    ["ACTIVE WRITING", `${Math.round(r.activeSecs / 60)} / ${mins(r.seconds)}`],
    ["ASSIGNMENT", `+${fmt(r.assignmentWords)} WORDS`],
    ["WORD LENGTH", `${(r.wordLengthTenths / 10).toFixed(1)} LETTERS`],
    ["ROOM", room],
  ];
}

/**
 * A ritual's numbers in a box (x, y, w, h): title and time, the three big numbers, a record if
 * it set one, the minutes as bars, and the details. Used after a ritual (the whole window) and
 * in the spellbook (`compact` leaves out the title line).
 */
export function drawRitualStats(pc: PixelCanvas, r: RitualInfo, room: string, x: number, y: number, w: number, compact = false): void {
  let top = y;
  if (!compact) {
    pc.text(`RITUAL NO. ${r.number} COMPLETE`, x + 4, top + 3);
    pc.small(ritualWhen(r), x + w - 4, top + 4, "right");
    pc.rect(x + 3, top + 12, w - 6, 1);
    top += 15;
  }
  // The three big numbers.
  const cols: [string, string][] = [[fmt(r.words), "WORDS"], [String(r.wpm), "WORDS / MIN"], [`+${fmt(r.crowns)}`, "CROWNS"]];
  cols.forEach(([value, name], i) => {
    const cx = x + Math.round((w / 6) * (2 * i + 1));
    pc.text(value, cx, top, "center", 1, "big", 2);
    pc.small(name, cx, top + 16, "center");
  });
  if (r.best) {
    const text = `NEW RECORD: ${BEST_NAME[r.best]}`;
    const tw = textWidth(text, "small") + 6;
    pc.rect(x + Math.round((w - tw) / 2), top + 23, tw, 7);
    pc.small(text, x + w / 2, top + 24, "center", 0);
  }
  // Minute by minute.
  const gy = top + 32;
  pc.small("WORDS PER MINUTE", x + 4, gy);
  pc.small(`BEST MINUTE: ${r.bestMinute}`, x + w - 4, gy, "right");
  const n = Math.max(1, r.perMinute.length);
  const step = Math.max(1, Math.floor((w - 8) / n));
  const gx = x + Math.round((w - n * step) / 2);
  const gh = 26, base = gy + 8 + gh;
  const max = Math.max(1, ...r.perMinute);
  r.perMinute.forEach((m, i) => {
    const bh = Math.round((m * gh) / max);
    pc.rect(gx + i * step, base - bh, Math.max(1, step - 1), bh);
  });
  pc.rect(gx, base + 1, n * step - 1, 1);
  for (let q = 0; q <= 4; q++) {
    const m = Math.round((n * q) / 4);
    pc.small(String(m), Math.min(gx + m * step, gx + n * step - 2), base + 3, q === 0 ? "left" : q === 4 ? "right" : "center");
  }
  // Details: three columns, three rows.
  const dy = base + 10;
  pc.rect(x + 3, dy, w - 6, 1);
  ritualDetails(r, room).forEach(([label, value], i) => {
    const cw = Math.floor((w - 8) / 3);
    const cx = x + 4 + (i % 3) * cw, ry = dy + 3 + Math.floor(i / 3) * 14;
    pc.small(label, cx, ry);
    let v = value;
    while (textWidth(v) > cw - 4 && v.length > 1) v = v.slice(0, -1);
    pc.text(v, cx, ry + 6);
  });
}
