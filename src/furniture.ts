// Furniture that appears in the dorm as upgrades are bought. The table itself lives in the shared
// display library (crates/desk-render/src/dorm.rs), so the app, the display preview and the board
// all place it the same way; the window asks the core for it once.

import { invoke } from "@tauri-apps/api/core";
import type { Upgrade, Upgrades } from "./api";
import type { PixelCanvas } from "./pixel";
import { type Sprite, loadSprite } from "./sprites";

export interface Piece {
  /** File name in public/sprites/furniture (without .png). */
  art: string;
  /** What it is called when you hover it. */
  name: string;
  /** Left edge and the row it stands on, in scene pixels. */
  x: number;
  bottom: number;
  /** Drawn in front of the student (otherwise behind). */
  front: boolean;
  track: Upgrade;
  /** Appears at this level of its track... */
  from: number;
  /** ...and disappears at this one (e.g. the short shelf when the tall one arrives). */
  until: number | null;
}

export interface Furniture {
  pieces: Piece[];
  /** Sprites by art name; missing ones are simply skipped. */
  sprites: Map<string, Sprite>;
}

export const noFurniture = (): Furniture => ({ pieces: [], sprites: new Map() });

export function visiblePieces(f: Furniture, levels: Upgrades): Piece[] {
  return f.pieces.filter((p) => levels[p.track] >= p.from && (p.until === null || levels[p.track] < p.until));
}

/** Loads the table and every furniture sprite that exists. */
export async function loadFurniture(): Promise<Furniture> {
  const f: Furniture = { pieces: await invoke<Piece[]>("dorm_furniture"), sprites: new Map() };
  const names = [...new Set(f.pieces.map((p) => p.art))];
  await Promise.all(
    names.map(async (name) => {
      try {
        f.sprites.set(name, await loadSprite(`/sprites/furniture/${name}.png`));
      } catch {
        // not drawn yet
      }
    }),
  );
  return f;
}

export function drawFurniture(pc: PixelCanvas, f: Furniture, levels: Upgrades, front: boolean): void {
  for (const p of visiblePieces(f, levels)) {
    if (p.front !== front) continue;
    const s = f.sprites.get(p.art);
    if (s) pc.sprite(s, 0, p.x, p.bottom - s.h);
  }
}
