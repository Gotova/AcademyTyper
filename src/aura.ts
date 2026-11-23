// The rank aura: a sigil on the floor under the student's chair that grows with each rank.
// Strictly 1-bit and slow: ranks up to Spirit manifestation are still, from Spirit
// unification on the runes turn slowly. Ranks are 0-based (0 = Apprentice). Each sigil
// pixel gets a thin paper edge so it reads over the rug and the floorboards.

import type { PixelCanvas } from "./pixel";

/** Where the sigil sits in the scene: under the chair, on the floor. */
export const SIGIL_X = 108;
export const SIGIL_Y = 123;

/** Ring radius per rank (0 = no sigil). Oversoul and Pinnacle get their own effects later. */
const RADIUS = [0, 14, 16, 18, 20, 22, 24, 0, 0];
const RY = 4; // flattening: the floor is seen at an angle

/** How often an animated aura needs a new frame. */
export const AURA_STEP_MS = 250;

export const auraAnimated = (rank: number) => rank >= 5 && rank <= 6;

/** Rough box around the sigil for its hover label. */
export function auraBounds(rank: number): { x: number; y: number; w: number; h: number } | null {
  const r = RADIUS[rank] ?? 0;
  if (!r) return null;
  const rx = r + (rank >= 6 ? 7 : 4);
  return { x: SIGIL_X - rx, y: SIGIL_Y - 8, w: rx * 2 + 1, h: 17 };
}

export function drawAura(pc: PixelCanvas, rank: number, ms: number): void {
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
  // Microcosm: a little universe of stars circling outside, twinkling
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
