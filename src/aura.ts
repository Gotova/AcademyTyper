// The rank aura: a sigil on the floor under the student's chair that grows with each rank.
// Strictly 1-bit and slow. Ranks are 0-based (0 = Apprentice):
//   1-6  the floor sigil grows (still up to Spirit manifestation, turning from Spirit unification)
//   7    Oversoul: no sigil. Now and then the floor inside a ring quietly turns to negative.
//   8    Pinnacle: the full sigil, and stars above it join up line by line into a constellation.
// Each sigil pixel gets a thin paper edge so it reads over the rug and the floorboards.

import type { PixelCanvas } from "./pixel";

/** Where the sigil sits in the scene: under the chair, on the floor (dorm desk position). */
const BASE_SIGIL_X = 108;
export const SIGIL_Y = 123;
/** Moves the sigil with the desk, which stands elsewhere in some rooms. */
let SIGIL_X = BASE_SIGIL_X;
export function setAuraDeskShift(dx: number): void {
  SIGIL_X = BASE_SIGIL_X + dx;
}

const OVERSOUL = 7;
const PINNACLE = 8;
/** Ring radius per rank (0 = no sigil). */
const RADIUS = [0, 14, 16, 18, 20, 22, 24, 0, 24];
const RY = 4; // flattening: the floor is seen at an angle

/** How often an animated aura needs a new frame. */
export const AURA_STEP_MS = 250;

export const auraAnimated = (rank: number) => rank >= 5;

const BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/** Ordered-dither test: is this pixel on at coverage `level` (0..1)? */
const dithered = (x: number, y: number, level: number) => BAYER[y & 3][x & 3] / 16 < level;

/** Rough box around the aura for its hover label. */
export function auraBounds(rank: number): { x: number; y: number; w: number; h: number } | null {
  if (rank === OVERSOUL) return { x: SIGIL_X - 30, y: SIGIL_Y - 8, w: 61, h: 17 };
  const r = RADIUS[rank] ?? 0;
  if (!r) return null;
  const rx = r + (rank >= 6 ? 7 : 4);
  return { x: SIGIL_X - rx, y: SIGIL_Y - 8, w: rx * 2 + 1, h: 17 };
}

/** Drawn on the floor, before the student. */
export function drawAura(pc: PixelCanvas, rank: number, ms: number): void {
  if (rank === OVERSOUL) return bentFloor(pc, ms);
  const R = RADIUS[rank] ?? 0;
  if (!R) return;
  const t = Math.floor(ms / AURA_STEP_MS);
  const cx = SIGIL_X, cy = SIGIL_Y;
  const pts = new Map<string, [number, number]>();
  const px = (x: number, y: number) => {
    const p: [number, number] = [Math.round(x), Math.round(y)];
    pts.set(`${p[0]},${p[1]}`, p);
  };
  /** Ellipse on the floor; `step` > 1 leaves gaps for a dotted ring. */
  const ring = (rx: number, ry: number, step: number, phase = 0) => {
    const n = Math.round(rx * 7);
    for (let i = 0; i < n; i++) {
      if ((i + phase) % step) continue;
      const a = (i / n) * Math.PI * 2;
      px(cx + Math.cos(a) * rx, cy + Math.sin(a) * ry);
    }
  };

  // Mage, Logos: a dotted ring. Foundation and up: solid.
  ring(R, RY, rank <= 2 ? 3 : 1);
  // Logos and up: four small runes just outside the ring (turning from Spirit unification on)
  if (rank >= 2) {
    const turn = rank >= 5 ? t * 0.03 : 0;
    for (let k = 0; k < 4; k++) {
      const a = (k / 4) * Math.PI * 2 + Math.PI / 4 + turn;
      const x = Math.round(cx + Math.cos(a) * (R + 4)), y = Math.round(cy + Math.sin(a) * (RY + 2));
      px(x, y - 1); px(x, y); px(x - 1, y); px(x + 1, y); px(x, y + 1);
    }
  }
  // Spirit manifestation and up: an inner dotted ring
  if (rank >= 4) ring(R - 5, RY - 1, 2, rank >= 5 ? t % 2 : 0);
  // Microcosm and up: a little universe of stars circling outside, twinkling
  if (rank >= 6) {
    for (let k = 0; k < 8; k++) {
      const a = (k / 8) * Math.PI * 2 - t * 0.025;
      if ((t + k * 3) % 7) px(cx + Math.cos(a) * (R + 8), cy + Math.sin(a) * (RY + 4));
    }
  }

  // A clean patch of floor inside the outer ring (the rug and boards would turn it to mush)
  const outer = R + (rank >= 2 ? 5 : 1);
  const outerY = RY + (rank >= 2 ? 3 : 1);
  for (let y = -outerY; y <= outerY; y++) {
    const half = Math.floor(outer * Math.sqrt(Math.max(0, 1 - (y / (outerY + 0.5)) ** 2)));
    pc.rect(cx - half, cy + y, half * 2 + 1, 1, 0);
  }

  // Paper edge first, then the ink
  for (const [x, y] of pts.values()) {
    for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
      if (!pts.has(`${x + dx},${y + dy}`)) pc.px(x + dx, y + dy, 0);
    }
  }
  for (const [x, y] of pts.values()) pc.px(x, y);
}

/** Drawn over the student (Pinnacle's constellation). */
export function drawAuraFront(pc: PixelCanvas, rank: number, ms: number): void {
  if (rank === PINNACLE) constellation(pc, ms);
}

// Oversoul: "no obvious tells". Every 20 s the floor inside a ring dithers to negative over
// 2 s, holds for 2 s and fades back; the rest of the time there's nothing at all.
const BENT_CYCLE_MS = 20_000, BENT_FADE_MS = 2_000, BENT_HOLD_MS = 2_000;
const BENT_ACTIVE_MS = 2 * BENT_FADE_MS + BENT_HOLD_MS;

function bentFloor(pc: PixelCanvas, ms: number): void {
  const c = ms % BENT_CYCLE_MS;
  const level =
    c < BENT_FADE_MS ? c / BENT_FADE_MS
    : c < BENT_FADE_MS + BENT_HOLD_MS ? 1
    : c < BENT_ACTIVE_MS ? 1 - (c - BENT_FADE_MS - BENT_HOLD_MS) / BENT_FADE_MS
    : 0;
  if (level <= 0) return;
  const rx = 30, ry = 8;
  for (let y = -ry; y <= ry; y++) {
    const half = Math.floor(rx * Math.sqrt(Math.max(0, 1 - (y / (ry + 0.5)) ** 2)));
    for (let x = -half; x <= half; x++) {
      const X = SIGIL_X + x, Y = SIGIL_Y + y;
      if (dithered(X, Y, level)) pc.invert(X, Y, 1, 1);
    }
  }
}

/** How long until the aura needs its next frame. Oversoul sleeps between its turns. */
export function auraNextFrameMs(rank: number, ms: number): number {
  if (rank !== OVERSOUL) return AURA_STEP_MS;
  const c = ms % BENT_CYCLE_MS;
  return c < BENT_ACTIVE_MS ? AURA_STEP_MS : BENT_CYCLE_MS - c;
}

// Pinnacle: seven stars around the student join up one line at a time, hold, dissolve, and a
// different constellation begins.
const CONST_STEPS = 45; // frames per constellation (about 11 s)

function constellation(pc: PixelCanvas, ms: number): void {
  const t = Math.floor(ms / AURA_STEP_MS);
  const cycle = Math.floor(t / CONST_STEPS);
  const k = t % CONST_STEPS;
  let seed = (cycle * 97 + 13) % 2147483647 || 1;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const stars: [number, number][] = Array.from({ length: 7 }, () => [
    Math.round(SIGIL_X - 40 + rnd() * 80),
    Math.round(SIGIL_Y - 62 + rnd() * 46),
  ]);
  const lines = Math.min(6, Math.floor(k / 4));
  const fade = k > 36 ? (k - 36) / 9 : 0;
  for (let i = 0; i < lines; i++) {
    const [ax, ay] = stars[i], [bx, by] = stars[i + 1];
    const n = Math.max(Math.abs(bx - ax), Math.abs(by - ay));
    for (let j = 2; j <= n - 2; j += 2) {
      const x = Math.round(ax + ((bx - ax) * j) / n), y = Math.round(ay + ((by - ay) * j) / n);
      if (!dithered(x, y, fade)) pc.px(x, y);
    }
  }
  if (fade >= 0.9) return;
  stars.forEach(([x, y], i) => {
    if (i > lines) return;
    // A small four-pointed star with a paper edge
    for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1], [0, -2], [0, 2], [-2, 0], [2, 0]]) pc.px(x + dx, y + dy, 0);
    for (const [dx, dy] of [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]]) pc.px(x + dx, y + dy);
  });
}
