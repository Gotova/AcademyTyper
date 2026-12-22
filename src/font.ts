import jerseyData from "../art/fonts/glyphs.json";

// Placeholder 5x7 bitmap font (uppercase, digits, a little punctuation). Rows are separated
// by "|", "#" is an ink pixel. Lowercase input is drawn in uppercase, except "z" which has its
// own small glyph for the sleepy "zZz".

const GLYPHS: Record<string, string> = {
  A: ".###.|#...#|#...#|#####|#...#|#...#|#...#",
  B: "####.|#...#|#...#|####.|#...#|#...#|####.",
  C: ".###.|#...#|#....|#....|#....|#...#|.###.",
  D: "####.|#...#|#...#|#...#|#...#|#...#|####.",
  E: "#####|#....|#....|####.|#....|#....|#####",
  F: "#####|#....|#....|####.|#....|#....|#....",
  G: ".###.|#...#|#....|#.###|#...#|#...#|.####",
  H: "#...#|#...#|#...#|#####|#...#|#...#|#...#",
  I: "###|.#.|.#.|.#.|.#.|.#.|###",
  J: "..###|...#.|...#.|...#.|...#.|#..#.|.##..",
  K: "#...#|#..#.|#.#..|##...|#.#..|#..#.|#...#",
  L: "#....|#....|#....|#....|#....|#....|#####",
  M: "#...#|##.##|#.#.#|#.#.#|#...#|#...#|#...#",
  N: "#...#|#...#|##..#|#.#.#|#..##|#...#|#...#",
  O: ".###.|#...#|#...#|#...#|#...#|#...#|.###.",
  P: "####.|#...#|#...#|####.|#....|#....|#....",
  Q: ".###.|#...#|#...#|#...#|#.#.#|#..#.|.##.#",
  R: "####.|#...#|#...#|####.|#.#..|#..#.|#...#",
  S: ".####|#....|#....|.###.|....#|....#|####.",
  T: "#####|..#..|..#..|..#..|..#..|..#..|..#..",
  U: "#...#|#...#|#...#|#...#|#...#|#...#|.###.",
  V: "#...#|#...#|#...#|#...#|#...#|.#.#.|..#..",
  W: "#...#|#...#|#...#|#.#.#|#.#.#|#.#.#|.#.#.",
  X: "#...#|#...#|.#.#.|..#..|.#.#.|#...#|#...#",
  Y: "#...#|#...#|.#.#.|..#..|..#..|..#..|..#..",
  Z: "#####|....#|...#.|..#..|.#...|#....|#####",
  z: "....|....|####|..#.|.#..|#...|####",
  "0": ".###.|#...#|#..##|#.#.#|##..#|#...#|.###.",
  "1": ".#.|##.|.#.|.#.|.#.|.#.|###",
  "2": ".###.|#...#|....#|...#.|..#..|.#...|#####",
  "3": ".###.|#...#|....#|..##.|....#|#...#|.###.",
  "4": "...#.|..##.|.#.#.|#..#.|#####|...#.|...#.",
  "5": "#####|#....|####.|....#|....#|#...#|.###.",
  "6": "..##.|.#...|#....|####.|#...#|#...#|.###.",
  "7": "#####|....#|...#.|..#..|.#...|.#...|.#...",
  "8": ".###.|#...#|#...#|.###.|#...#|#...#|.###.",
  "9": ".###.|#...#|#...#|.####|....#|...#.|.##..",
  " ": "...|...|...|...|...|...|...",
  ",": "..|..|..|..|..|.#|#.",
  ".": ".|.|.|.|.|.|#",
  "/": "....#|...#.|...#.|..#..|.#...|.#...|#....",
  ":": ".|#|.|.|.|#|.",
  "-": "....|....|....|####|....|....|....",
  "!": "#|#|#|#|#|.|#",
  "?": ".###.|#...#|....#|...#.|..#..|.....|..#..",
  "%": "##..#|##..#|...#.|..#..|.#...|#..##|#..##",
  "+": ".....|..#..|..#..|#####|..#..|..#..|.....",
  "(": ".#|#.|#.|#.|#.|#.|.#",
  ")": "#.|.#|.#|.#|.#|.#|#.",
  "'": "#|#|.|.|.|.|.",
};

// Placeholder 3x5 font for dense text (menus). Uppercase only.
const SMALL: Record<string, string> = {
  A: ".#.|#.#|###|#.#|#.#", B: "##.|#.#|##.|#.#|##.", C: ".##|#..|#..|#..|.##",
  D: "##.|#.#|#.#|#.#|##.", E: "###|#..|##.|#..|###", F: "###|#..|##.|#..|#..",
  G: ".##|#..|#.#|#.#|.##", H: "#.#|#.#|###|#.#|#.#", I: "###|.#.|.#.|.#.|###",
  J: "..#|..#|..#|#.#|.#.", K: "#.#|#.#|##.|#.#|#.#", L: "#..|#..|#..|#..|###",
  M: "#.#|###|###|#.#|#.#", N: "##.|#.#|#.#|#.#|#.#", O: ".#.|#.#|#.#|#.#|.#.",
  P: "##.|#.#|##.|#..|#..", Q: ".#.|#.#|#.#|##.|.##", R: "##.|#.#|##.|#.#|#.#",
  S: ".##|#..|.#.|..#|##.", T: "###|.#.|.#.|.#.|.#.", U: "#.#|#.#|#.#|#.#|###",
  V: "#.#|#.#|#.#|#.#|.#.", W: "#.#|#.#|###|###|#.#", X: "#.#|#.#|.#.|#.#|#.#",
  Y: "#.#|#.#|.#.|.#.|.#.", Z: "###|..#|.#.|#..|###",
  "0": "###|#.#|#.#|#.#|###", "1": ".#.|##.|.#.|.#.|###", "2": "##.|..#|.#.|#..|###",
  "3": "##.|..#|.#.|..#|##.", "4": "#.#|#.#|###|..#|..#", "5": "###|#..|##.|..#|##.",
  "6": ".##|#..|###|#.#|###", "7": "###|..#|.#.|.#.|.#.", "8": "###|#.#|###|#.#|###",
  "9": "###|#.#|###|..#|##.",
  " ": "..|..|..|..|..", ".": ".|.|.|.|#", ",": ".|.|.|#|#", "/": "..#|..#|.#.|#..|#..",
  ":": ".|#|.|#|.", "-": "...|...|###|...|...", "+": "...|.#.|###|.#.|...",
  "<": "..#|.#.|#..|.#.|..#", ">": "#..|.#.|..#|.#.|#..", "'": "#|#|.|.|.",
  "(": ".#|#.|#.|#.|.#", ")": "#.|.#|.#|.#|#.", "?": "##.|..#|.#.|...|.#.",
  "!": "#|#|#|.|#", "%": "#.#|..#|.#.|#..|#.#",
  // Keyboard labels
  "Ä": "#.#|...|###|#.#|#.#", "Ö": "#.#|...|###|#.#|###", "Ü": "#.#|...|#.#|#.#|###",
  "ß": "##.|#.#|##.|#.#|##.", "^": ".#.|#.#|...|...|...", "´": "..#|.#.|...|...|...",
  "`": "#..|.#.|...|...|...", "#": "#.#|###|#.#|###|#.#", "=": "...|###|...|###|...",
  ";": ".|#|.|#|#", "[": "##|#.|#.|#.|##", "]": "##|.#|.#|.#|##", "\\": "#..|#..|.#.|..#|..#",
  "*": "#.#|.#.|#.#|...|...", "_": "...|...|...|...|###", "\"": "#.#|#.#|...|...|...",
  "~": "...|.##|##.|...|...", "&": ".#.|#.#|.#.|#.#|.##", "§": ".##|##.|#.#|.##|##.",
  "°": "###|#.#|###|...|...",
};

// Jersey 10 (SIL Open Font License, public/fonts/Jersey10-OFL.txt) as a bitmap font: the
// Sovereign Gate's font, with lowercase, used by spellbook mode (decided 2026-12-22). Its
// capitals are 10 pixels tall; rows above them (umlaut dots) get negative y, so y is the top of
// the capitals like in the other fonts. Its glyphs carry their own spacing.
const JERSEY_ROWS: Record<string, string> = jerseyData.jersey10.glyphs;
const JERSEY_ABOVE = 3;

/** Whether the font has its own glyph for this character (otherwise "?" is drawn). */
export function hasGlyph(ch: string, size: FontSize = "big"): boolean {
  if (size === "jersey") return ch in JERSEY_ROWS;
  const table = size === "small" ? SMALL : GLYPHS;
  return ch in table || ch.toUpperCase() in table;
}

export type FontSize = "big" | "small" | "jersey";

export const LETTER_SPACING = 1;

/** The gap between letters: Jersey 10's glyphs include it. */
export const spacing = (size: FontSize) => (size === "jersey" ? 0 : LETTER_SPACING);

export interface Glyph {
  width: number;
  /** Ink pixels as [x, y] pairs. */
  pixels: [number, number][];
}

const cache = new Map<string, Glyph>();

export function glyph(ch: string, size: FontSize = "big"): Glyph {
  if (size === "jersey") return jerseyGlyph(ch);
  const table = size === "small" ? SMALL : GLYPHS;
  const key = ch in table ? ch : ch.toUpperCase() in table ? ch.toUpperCase() : "?";
  const cacheKey = `${size}:${key}`;
  let g = cache.get(cacheKey);
  if (!g) {
    const rows = table[key].split("|");
    const pixels: [number, number][] = [];
    rows.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) if (row[x] === "#") pixels.push([x, y]);
    });
    g = { width: rows[0].length, pixels };
    cache.set(cacheKey, g);
  }
  return g;
}

/** A Jersey 10 glyph; a character it lacks (< > # and a few more) comes from the app font, set
 * on the same baseline with a column of space each side. */
function jerseyGlyph(ch: string): Glyph {
  const cacheKey = `jersey:${ch}`;
  let g = cache.get(cacheKey);
  if (!g) {
    const rows = JERSEY_ROWS[ch]?.split("|");
    if (rows) {
      const pixels: [number, number][] = [];
      rows.forEach((row, y) => {
        for (let x = 0; x < row.length; x++) if (row[x] === "#") pixels.push([x, y - JERSEY_ABOVE]);
      });
      g = { width: rows[0].length, pixels };
    } else {
      const big = glyph(ch, "big");
      g = { width: big.width + 2, pixels: big.pixels.map(([x, y]) => [x + 1, y + 3]) };
    }
    cache.set(cacheKey, g);
  }
  return g;
}

export function textWidth(text: string, size: FontSize = "big"): number {
  const gap = spacing(size);
  let w = 0;
  for (const ch of text) w += glyph(ch, size).width + gap;
  return Math.max(0, w - gap);
}

/** Splits text into lines that fit `width` pixels. */
export function wrap(text: string, width: number, size: FontSize = "small"): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(" ")) {
    const next = line ? `${line} ${word}` : word;
    if (line && textWidth(next, size) > width) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  return lines;
}
