// The room scene (fills the 256 x 144 window). Uses sprite art from public/sprites when it's
// available and falls back to simple drawn placeholders for anything that's missing. Any
// see-through hole in the room (its window glass) shows the live sky behind it.

import type { Upgrades } from "./api";
import { auraBounds, drawAura, drawAuraFront, setAuraDeskShift } from "./aura";
import { PIECE_NAME, drawFurniture, loadFurniture, visiblePieces } from "./furniture";
import type { PixelCanvas } from "./pixel";
import {
  type Principal, type PrincipalArt, drawPrincipal, principalBounds, principalSeated, principalTip,
} from "./principal";
import { type Rect, drawSky, minutesNow } from "./sky";
import { type Sprite, clearBounds, loadSprite, spriteBounds } from "./sprites";

export const SCENE_W = 256;
export const SCENE_H = 144;
/** y of the floor line where the desk stands. */
const FLOOR_Y = 129;
/** The desk's x in the attic dorm; the aura and ritual runes are placed relative to it. */
const DORM_DESK_X = 60;

/**
 * Where the desk stands in each room, and the room's hover label. `front` is a part of the
 * background redrawn over the principal while she sits (her big desk hides her legs).
 */
const ROOMS: Record<string, { deskX: number; tip: string; front?: Rect }> = {
  dorm: { deskX: DORM_DESK_X, tip: "THE ATTIC DORM. UPGRADES FURNISH IT" },
  library: { deskX: 60, tip: "THE LIBRARY" },
  alchemy: { deskX: 60, tip: "THE ALCHEMY LAB" },
  greenhouse: { deskX: 60, tip: "THE GREENHOUSE" },
  tower: { deskX: 60, tip: "THE ASTRONOMY TOWER" },
  hall: { deskX: 60, tip: "THE GREAT HALL" },
  office: { deskX: 4, tip: "THE PRINCIPAL'S OFFICE", front: { x: 194, y: 98, w: 40, h: 33 } },
};
export const ROOM_IDS = Object.keys(ROOMS);
export const CHARACTER_IDS = ["apprentice", "aster", "lilian", "oliv", "bela", "aman"];

const room = (id: string) => ROOMS[id] ?? ROOMS.dorm;
/** How far the desk is from where it stands in the dorm (moves the aura and runes along). */
export const deskShift = (location: string) => room(location).deskX - DORM_DESK_X;

export type Pose = "idle" | "typing" | "sleeping";

export interface SceneState {
  pose: Pose;
  /** Animation frame counter. */
  frame: number;
  /** Upgrade levels decide which furniture is in the dorm. */
  upgrades: Upgrades;
  /** Rank whose floor sigil to draw (0-based), or null when the aura is off. */
  aura: number | null;
  /** Clock for the aura's slow animation (and the principal's). */
  ms: number;
  /** Character at the desk and room shown (ids). */
  character: string;
  location: string;
  /** The principal, in her office only. */
  principal: Principal | null;
}

export interface DeskArt {
  /** At the desk, single frame. */
  idle?: Sprite;
  /** Writing animation strip, same frame size as `idle`. */
  typing?: Sprite;
  /** Asleep at the desk (optional; otherwise idle + floating z's). */
  sleeping?: Sprite;
}

export interface SceneArt {
  /** Room backgrounds by id, with where their window glass is (their see-through area). */
  rooms: Map<string, { sprite: Sprite; window: Rect | null }>;
  /** Desk sprites by character id. */
  characters: Map<string, DeskArt>;
  principal: PrincipalArt;
  /** Furniture sprites by name (dorm only). */
  furniture?: Map<string, Sprite>;
}

const DESK_FRAME_W = 96;
const PRINCIPAL_FRAME_W = 56;

export const emptySceneArt = (): SceneArt => ({ rooms: new Map(), characters: new Map(), principal: {} });

/** Loads whatever art exists; missing files simply stay undefined. */
export async function loadSceneArt(onUpdate: (art: SceneArt) => void): Promise<void> {
  const art = emptySceneArt();
  const tryLoad = async (url: string, frameWidth: number | undefined, put: (s: Sprite) => void) => {
    try {
      put(await loadSprite(url, frameWidth));
      onUpdate(art);
    } catch {
      // not drawn yet: keep the placeholder
    }
  };
  const desk = (id: string) => {
    let d = art.characters.get(id);
    if (!d) art.characters.set(id, (d = {}));
    return d;
  };
  await Promise.all([
    loadFurniture((f) => {
      art.furniture = f;
      onUpdate(art);
    }),
    ...ROOM_IDS.map((id) =>
      tryLoad(`/sprites/locations/${id}.png`, undefined, (s) => art.rooms.set(id, { sprite: s, window: clearBounds(s) })),
    ),
    ...CHARACTER_IDS.flatMap((id) =>
      (["idle", "typing", "sleeping"] as const).map((pose) =>
        tryLoad(`/sprites/characters/${id}_${pose}.png`, DESK_FRAME_W, (s) => (desk(id)[pose] = s)),
      ),
    ),
    ...(["read", "glare", "stand", "walk", "tap"] as const).map((pose) =>
      tryLoad(`/sprites/characters/principal_${pose}.png`, PRINCIPAL_FRAME_W, (s) => (art.principal[pose] = s)),
    ),
  ]);
}

/** The desk sprites to show: the chosen character's, or the apprentice's while those load. */
function deskArt(s: SceneState, art: SceneArt): DeskArt {
  const d = art.characters.get(s.character);
  return d?.idle ? d : art.characters.get("apprentice") ?? {};
}

/** Whether the room shown is the dorm (also while another room's art is missing). */
const inDorm = (s: SceneState, art: SceneArt) => s.location === "dorm" || !art.rooms.has(s.location);

/** A sprite with a thin parchment rim so it reads over busy backgrounds. */
function haloSprite(pc: PixelCanvas, sp: Sprite, frame: number, x: number, y: number, flip = false): void {
  pc.halo(sp, frame, x, y, flip);
  pc.sprite(sp, frame, x, y, flip);
}

export function drawScene(pc: PixelCanvas, ox: number, oy: number, s: SceneState, art: SceneArt): void {
  const dorm = inDorm(s, art);
  const bg = art.rooms.get(dorm ? "dorm" : s.location);
  if (bg) {
    if (bg.window) {
      const now = new Date();
      const w = bg.window;
      drawSky(pc, { x: ox + w.x, y: oy + w.y, w: w.w, h: w.h }, minutesNow(now), now.getTime() / 1000);
    }
    pc.sprite(bg.sprite, 0, ox, oy);
  } else drawPlaceholderRoom(pc, ox, oy);

  const location = dorm ? "dorm" : s.location;
  const furniture = dorm ? art.furniture ?? new Map<string, Sprite>() : new Map<string, Sprite>();
  const desk = deskArt(s, art);
  setAuraDeskShift(deskShift(location));
  drawFurniture(pc, ox, oy, s.upgrades, "back", furniture);
  if (s.principal && !dorm) {
    drawPrincipal(s.principal, art.principal, s.ms, ox, oy + FLOOR_Y, (sp, f, x, y, flip) => haloSprite(pc, sp, f, x, y, flip));
    const front = room(location).front;
    if (front && bg && principalSeated(s.principal)) {
      pc.spritePart(bg.sprite, 0, front.x, front.y, front.w, front.h, ox + front.x, oy + front.y);
    }
  }
  if (s.aura !== null && desk.idle) drawAura(pc, s.aura, s.ms);
  drawStudent(pc, ox + room(location).deskX, oy, s, desk);
  if (s.aura !== null && desk.idle) drawAuraFront(pc, s.aura, s.ms);
  drawFurniture(pc, ox, oy, s.upgrades, "front", furniture);
}

function drawStudent(pc: PixelCanvas, x: number, oy: number, s: SceneState, art: DeskArt): void {
  const desk = art.idle;
  if (!desk) return;
  const y = oy + FLOOR_Y - desk.h + 1;

  if (s.pose === "typing" && art.typing) {
    haloSprite(pc, art.typing, s.frame, x, y);
  } else if (s.pose === "sleeping" && art.sleeping) {
    haloSprite(pc, art.sleeping, Math.floor(s.frame / 2), x, y);
  } else {
    haloSprite(pc, desk, 0, x, y);
  }

  if (SNOWY.has(s.character)) drawSnow(pc, x, y, s.ms);

  if (s.pose === "sleeping") {
    // Floating z's rising from the sleeping student
    for (let i = 0; i < 3; i++) {
      const t = (s.frame + i * 4) % 12;
      const zx = x + 44 + i * 7 + Math.round(Math.sin((s.frame + i * 3) / 2));
      const zy = y + 14 - t * 2;
      if (zy > oy + 2) pc.text(i % 2 === 0 ? "z" : "Z", zx, zy);
    }
  }
}

/** Characters with snow drifting around them (Lilian's winter form). */
const SNOWY = new Set(["lilian"]);
/** How often the snow needs a new frame (it moves about a pixel per step). */
export const SNOW_STEP_MS = 200;
export const hasSnow = (character: string) => SNOWY.has(character);

/**
 * Snowflakes drifting down around the desk sprite at (x, y). Driven by the clock, not the
 * animation frame, so the flakes fall steadily instead of jumping back when a loop restarts.
 * Inverted pixels, so they show on parchment and on dark areas alike.
 */
function drawSnow(pc: PixelCanvas, x: number, y: number, ms: number): void {
  const top = y - 4, height = 62, t = ms / 1000;
  for (let i = 0; i < 7; i++) {
    const speed = 3 + (i % 3); // px per second
    const fall = (t * speed + i * 23) % height;
    const fx = Math.round(x + 4 + ((i * 37) % 62) + Math.sin(t * 0.6 + i * 1.7) * 3);
    const fy = Math.round(top + fall);
    if (i % 2) {
      pc.invert(fx, fy, 1, 1);
    } else {
      pc.invert(fx, fy - 1, 1, 1); pc.invert(fx - 1, fy, 1, 1); pc.invert(fx + 1, fy, 1, 1); pc.invert(fx, fy + 1, 1, 1);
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

export interface SceneTip {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  tip: string;
}

const TRACK_NAME = { quill: "ENCHANTED QUILL", insight: "INSIGHT", capacity: "ARCANE CAPACITY" } as const;

/** Hover labels for what's in the room, back to front (later entries win). */
export function sceneTips(s: SceneState, art: SceneArt, extra: { apprentice: string; sigil: string }): SceneTip[] {
  const dorm = inDorm(s, art);
  const location = dorm ? "dorm" : s.location;
  const tips: SceneTip[] = [{ id: "scene-room", x: 0, y: 0, w: SCENE_W, h: SCENE_H, tip: room(location).tip }];
  if (dorm && art.rooms.has("dorm")) tips.push({ id: "scene-bed", x: 178, y: 84, w: 70, h: 42, tip: "THE STUDENT'S BED" });
  const window = art.rooms.get(location)?.window;
  if (window) {
    const m = minutesNow();
    const hh = String(Math.floor(m / 60) % 24).padStart(2, "0"), mm = String(Math.floor(m % 60)).padStart(2, "0");
    const part = m < 300 ? "NIGHT" : m < 420 ? "DAWN" : m < 1080 ? "DAY" : m < 1200 ? "DUSK" : "NIGHT";
    tips.push({ id: "scene-window", ...window, tip: `THE WINDOW: ${part} SKY, ${hh}:${mm}` });
  }
  const furniture = dorm ? art.furniture ?? new Map<string, Sprite>() : new Map<string, Sprite>();
  const pieceTips = (layer: "back" | "front") =>
    visiblePieces(s.upgrades)
      .filter((p) => p.layer === layer)
      .forEach((p) => {
        const sp = furniture.get(p.art);
        if (!sp) return;
        const b = opaqueBounds(sp);
        tips.push({
          id: `scene-${p.art}-${p.x}`, x: p.x + b.x, y: p.bottom - sp.h + b.y, w: b.w, h: b.h,
          tip: `${PIECE_NAME[p.art] ?? p.art.toUpperCase()}, FROM ${TRACK_NAME[p.track]} LEVEL ${p.from}`,
        });
      });
  pieceTips("back");
  if (s.principal && !dorm) {
    const b = principalBounds(s.principal, art.principal, FLOOR_Y);
    if (b) tips.push({ id: "scene-principal", ...b, tip: principalTip(s.principal) });
  }
  const desk = deskArt(s, art).idle;
  const sigil = s.aura !== null && desk ? auraBounds(s.aura) : null;
  if (sigil) tips.push({ id: "scene-sigil", ...sigil, tip: extra.sigil });
  if (desk) {
    const b = opaqueBounds(desk);
    tips.push({ id: "scene-apprentice", x: room(location).deskX + b.x, y: FLOOR_Y - desk.h + 1 + b.y, w: b.w, h: b.h, tip: extra.apprentice });
  }
  pieceTips("front");
  return tips;
}

const boundsCache = new WeakMap<Sprite, { x: number; y: number; w: number; h: number }>();

/** The box around a sprite's non-clear pixels (first frame), so hovering empty space doesn't count. */
function opaqueBounds(sp: Sprite): { x: number; y: number; w: number; h: number } {
  let b = boundsCache.get(sp);
  if (!b) {
    b = spriteBounds(sp);
    boundsCache.set(sp, b);
  }
  return b;
}
