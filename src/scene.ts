// Placeholder scene (160 x 100): a dorm room with an apprentice at the desk. Drawn with
// primitives until the real sprite sheets exist.

import type { PixelCanvas } from "./pixel";

export const SCENE_W = 160;
export const SCENE_H = 100;

export type Pose = "idle" | "typing" | "sleeping";

export interface SceneState {
  pose: Pose;
  /** Animation frame counter. */
  frame: number;
}

export function drawScene(pc: PixelCanvas, ox: number, oy: number, s: SceneState): void {
  const r = (x: number, y: number, w: number, h: number, on = 1) => pc.rect(ox + x, oy + y, w, h, on);
  const p = (x: number, y: number, on = 1) => pc.px(ox + x, oy + y, on);
  const ln = (x0: number, y0: number, x1: number, y1: number) => pc.line(ox + x0, oy + y0, ox + x1, oy + y1);

  // Floor
  r(0, 86, SCENE_W, 1);
  for (let x = 4; x < SCENE_W; x += 12) p(x, 92);
  for (let x = 10; x < SCENE_W; x += 12) p(x, 97);

  // Arched window with a crescent moon and stars
  r(12, 22, 1, 34); r(43, 22, 1, 34); r(12, 56, 32, 1);
  for (let x = 13; x < 43; x++) {
    const dx = (x - 27.5) / 15.5;
    p(x, Math.round(22 - Math.sqrt(Math.max(0, 1 - dx * dx)) * 12));
  }
  r(27, 12, 2, 44); r(13, 36, 30, 1);
  for (let y = 15; y < 31; y++)
    for (let x = 31; x < 42; x++) {
      const a = (x - 36) ** 2 + (y - 22) ** 2 <= 20;
      const b = (x - 38) ** 2 + (y - 20) ** 2 <= 18;
      if (a && !b) p(x, y);
    }
  for (const [x, y] of [[17, 22], [22, 17], [20, 30], [34, 44], [17, 46], [39, 50]]) p(x, y);
  r(10, 57, 36, 2); // sill

  // Bookshelf
  pc.box(ox + 116, oy + 18, 34, 68);
  for (const y of [34, 51, 68]) r(117, y, 32, 1);
  const books = [
    [118, 4, 13], [123, 3, 11], [127, 5, 14], [133, 3, 12], [137, 4, 10], [142, 5, 13],
    [118, 5, 15], [124, 3, 12], [128, 4, 14], [134, 6, 11], [141, 4, 15], [146, 2, 13],
    [118, 3, 14], [122, 6, 12], [129, 4, 16], [134, 3, 13],
  ];
  books.forEach(([x, w, h], i) => {
    const shelfBottom = [34, 51, 68][Math.floor(i / 6)] ?? 85;
    r(x, shelfBottom - h, w, h);
    r(x + 1, shelfBottom - h + 2, w - 2, 1, 0);
  });
  // Crystal ball on the bottom shelf
  for (let y = 75; y < 84; y++)
    for (let x = 138; x < 148; x++) {
      const d = (x - 142.5) ** 2 + (y - 79.5) ** 2;
      if (d <= 20 && d >= 11) p(x, y);
    }
  p(141, 77); r(139, 84, 8, 1);

  // Desk
  r(58, 64, 50, 2);
  r(60, 66, 2, 20); r(104, 66, 2, 20);
  r(62, 70, 42, 1);

  // Open book on the desk
  ln(70, 63, 78, 60); ln(78, 60, 86, 63);
  ln(86, 63, 94, 60); ln(94, 60, 100, 63);
  r(70, 63, 31, 1);
  if (s.pose === "typing") {
    // writing lines appear while typing
    for (let i = 0; i < (s.frame % 4) + 1; i++) r(88 + i * 2, 62 - Math.floor(i / 2), 1, 1);
  }

  // Candle
  r(100, 54, 3, 10); r(99, 63, 5, 1);
  const flicker = s.pose === "typing" ? s.frame % 2 : 0;
  p(101, 52); p(101 - flicker, 51); p(101, 50 - flicker);
  p(101, 53, 0);

  // Stool
  r(38, 74, 20, 2); r(40, 76, 2, 10); r(54, 76, 2, 10);

  // Apprentice
  const sleepy = s.pose === "sleeping";
  const headDrop = sleepy ? 4 : 0;
  // Robe
  for (let y = 0; y < 18; y++) {
    const half = 5 + Math.floor(y / 4);
    r(48 - half, 56 + y, half * 2, 1);
  }
  // Head (parchment face with an ink outline)
  const hx = 43, hy = 47 + headDrop;
  r(hx, hy, 10, 9, 0);
  pc.box(ox + hx, oy + hy, 10, 9);
  if (sleepy) {
    r(hx + 6, hy + 4, 3, 1);
  } else {
    p(hx + 7, hy + 3); p(hx + 7, hy + 4);
  }
  // Wizard hat, tip leaning back
  r(hx - 3, hy - 1, 16, 1);
  for (let row = 0; row < 11; row++) {
    const w = Math.max(1, 12 - row);
    r(hx - row + Math.floor(row / 2), hy - 2 - row, w, 1);
  }
  p(hx - 6, hy - 12); p(hx - 7, hy - 11);
  // Arm reaching to the desk
  if (sleepy) {
    r(52, 62, 14, 2);
  } else {
    const handX = s.pose === "typing" ? 76 + (s.frame % 2) * 6 : 76;
    const handY = s.pose === "typing" ? 61 - (s.frame % 2) : 62;
    ln(52, 60, handX, handY);
    ln(52, 61, handX, handY + 1);
    // quill
    if (!sleepy) ln(handX + 1, handY, handX + 4, handY - 6);
  }

  // Floating z's while asleep
  if (sleepy) {
    const zs = 3;
    for (let i = 0; i < zs; i++) {
      const t = (s.frame + i * 4) % 12;
      const zx = 58 + i * 7 + Math.round(Math.sin((s.frame + i * 3) / 2));
      const zy = 44 - t * 2;
      if (zy > 4) {
        const ch = i % 2 === 0 ? "z" : "Z";
        pc.text(ch, ox + zx, oy + zy);
      }
    }
  }
}
