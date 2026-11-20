// The view through the window, following the real clock. Sun and moon ride opposite ends
// of one circle around the bottom middle of the window: the sun is up from about 06:00 to
// 18:00, the moon the rest of the time. Daytime: light sky with drifting clouds. Night:
// dark sky with stars. Dawn and dusk are dithered half-tones. Strictly two colours.

import type { PixelCanvas } from "./pixel";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Debug builds can pin the sky to a time of day (minutes past midnight) for screenshots. */
let pinnedMinutes: number | null = null;
export const pinSkyTime = (minutes: number | null) => (pinnedMinutes = minutes);

/** Minutes past midnight, with seconds, for smooth motion. */
export const minutesNow = (d = new Date()) =>
  pinnedMinutes ?? d.getHours() * 60 + d.getMinutes() + d.getSeconds() / 60;

export function drawSky(pc: PixelCanvas, r: Rect, minutes: number, seconds: number): void {
  const theta = ((minutes - 720) / 1440) * Math.PI * 2; // 0 at noon
  const sunHeight = Math.cos(theta); // 1 at noon, -1 at midnight

  // Sky fill: day light, night dark, twilight dithered (denser as the sun sinks).
  const darkness = Math.min(1, Math.max(0, 0.5 - sunHeight * 2.5)); // 0 by day, 1 by night
  for (let j = 0; j < r.h; j++)
    for (let i = 0; i < r.w; i++) {
      const x = r.x + i, y = r.y + j;
      const threshold = BAYER4[(y & 3) * 4 + (x & 3)];
      pc.px(x, y, threshold < darkness ? 1 : 0);
    }

  // Stars (only where the sky is dark), a few twinkle.
  if (darkness > 0.5) {
    for (let k = 0; k < STARS.length; k++) {
      const [u, v] = STARS[k];
      const twinkle = (k * 7 + Math.floor(seconds / 2)) % 9 === 0;
      if (!twinkle) pc.px(r.x + Math.floor(u * r.w), r.y + Math.floor(v * r.h), 0);
    }
  }

  // Sun and moon on the circle.
  const cx = r.x + r.w / 2;
  const cy = r.y + r.h - 2;
  // An ellipse stretched to the window: narrow windows still get a high noon sun.
  const rx = r.w * 0.45;
  const ry = r.h - 9;
  const sx = Math.round(cx + Math.sin(theta) * rx);
  const sy = Math.round(cy - Math.cos(theta) * ry);
  const mx = Math.round(cx - Math.sin(theta) * rx);
  const my = Math.round(cy + Math.cos(theta) * ry);
  clip(pc, r, () => {
    if (darkness < 1) sun(pc, sx, sy, darkness);
    if (darkness > 0) moon(pc, mx, my);
  });

  // Clouds drift slowly across the day sky (one pixel every few seconds).
  if (darkness < 0.5) {
    const span = r.w + 24;
    for (const [offset, v, size] of CLOUDS) {
      const cxk = r.x - 12 + ((Math.floor(seconds / 4) + offset) % span);
      clip(pc, r, () => cloud(pc, cxk, r.y + Math.floor(v * r.h), size));
    }
  }
}

const BAYER4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);

const STARS: [number, number][] = [
  [0.12, 0.12], [0.7, 0.08], [0.42, 0.22], [0.86, 0.3], [0.22, 0.42], [0.6, 0.4],
  [0.1, 0.62], [0.9, 0.6], [0.35, 0.7], [0.75, 0.75], [0.5, 0.1], [0.28, 0.9],
];

/** [start offset, height (0..1), size] */
const CLOUDS: [number, number, number][] = [
  [0, 0.22, 1],
  [27, 0.5, 0],
];

/** Draws only inside the window rectangle. */
function clip(pc: PixelCanvas, r: Rect, draw: () => void): void {
  pc.pushClip(r);
  draw();
  pc.popClip();
}

function disc(pc: PixelCanvas, cx: number, cy: number, rad: number, on: number): void {
  for (let y = -rad; y <= rad; y++)
    for (let x = -rad; x <= rad; x++) if (x * x + y * y <= rad * rad + rad * 0.8) pc.px(cx + x, cy + y, on);
}

function sun(pc: PixelCanvas, x: number, y: number, darkness: number): void {
  // Light disc with an ink ring and short rays; on a dusky sky it reads as a plain disc.
  disc(pc, x, y, 4, 1);
  disc(pc, x, y, 3, 0);
  if (darkness < 0.3) {
    for (const [dx, dy] of [[0, -7], [0, 6], [-7, 0], [6, 0]]) {
      pc.rect(x + dx, y + dy, dx ? 2 : 1, dy ? 2 : 1, 1);
    }
    for (const [dx, dy] of [[-5, -5], [5, -5], [-5, 5], [5, 5]]) pc.px(x + dx, y + dy, 1);
  }
}

function moon(pc: PixelCanvas, x: number, y: number): void {
  // Crescent: a light disc with a dark disc bitten out of it.
  disc(pc, x, y, 4, 0);
  disc(pc, x + 2, y - 1, 3, 1);
}

function cloud(pc: PixelCanvas, x: number, y: number, size: number): void {
  const w = size ? 14 : 10;
  pc.rect(x, y, w, 4, 0);
  pc.rect(x + 3, y - 3, w - 7, 3, 0);
  // outline
  pc.rect(x, y + 4, w, 1, 1);
  pc.rect(x - 1, y + 1, 1, 3, 1);
  pc.rect(x + w, y + 1, 1, 3, 1);
  pc.rect(x, y, 3, 1, 1);
  pc.rect(x + w - 4, y, 4, 1, 1);
  pc.rect(x + 2, y - 3, 1, 3, 1);
  pc.rect(x + w - 4, y - 3, 1, 3, 1);
  pc.rect(x + 3, y - 4, w - 7, 1, 1);
}
