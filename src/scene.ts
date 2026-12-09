// The room scene (fills the 256 x 144 window), drawn from the sprite art in public/sprites. Any
// see-through hole in the room (its window glass) shows the live sky behind it.

import type { Upgrades } from "./api";
import { auraBounds, drawAura, drawAuraFront, setAuraDeskShift } from "./aura";
import { type Furniture, drawFurniture, loadFurniture, noFurniture, visiblePieces } from "./furniture";
import { CHARACTERS, UPGRADE_INFO } from "./names";
import type { PixelCanvas, Rect, Region } from "./pixel";
import {
  type Principal, type PrincipalArt, drawPrincipal, principalBounds, principalSeated, principalTip,
} from "./principal";
import { drawSky, minutesNow } from "./sky";
import { type Sprite, bounds, loadSprite } from "./sprites";

export const SCENE_W = 256;
export const SCENE_H = 144;
/** y of the floor line where the desk stands. */
const FLOOR_Y = 129;
/** The desk's x in the attic dorm; the aura and ritual runes are placed relative to it. */
const DORM_DESK_X = 60;

/**
 * Each room: where the desk stands, its hover label in the scene and its text in the spellbook.
 * `front` is a part of the background redrawn over the principal while she sits (her big desk
 * hides her legs). Names and unlock rules come from the core (game.rs LOCATIONS).
 */
export const ROOMS: Record<string, { deskX: number; tip: string; about: string; front?: Rect }> = {
  dorm: { deskX: DORM_DESK_X, tip: "THE ATTIC DORM. UPGRADES FURNISH IT", about: "YOUR ATTIC ROOM. THE UPGRADES YOU BUY FURNISH IT." },
  library: { deskX: 60, tip: "THE LIBRARY", about: "TALL SHELVES AND A ROLLING LADDER. QUIET, MOSTLY." },
  alchemy: { deskX: 60, tip: "THE ALCHEMY LAB", about: "SHELVES OF VIALS AND A CAULDRON THAT IS NEVER QUITE COLD." },
  greenhouse: { deskX: 60, tip: "THE GREENHOUSE", about: "GLASS WALLS, VINES AND THE SMELL OF WET SOIL." },
  tower: { deskX: 60, tip: "THE ASTRONOMY TOWER", about: "A BRASS TELESCOPE UNDER THE DOME. BEST AT NIGHT." },
  hall: { deskX: 60, tip: "THE GREAT HALL", about: "HIGH ARCHES, BANNERS AND LONG TABLES." },
  office: {
    deskX: 4, tip: "THE PRINCIPAL'S OFFICE", front: { x: 194, y: 98, w: 40, h: 33 },
    about: "PORTRAITS, A FIREPLACE AND A VERY LARGE DESK. THE PRINCIPAL WORKS HERE. SHE DOES NOT LIKE NOISE.",
  },
};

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
  /** Rank whose floor sigil to draw (0-based). */
  aura: number;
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
  /** The dorm's furniture table and sprites. */
  furniture?: Furniture;
}

const DESK_FRAME_W = 96;
const PRINCIPAL_FRAME_W = 56;

export const emptySceneArt = (): SceneArt => ({ rooms: new Map(), characters: new Map(), principal: {} });

/** Loads all the scene's art at once (a missing file is simply left out). */
export async function loadSceneArt(): Promise<SceneArt> {
  const art = emptySceneArt();
  const tryLoad = async (url: string, frameWidth: number | undefined, put: (s: Sprite) => void) => {
    try {
      put(await loadSprite(url, frameWidth));
    } catch {
      // not drawn yet
    }
  };
  const desk = (id: string) => {
    let d = art.characters.get(id);
    if (!d) art.characters.set(id, (d = {}));
    return d;
  };
  await Promise.all([
    loadFurniture().then((f) => (art.furniture = f)),
    ...Object.keys(ROOMS).map((id) =>
      tryLoad(`/sprites/locations/${id}.png`, undefined, (s) => art.rooms.set(id, { sprite: s, window: bounds(s, true) })),
    ),
    ...CHARACTERS.map((c) => c.id).flatMap((id) =>
      (["idle", "typing", "sleeping"] as const).map((pose) =>
        tryLoad(`/sprites/characters/${id}_${pose}.png`, DESK_FRAME_W, (s) => (desk(id)[pose] = s)),
      ),
    ),
    ...(["read", "glare", "stand", "walk", "tap"] as const).map((pose) =>
      tryLoad(`/sprites/characters/principal_${pose}.png`, PRINCIPAL_FRAME_W, (s) => (art.principal[pose] = s)),
    ),
  ]);
  return art;
}

/** The desk sprites to show: the chosen character's, or the apprentice's while those load. */
function deskArt(s: SceneState, art: SceneArt): DeskArt {
  const d = art.characters.get(s.character);
  return d?.idle ? d : art.characters.get("apprentice") ?? {};
}

/** A sprite with a thin parchment rim so it reads over busy backgrounds. */
function haloSprite(pc: PixelCanvas, sp: Sprite, frame: number, x: number, y: number, flip = false): void {
  pc.halo(sp, frame, x, y, flip);
  pc.sprite(sp, frame, x, y, flip);
}

/** Furniture shows in the dorm only (bought with upgrades). */
const furnitureIn = (s: SceneState, art: SceneArt) => (s.location === "dorm" && art.furniture) || noFurniture();

export function drawScene(pc: PixelCanvas, s: SceneState, art: SceneArt): void {
  const bg = art.rooms.get(s.location);
  if (bg) {
    if (bg.window) {
      const now = new Date();
      drawSky(pc, bg.window, minutesNow(now), now.getTime() / 1000);
    }
    pc.sprite(bg.sprite, 0, 0, 0);
  }
  const furniture = furnitureIn(s, art);
  const desk = deskArt(s, art);
  setAuraDeskShift(deskShift(s.location));
  drawFurniture(pc, furniture, s.upgrades, false);
  if (s.principal) {
    drawPrincipal(s.principal, art.principal, s.ms, FLOOR_Y, (sp, f, x, y, flip) => haloSprite(pc, sp, f, x, y, flip));
    const front = room(s.location).front;
    if (front && bg && principalSeated(s.principal)) {
      pc.spritePart(bg.sprite, 0, front.x, front.y, front.w, front.h, front.x, front.y);
    }
  }
  if (desk.idle) drawAura(pc, s.aura, s.ms);
  drawStudent(pc, room(s.location).deskX, s, desk);
  if (desk.idle) drawAuraFront(pc, s.aura, s.ms);
  drawFurniture(pc, furniture, s.upgrades, true);
}

function drawStudent(pc: PixelCanvas, x: number, s: SceneState, art: DeskArt): void {
  const desk = art.idle;
  if (!desk) return;
  const y = FLOOR_Y - desk.h + 1;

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
      if (zy > 2) pc.text(i % 2 === 0 ? "z" : "Z", zx, zy);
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
export function drawSnow(pc: PixelCanvas, x: number, y: number, ms: number, scale = 1): void {
  const height = 62, t = ms / 1000;
  const flip = (px: number, py: number) => pc.invert(x + px * scale, y + py * scale, scale, scale);
  for (let i = 0; i < 7; i++) {
    const speed = 3 + (i % 3); // px per second
    const fall = (t * speed + i * 23) % height;
    const fx = Math.round(4 + ((i * 37) % 62) + Math.sin(t * 0.6 + i * 1.7) * 3);
    const fy = Math.round(-4 + fall);
    if (i % 2) {
      flip(fx, fy);
    } else {
      flip(fx, fy - 1); flip(fx - 1, fy); flip(fx + 1, fy); flip(fx, fy + 1);
    }
  }
}

/** Hover labels for what's in the room, back to front (later entries win). */
export function sceneTips(s: SceneState, art: SceneArt, extra: { apprentice: string; sigil: string }): Region[] {
  const location = s.location;
  const tips: Region[] = [{ id: "scene-room", x: 0, y: 0, w: SCENE_W, h: SCENE_H, tip: room(location).tip }];
  if (location === "dorm") tips.push({ id: "scene-bed", x: 178, y: 84, w: 70, h: 42, tip: "THE STUDENT'S BED" });
  const window = art.rooms.get(location)?.window;
  if (window) {
    const m = minutesNow();
    const hh = String(Math.floor(m / 60) % 24).padStart(2, "0"), mm = String(Math.floor(m % 60)).padStart(2, "0");
    const part = m < 300 ? "NIGHT" : m < 420 ? "DAWN" : m < 1080 ? "DAY" : m < 1200 ? "DUSK" : "NIGHT";
    tips.push({ id: "scene-window", ...window, tip: `THE WINDOW: ${part} SKY, ${hh}:${mm}` });
  }
  const furniture = furnitureIn(s, art);
  const pieceTips = (front: boolean) =>
    visiblePieces(furniture, s.upgrades)
      .filter((p) => p.front === front)
      .forEach((p) => {
        const sp = furniture.sprites.get(p.art);
        if (!sp) return;
        const b = opaqueBounds(sp);
        tips.push({
          id: `scene-${p.art}-${p.x}`, x: p.x + b.x, y: p.bottom - sp.h + b.y, w: b.w, h: b.h,
          tip: `${p.name}, FROM ${UPGRADE_INFO[p.track].name} LEVEL ${p.from}`,
        });
      });
  pieceTips(false);
  if (s.principal) {
    const b = principalBounds(s.principal, art.principal, FLOOR_Y);
    if (b) tips.push({ id: "scene-principal", ...b, tip: principalTip(s.principal) });
  }
  const desk = deskArt(s, art).idle;
  const sigil = desk ? auraBounds(s.aura) : null;
  if (sigil) tips.push({ id: "scene-sigil", ...sigil, tip: extra.sigil });
  if (desk) {
    const b = opaqueBounds(desk);
    tips.push({ id: "scene-apprentice", x: room(location).deskX + b.x, y: FLOOR_Y - desk.h + 1 + b.y, w: b.w, h: b.h, tip: extra.apprentice });
  }
  pieceTips(true);
  return tips;
}

const boundsCache = new WeakMap<Sprite, Rect>();

/** The box around a sprite's visible pixels (first frame), so hovering empty space doesn't count. */
function opaqueBounds(sp: Sprite): Rect {
  let b = boundsCache.get(sp);
  if (!b) {
    b = bounds(sp, false) ?? { x: 0, y: 0, w: sp.w, h: sp.h };
    boundsCache.set(sp, b);
  }
  return b;
}
