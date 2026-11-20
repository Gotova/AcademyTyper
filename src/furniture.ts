// Furniture that appears in the dorm as upgrades are bought. Each upgrade track furnishes its
// own part of the room: the Quill the writing corner, Insight the study wall, Arcane Capacity
// the floor. Positions are in scene pixels: x = left edge, bottom = the row the piece stands
// on. "back" pieces are drawn behind the apprentice, "front" pieces in front of him.

import type { Upgrade, Upgrades } from "./api";
import type { PixelCanvas } from "./pixel";
import { type Sprite, loadSprite } from "./sprites";

export interface Piece {
  /** File name in public/sprites/furniture (without .png). */
  art: string;
  x: number;
  bottom: number;
  layer: "back" | "front";
  track: Upgrade;
  /** Appears at this level of its track... */
  from: number;
  /** ...and disappears at this one (e.g. the short shelf when the tall one arrives). */
  until?: number;
}

export const PIECES: Piece[] = [
  // Enchanted Quill: the writing corner
  { art: "inkwell", x: 139, bottom: 104, layer: "front", track: "quill", from: 1 },
  { art: "parchment", x: 138, bottom: 131, layer: "front", track: "quill", from: 3 },
  // The sill slopes: its surface is around row 92 on the right and row 95 on the left.
  { art: "plant", x: 11, bottom: 96, layer: "back", track: "quill", from: 5 },
  { art: "hourglass", x: 24, bottom: 93, layer: "back", track: "quill", from: 5 },
  { art: "candelabra", x: 174, bottom: 101, layer: "back", track: "quill", from: 7 },
  { art: "lantern", x: 77, bottom: 76, layer: "back", track: "quill", from: 10 },

  // Insight: the study wall
  { art: "shelf_short", x: 146, bottom: 112, layer: "back", track: "insight", from: 1, until: 5 },
  { art: "owl", x: 150, bottom: 88, layer: "back", track: "insight", from: 3, until: 5 },
  { art: "shelf_tall", x: 134, bottom: 112, layer: "back", track: "insight", from: 5 },
  { art: "owl", x: 140, bottom: 69, layer: "back", track: "insight", from: 5 },
  { art: "starchart", x: 108, bottom: 70, layer: "back", track: "insight", from: 7 },
  { art: "portrait", x: 96, bottom: 58, layer: "back", track: "insight", from: 10 },

  // Arcane Capacity: the floor
  { art: "rug", x: 92, bottom: 131, layer: "back", track: "capacity", from: 1 },
  { art: "globe", x: 56, bottom: 131, layer: "front", track: "capacity", from: 2 },
  { art: "lectern", x: 18, bottom: 131, layer: "front", track: "capacity", from: 3 },
  { art: "cauldron", x: 40, bottom: 131, layer: "front", track: "capacity", from: 4 },
  { art: "crystalball", x: 152, bottom: 131, layer: "front", track: "capacity", from: 5 },
];

export function visiblePieces(levels: Upgrades): Piece[] {
  return PIECES.filter((p) => levels[p.track] >= p.from && (p.until === undefined || levels[p.track] < p.until));
}

/** Loads every furniture sprite that exists; missing ones are simply skipped. */
export async function loadFurniture(onUpdate: (art: Map<string, Sprite>) => void): Promise<void> {
  const art = new Map<string, Sprite>();
  const names = [...new Set(PIECES.map((p) => p.art))];
  await Promise.all(
    names.map(async (name) => {
      try {
        art.set(name, await loadSprite(`/sprites/furniture/${name}.png`));
        onUpdate(art);
      } catch {
        // not drawn yet
      }
    }),
  );
}

export function drawFurniture(
  pc: PixelCanvas,
  ox: number,
  oy: number,
  levels: Upgrades,
  layer: Piece["layer"],
  art: Map<string, Sprite>,
): void {
  for (const p of visiblePieces(levels)) {
    if (p.layer !== layer) continue;
    const s = art.get(p.art);
    if (s) pc.sprite(s, 0, ox + p.x, oy + p.bottom - s.h);
  }
}

/** What each piece is called when you hover it. */
export const PIECE_NAME: Record<string, string> = {
  inkwell: "INKWELL", parchment: "STACK OF PARCHMENT", plant: "POTTED PLANT", hourglass: "HOURGLASS",
  candelabra: "CANDELABRA", lantern: "WALL LANTERN", shelf_short: "SMALL BOOKSHELF", owl: "OWL",
  shelf_tall: "TALL BOOKSHELF", starchart: "STAR CHART", portrait: "PORTRAIT", rug: "RUG", globe: "GLOBE",
  lectern: "LECTERN", cauldron: "CAULDRON", crystalball: "CRYSTAL BALL",
};
