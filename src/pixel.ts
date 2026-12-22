// Two-colour pixel renderer. Everything is drawn into a 1-bit "ink" buffer at native
// resolution; `present` turns it into ink-on-parchment pixels (the app is always light). Small
// mode's fade uses an ordered dither, so every pixel is always exactly one of the two colours.

import { type FontSize, glyph, spacing, textWidth } from "./font";
import { CLEAR, INK as INK_PIXEL, type Sprite } from "./sprites";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** An area of a window that reacts to the mouse. */
export interface Region extends Rect {
  id: string;
  /** Clickable when set. */
  action?: () => void;
  /** Shown in the bottom strip while hovered. */
  tip?: string;
}

/** The pixels of a sprite frame (any frame number wraps around). */
const framePixels = (s: Sprite, frame: number) => s.pixels[((frame % s.frames) + s.frames) % s.frames];

type RGB = [number, number, number];
const PARCHMENT: RGB = [0xee, 0xe0, 0xc2];
const INK: RGB = [0x33, 0x28, 0x5a];

/** 8x8 Bayer matrix, thresholds in (0, 1). */
const BAYER: Float32Array = (() => {
  let m = [[0]];
  for (let size = 1; size < 8; size *= 2) {
    const next: number[][] = [];
    for (let y = 0; y < size * 2; y++) {
      next.push([]);
      for (let x = 0; x < size * 2; x++) {
        const base = m[y % size][x % size] * 4;
        const quadrant = [0, 2, 3, 1][(y >= size ? 2 : 0) + (x >= size ? 1 : 0)];
        next[y].push(base + quadrant);
      }
    }
    m = next;
  }
  return Float32Array.from(m.flat(), (v) => (v + 0.5) / 64);
})();

export type Align = "left" | "center" | "right";

const CROWN = ["#.#.#", "#####", "#####"];

export class PixelCanvas {
  readonly w: number;
  readonly h: number;
  private ink: Uint8Array;
  /** Pixels that are always see-through (the cut corners of the frame). */
  private outside: Uint8Array;
  private ctx: CanvasRenderingContext2D;
  private image: ImageData;

  constructor(canvas: HTMLCanvasElement, w: number, h: number, scale: number) {
    this.w = w;
    this.h = h;
    canvas.width = w;
    canvas.height = h;
    canvas.style.width = `${w * scale}px`;
    canvas.style.height = `${h * scale}px`;
    this.ctx = canvas.getContext("2d")!;
    this.image = this.ctx.createImageData(w, h);
    this.ink = new Uint8Array(w * h);
    this.outside = new Uint8Array(w * h);
  }

  clear(): void {
    this.ink.fill(0);
  }

  private clips: Rect[] = [];

  /** Restricts drawing to a rectangle until popClip(). */
  pushClip(r: Rect): void {
    this.clips.push(r);
  }

  popClip(): void {
    this.clips.pop();
  }

  px(x: number, y: number, on = 1): void {
    if (x < 0 || y < 0 || x >= this.w || y >= this.h) return;
    const c = this.clips[this.clips.length - 1];
    if (c && (x < c.x || y < c.y || x >= c.x + c.w || y >= c.y + c.h)) return;
    this.ink[y * this.w + x] = on;
  }

  rect(x: number, y: number, w: number, h: number, on = 1): void {
    for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) this.px(i, j, on);
  }

  /** Inverts a rectangle (used for hover highlights). */
  invert(x: number, y: number, w: number, h: number): void {
    for (let j = y; j < y + h; j++)
      for (let i = x; i < x + w; i++) {
        if (i >= 0 && j >= 0 && i < this.w && j < this.h) this.ink[j * this.w + i] ^= 1;
      }
  }

  box(x: number, y: number, w: number, h: number): void {
    this.rect(x, y, w, 1);
    this.rect(x, y + h - 1, w, 1);
    this.rect(x, y, 1, h);
    this.rect(x + w - 1, y, 1, h);
  }

  line(x0: number, y0: number, x1: number, y1: number): void {
    const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0);
    const sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
    let err = dx + dy;
    for (;;) {
      this.px(x0, y0);
      if (x0 === x1 && y0 === y1) return;
      const e2 = 2 * err;
      if (e2 >= dy) { err += dy; x0 += sx; }
      if (e2 <= dx) { err += dx; y0 += sy; }
    }
  }

  /**
   * Clears a 1 px parchment rim around a sprite frame's visible pixels, so a figure stays
   * readable in front of a busy background. Draw the sprite itself afterwards.
   */
  halo(s: Sprite, frame: number, x: number, y: number, flip = false): void {
    const px = framePixels(s, frame);
    const solid = (i: number, j: number) => i >= 0 && j >= 0 && i < s.w && j < s.h && px[j * s.w + (flip ? s.w - 1 - i : i)] !== CLEAR;
    for (let j = -1; j <= s.h; j++) {
      const ty = y + j;
      if (ty < 0 || ty >= this.h) continue;
      for (let i = -1; i <= s.w; i++) {
        const tx = x + i;
        if (tx < 0 || tx >= this.w || solid(i, j)) continue;
        if (solid(i - 1, j) || solid(i + 1, j) || solid(i, j - 1) || solid(i, j + 1)) this.ink[ty * this.w + tx] = 0;
      }
    }
  }

  /** Draws a rectangle cut from a sprite frame at (x, y), e.g. a desk that stands in front of someone. */
  spritePart(s: Sprite, frame: number, sx: number, sy: number, w: number, h: number, x: number, y: number): void {
    const px = framePixels(s, frame);
    for (let j = 0; j < h; j++) {
      const ty = y + j;
      if (ty < 0 || ty >= this.h || sy + j < 0 || sy + j >= s.h) continue;
      for (let i = 0; i < w; i++) {
        const tx = x + i;
        if (tx < 0 || tx >= this.w || sx + i < 0 || sx + i >= s.w) continue;
        const v = px[(sy + j) * s.w + sx + i];
        if (v !== CLEAR) this.ink[ty * this.w + tx] = v === INK_PIXEL ? 1 : 0;
      }
    }
  }

  /**
   * Draws one frame of a sprite. Parchment pixels cover what's behind; clear ones don't.
   * `flip` mirrors it left to right (a character walking the other way).
   */
  sprite(s: Sprite, frame: number, x: number, y: number, flip = false): void {
    const px = framePixels(s, frame);
    for (let j = 0; j < s.h; j++) {
      const ty = y + j;
      if (ty < 0 || ty >= this.h) continue;
      for (let i = 0; i < s.w; i++) {
        const v = px[j * s.w + (flip ? s.w - 1 - i : i)];
        const tx = x + i;
        if (v === CLEAR || tx < 0 || tx >= this.w) continue;
        this.ink[ty * this.w + tx] = v === INK_PIXEL ? 1 : 0;
      }
    }
  }

  /** Draws text with a bitmap font (each pixel `scale` x `scale`); returns its width. */
  text(text: string, x: number, y: number, align: Align = "left", on = 1, size: FontSize = "big", scale = 1): number {
    const width = textWidth(text, size) * scale;
    let cx = align === "center" ? Math.round(x - width / 2) : align === "right" ? x - width : x;
    for (const ch of text) {
      const g = glyph(ch, size);
      for (const [gx, gy] of g.pixels) this.rect(cx + gx * scale, y + gy * scale, scale, scale, on);
      cx += (g.width + spacing(size)) * scale;
    }
    return width;
  }

  /** A copy of everything drawn so far (for the ritual's shockwave). */
  getInk(): Uint8Array {
    return this.ink.slice();
  }

  /** Puts back a whole picture taken with getInk(). */
  setInk(ink: Uint8Array): void {
    this.ink.set(ink);
  }

  /** Draws a picture taken with getInk() from a canvas `w` x `h`, each pixel `scale` x `scale`. */
  blit(ink: Uint8Array, w: number, h: number, x: number, y: number, scale: number): void {
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) this.rect(x + i * scale, y + j * scale, scale, scale, ink[j * w + i]);
  }

  /** Small-font shorthand. */
  small(text: string, x: number, y: number, align: Align = "left", on = 1): number {
    return this.text(text, x, y, align, on, "small");
  }

  /** Fills a rectangle with ink at `density` (0 = none, 1 = solid) as an ordered dither, so 64
   * steps in between look even. */
  shade(x: number, y: number, w: number, h: number, density: number): void {
    for (let j = y; j < y + h; j++)
      for (let i = x; i < x + w; i++) if (BAYER[(j & 7) * 8 + (i & 7)] < density) this.px(i, j);
  }

  /** 50% checkerboard fill. */
  dither(x: number, y: number, w: number, h: number): void {
    for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) if ((i + j) % 2 === 0) this.px(i, j);
  }

  /**
   * A small picture from rows of "#" (drawn) and "." (left alone), as a list of rows or one
   * string with the rows split by "|". `on` is the colour, or "invert" to flip what is behind.
   */
  icon(pattern: string | readonly string[], x: number, y: number, on: number | "invert" = 1): void {
    const rows = typeof pattern === "string" ? pattern.split("|") : pattern;
    rows.forEach((row, j) => {
      for (let i = 0; i < row.length; i++) {
        if (row[i] !== "#") continue;
        if (on === "invert") this.invert(x + i, y + j, 1, 1);
        else this.px(x + i, y + j, on);
      }
    });
  }

  /** Tiny 5x4 crown icon (the currency). */
  crown(x: number, y: number): void {
    this.icon(CROWN, x, y + 1);
  }

  /** Window border with pixel-stepped round corners; the area outside them is see-through. */
  frame(): void {
    const { w, h } = this;
    this.outside.fill(0);
    const cut: [number, number][] = [[0, 0], [1, 0], [0, 1]];
    for (const [cx, cy] of cut) {
      for (const [x, y] of [[cx, cy], [w - 1 - cx, cy], [cx, h - 1 - cy], [w - 1 - cx, h - 1 - cy]]) {
        this.outside[y * w + x] = 1;
      }
    }
    this.rect(2, 0, w - 4, 1);
    this.rect(2, h - 1, w - 4, 1);
    this.rect(0, 2, 1, h - 4);
    this.rect(w - 1, 2, 1, h - 4);
    for (const [x, y] of [[1, 1], [w - 2, 1], [1, h - 2], [w - 2, h - 2]]) this.px(x, y);
  }

  /** @param visible 1 = fully shown, 0 = gone, in between = dithered dissolve. */
  present(visible = 1): void {
    const data = this.image.data;
    const { w, h, ink, outside } = this;
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = y * w + x;
        const o = i * 4;
        const threshold = BAYER[(y & 7) * 8 + (x & 7)];
        if (outside[i] || threshold >= visible) {
          data[o + 3] = 0;
          continue;
        }
        const c = ink[i] ? INK : PARCHMENT;
        data[o] = c[0];
        data[o + 1] = c[1];
        data[o + 2] = c[2];
        data[o + 3] = 255;
      }
    }
    this.ctx.putImageData(this.image, 0, 0);
  }
}
