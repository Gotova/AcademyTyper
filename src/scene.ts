// The room scene (fills the 256 x 144 window). Uses sprite art from public/sprites when it's
// available and falls back to simple drawn placeholders for anything that's missing. Any
// see-through hole in the room (its window glass) shows the live sky behind it.

import type { Upgrades } from "./api";
import { drawFurniture, loadFurniture } from "./furniture";
import type { PixelCanvas } from "./pixel";
import { type Rect, drawSky, minutesNow } from "./sky";
import { type Sprite, clearBounds, loadSprite } from "./sprites";

export const SCENE_W = 256;
export const SCENE_H = 144;
/** y of the floor line where the desk stands, and the desk sprite's x (attic dorm). */
const FLOOR_Y = 129;
const DESK_X = 60;

export type Pose = "idle" | "typing" | "sleeping";

export interface SceneState {
  pose: Pose;
  /** Animation frame counter. */
  frame: number;
  /** Upgrade levels decide which furniture is in the room. */
  upgrades: Upgrades;
}

export interface SceneArt {
  room?: Sprite;
  /** Where the room's window glass is (its see-through area). */
  window?: Rect | null;
  /** Apprentice at the desk, single frame. */
  idle?: Sprite;
  /** Writing animation strip, same frame size as `idle`. */
  typing?: Sprite;
  /** Asleep at the desk (optional; otherwise idle + floating z's). */
  sleeping?: Sprite;
  /** Furniture sprites by name. */
  furniture?: Map<string, Sprite>;
}

const DESK_FRAME_W = 96;

/** Loads whatever art exists; missing files simply stay undefined. */
export async function loadSceneArt(onUpdate: (art: SceneArt) => void): Promise<void> {
  const art: SceneArt = {};
  const tryLoad = async (key: "room" | "idle" | "typing" | "sleeping", url: string, frameWidth?: number) => {
    try {
      const sprite = await loadSprite(url, frameWidth);
      if (key === "room") {
        art.room = sprite;
        art.window = clearBounds(sprite);
      } else {
        art[key] = sprite;
      }
      onUpdate(art);
    } catch {
      // not drawn yet: keep the placeholder
    }
  };
  await Promise.all([
    loadFurniture((f) => {
      art.furniture = f;
      onUpdate(art);
    }),
    tryLoad("room", "/sprites/locations/dorm.png"),
    tryLoad("idle", "/sprites/characters/apprentice_idle.png", DESK_FRAME_W),
    tryLoad("typing", "/sprites/characters/apprentice_typing.png", DESK_FRAME_W),
    tryLoad("sleeping", "/sprites/characters/apprentice_sleeping.png", DESK_FRAME_W),
  ]);
}

export function drawScene(pc: PixelCanvas, ox: number, oy: number, s: SceneState, art: SceneArt): void {
  if (art.room) {
    if (art.window) {
      const now = new Date();
      const w = art.window;
      drawSky(pc, { x: ox + w.x, y: oy + w.y, w: w.w, h: w.h }, minutesNow(now), now.getTime() / 1000);
    }
    pc.sprite(art.room, 0, ox, oy);
  } else drawPlaceholderRoom(pc, ox, oy);

  const furniture = art.furniture ?? new Map<string, Sprite>();
  drawFurniture(pc, ox, oy, s.upgrades, "back", furniture);
  drawApprentice(pc, ox, oy, s, art);
  drawFurniture(pc, ox, oy, s.upgrades, "front", furniture);
}

function drawApprentice(pc: PixelCanvas, ox: number, oy: number, s: SceneState, art: SceneArt): void {
  const desk = art.idle;
  if (!desk) return;
  const x = ox + DESK_X;
  const y = oy + FLOOR_Y - desk.h + 1;

  if (s.pose === "typing" && art.typing) {
    pc.sprite(art.typing, s.frame, x, y);
  } else if (s.pose === "sleeping" && art.sleeping) {
    pc.sprite(art.sleeping, Math.floor(s.frame / 2), x, y);
  } else {
    pc.sprite(desk, 0, x, y);
  }

  if (s.pose === "sleeping") {
    // Floating z's rising from the sleeping apprentice
    for (let i = 0; i < 3; i++) {
      const t = (s.frame + i * 4) % 12;
      const zx = x + 44 + i * 7 + Math.round(Math.sin((s.frame + i * 3) / 2));
      const zy = y + 14 - t * 2;
      if (zy > oy + 2) pc.text(i % 2 === 0 ? "z" : "Z", zx, zy);
    }
  }
}

/** Drawn stand-in for the dorm room until its background art exists. */
function drawPlaceholderRoom(pc: PixelCanvas, ox: number, oy: number): void {
  const r = (x: number, y: number, w: number, h: number, on = 1) => pc.rect(ox + x, oy + y, w, h, on);
  const p = (x: number, y: number, on = 1) => pc.px(ox + x, oy + y, on);

  // Floor
  r(0, FLOOR_Y, SCENE_W, 1);
  for (let x = 4; x < SCENE_W; x += 12) p(x, 92);
  for (let x = 10; x < SCENE_W; x += 12) p(x, 97);

  // Arched window with a crescent moon and stars
  r(8, 22, 1, 34); r(39, 22, 1, 34); r(8, 56, 32, 1);
  for (let x = 9; x < 39; x++) {
    const dx = (x - 23.5) / 15.5;
    p(x, Math.round(22 - Math.sqrt(Math.max(0, 1 - dx * dx)) * 12));
  }
  r(23, 12, 2, 44); r(9, 36, 30, 1);
  for (let y = 15; y < 31; y++)
    for (let x = 27; x < 38; x++) {
      const a = (x - 32) ** 2 + (y - 22) ** 2 <= 20;
      const b = (x - 34) ** 2 + (y - 20) ** 2 <= 18;
      if (a && !b) p(x, y);
    }
  for (const [x, y] of [[13, 22], [18, 17], [16, 30], [30, 44], [13, 46], [35, 50]]) p(x, y);
  r(6, 57, 36, 2);

  // Bookshelf
  pc.box(ox + 120, oy + 18, 34, 68);
  const shelves = [34, 51, 68];
  for (const y of shelves) r(121, y, 32, 1);
  const books = [
    [122, 4, 13], [127, 3, 11], [131, 5, 14], [137, 3, 12], [141, 4, 10], [146, 5, 13],
    [122, 5, 15], [128, 3, 12], [132, 4, 14], [138, 6, 11], [145, 4, 15], [150, 2, 13],
    [122, 3, 14], [126, 6, 12], [133, 4, 16], [138, 3, 13],
  ];
  books.forEach(([x, w, h], i) => {
    const bottom = shelves[Math.floor(i / 6)] ?? FLOOR_Y - 1;
    r(x, bottom - h, w, h);
    r(x + 1, bottom - h + 2, w - 2, 1, 0);
  });
  for (let y = 75; y < 84; y++)
    for (let x = 142; x < 152; x++) {
      const d = (x - 146.5) ** 2 + (y - 79.5) ** 2;
      if (d <= 20 && d >= 11) p(x, y);
    }
  p(145, 77); r(143, 84, 8, 1);
}
