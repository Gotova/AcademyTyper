// Small mode: "1,234 / 2,000". After a minute without typing the digits slowly turn into an
// animated "zZz"; after two minutes it dissolves away and lets clicks pass through. The next
// word brings it straight back.

import { fmt, getSnapshot, onStats, setFaded, setMode, type Snapshot } from "./api";
import { enableDrag } from "./drag";
import { glyph, LETTER_SPACING, textWidth } from "./font";
import { PixelCanvas } from "./pixel";
import { darkness, themeChanging } from "./theme";

const W = 84;
const H = 20;
const SCALE = 2;
const TEXT_Y = 7;

const MORPH_AT = 60_000;
const MORPH_MS = 8_000; // digits turn into z's one by one over this time
const FADE_AT = 120_000;
const FADE_OUT_MS = 1_500;
const FADE_IN_MS = 300;
const RUNE_STEP_MS = 180; // ritual runes rise one pixel per step

export async function startMini(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);

  const hit = document.createElement("div");
  Object.assign(hit.style, { position: "absolute", inset: "0" });
  hit.title = "Double-click for full mode";
  root.appendChild(hit);
  enableDrag(hit);
  hit.addEventListener("dblclick", () => void setMode("full"));

  let snap: Snapshot = await getSnapshot();
  let lastTyped = performance.now();
  let appearedAt = -Infinity;
  let frame = 0;
  let timer: number | undefined;
  let gone = false;

  /** Fully dissolved: hide the window so it can't catch clicks. */
  const setGone = (on: boolean) => {
    if (on === gone) return;
    gone = on;
    void setFaded(on);
  };

  /** Fixed pseudo-random order in which characters turn into z's. */
  const morphOrder = (n: number) =>
    Array.from({ length: n }, (_, i) => i).sort((a, b) => ((a * 7 + 3) % n) - ((b * 7 + 3) % n));

  function drawCounter(text: string, morph: number): void {
    const chars = [...text];
    const slots = chars.map((c, i) => ({ c, i })).filter(({ c }) => c !== " ");
    const order = morphOrder(slots.length);
    const replaced = new Set(order.slice(0, Math.floor(morph * slots.length)).map((k) => slots[k].i));
    let x = Math.round(W / 2 - textWidth(text) / 2);
    chars.forEach((c, i) => {
      const shown = replaced.has(i) ? (i % 2 ? "Z" : "z") : c;
      pc.text(shown, x, TEXT_Y);
      x += glyph(c).width + LETTER_SPACING;
    });
  }

  function drawSnoring(): void {
    const text = "z Z z Z z";
    let x = Math.round(W / 2 - textWidth(text) / 2);
    [...text].forEach((c, i) => {
      const bob = (frame + i) % 4 < 2 ? 0 : -1;
      pc.text(c, x, TEXT_Y + bob);
      x += glyph(c).width + LETTER_SPACING;
    });
  }

  /** During a focus ritual: tiny runes float up on both sides of the text. */
  const RUNES = ["#.#|.#.|#.#", ".#.|###|.#.", "##.|.#.|.##", "#..|###|..#", ".##|#.#|##."];
  const RUNE_CYCLE = 12; // steps from bottom to top
  function drawRunes(textW: number, step: number): void {
    const textLeft = Math.round(W / 2 - textW / 2);
    const gap = textLeft - 1; // space between the frame and the text
    if (gap < 5) return;
    const centers = [1 + Math.floor(gap / 2), W - 1 - Math.ceil(gap / 2)];
    centers.forEach((cx, side) => {
      for (let k = 0; k < 2; k++) {
        const t = step + side * 3 + k * (RUNE_CYCLE / 2);
        const cycle = Math.floor(t / RUNE_CYCLE);
        const y = H - 5 - (t % RUNE_CYCLE);
        if (y < 2) continue;
        const shape = RUNES[(cycle * 3 + side * 2 + k) % RUNES.length];
        const dx = ((cycle + k + side) % 3) - 1;
        shape.split("|").forEach((row, j) => {
          for (let i = 0; i < 3; i++) if (row[i] === "#") pc.px(cx - 1 + dx + i, y + j);
        });
      }
    });
  }

  function tick(): void {
    clearTimeout(timer);
    const now = performance.now();
    const idle = now - lastTyped;
    frame++;

    let visible = Math.min(1, (now - appearedAt) / FADE_IN_MS);
    if (idle >= FADE_AT) visible = Math.max(0, 1 - (idle - FADE_AT) / FADE_OUT_MS);

    pc.clear();
    pc.frame();
    let delay: number;
    if (snap.paused) {
      pc.text("PAUSED", W / 2, TEXT_Y, "center");
      delay = idle < FADE_AT ? FADE_AT - idle : 60;
    } else if (idle < MORPH_AT) {
      drawCounter(`${fmt(snap.today)} / ${fmt(snap.goal)}`, 0);
      delay = MORPH_AT - idle;
    } else if (idle < MORPH_AT + MORPH_MS) {
      drawCounter(`${fmt(snap.today)} / ${fmt(snap.goal)}`, (idle - MORPH_AT) / MORPH_MS);
      delay = 150;
    } else {
      drawSnoring();
      delay = idle < FADE_AT ? 300 : 60;
    }
    if (snap.game.ritual && !snap.paused) {
      drawRunes(textWidth(idle < MORPH_AT + MORPH_MS ? `${fmt(snap.today)} / ${fmt(snap.goal)}` : "z Z z Z z"), Math.floor(now / RUNE_STEP_MS));
      delay = Math.min(delay, RUNE_STEP_MS);
    }
    if (visible < 1 && idle < FADE_AT) delay = 30; // fading in
    pc.present(darkness(snap.settings), visible);

    if (visible <= 0) {
      setGone(true);
      return; // fully gone: no timers until the next word
    }
    if (snap.settings.theme === "auto") delay = Math.min(delay, themeChanging(snap.settings) ? 5_000 : 30_000);
    timer = window.setTimeout(tick, Math.max(16, delay));
  }

  await onStats((s) => {
    const wasGone = performance.now() - lastTyped >= FADE_AT;
    snap = s;
    if (s.typed) {
      lastTyped = performance.now();
      if (wasGone) appearedAt = lastTyped;
      setGone(false);
    }
    tick();
  });

  tick();
}
