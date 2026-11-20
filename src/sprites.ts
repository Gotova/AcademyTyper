// Loads two-tone sprite sheets. Any PNG works: transparent pixels stay see-through, dark
// pixels become ink and light pixels become (opaque) parchment. Animations are horizontal
// strips of equally wide frames.

export const CLEAR = 0;
export const PAPER = 1;
export const INK = 2;

export interface Sprite {
  /** Width and height of one frame. */
  w: number;
  h: number;
  frames: number;
  /** One Uint8Array of CLEAR / PAPER / INK per frame, row by row. */
  pixels: Uint8Array[];
}

const cache = new Map<string, Promise<Sprite>>();

/** Bounding box of the see-through pixels of frame 0 (e.g. a window cut into a room). */
export function clearBounds(s: Sprite): { x: number; y: number; w: number; h: number } | null {
  let x0 = s.w, y0 = s.h, x1 = -1, y1 = -1;
  const px = s.pixels[0];
  for (let y = 0; y < s.h; y++)
    for (let x = 0; x < s.w; x++)
      if (px[y * s.w + x] === CLEAR) {
        x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
      }
  return x1 < 0 ? null : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}

export function loadSprite(url: string, frameWidth?: number): Promise<Sprite> {
  const key = `${url}#${frameWidth ?? ""}`;
  let p = cache.get(key);
  if (!p) {
    p = decode(url, frameWidth);
    cache.set(key, p);
  }
  return p;
}

async function decode(url: string, frameWidth?: number): Promise<Sprite> {
  const img = new Image();
  img.src = url;
  await img.decode();
  const canvas = document.createElement("canvas");
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  ctx.drawImage(img, 0, 0);
  const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);

  const w = frameWidth ?? canvas.width;
  const h = canvas.height;
  const frames = Math.max(1, Math.floor(canvas.width / w));
  const pixels: Uint8Array[] = [];
  for (let f = 0; f < frames; f++) {
    const out = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const o = (y * canvas.width + f * w + x) * 4;
        if (data[o + 3] < 128) continue;
        const lum = (0.2126 * data[o] + 0.7152 * data[o + 1] + 0.0722 * data[o + 2]) / 255;
        out[y * w + x] = lum < 0.5 ? INK : PAPER;
      }
    }
    pixels.push(out);
  }
  return { w, h, frames, pixels };
}

/** Bounding box of the visible (non-clear) pixels of frame 0. */
export function spriteBounds(s: Sprite): { x: number; y: number; w: number; h: number } {
  let x0 = s.w, y0 = s.h, x1 = -1, y1 = -1;
  const px = s.pixels[0];
  for (let y = 0; y < s.h; y++)
    for (let x = 0; x < s.w; x++)
      if (px[y * s.w + x] !== CLEAR) {
        x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
      }
  return x1 < 0 ? { x: 0, y: 0, w: s.w, h: s.h } : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}
