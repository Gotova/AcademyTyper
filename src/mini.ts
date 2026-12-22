// Small mode: "1,234 / 2,000". After a minute without typing the digits slowly turn into an
// animated "zZz"; after two minutes it dissolves away and lets clicks pass through. The next
// word brings it straight back. During a focus ritual it shows the time left instead (and stays),
// and a small shockwave turns it back into the counter when the ritual is complete.

import { fmt, getGame, getSnapshot, onRitualEnded, onStats, openSpellbook, setFaded, type Snapshot } from "./api";
import { enableDrag } from "./drag";
import { glyph, LETTER_SPACING, textWidth } from "./font";
import { PixelCanvas } from "./pixel";
import { formatClock, shockwave } from "./ritual";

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
/** The small shockwave at the end of a ritual: two waves and a pause, in step with the full one. */
const WAVE_MS = 900;
const WAVE_PAUSE_MS = 250;

export async function startMini(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);

  const hit = document.createElement("div");
  Object.assign(hit.style, { position: "absolute", inset: "0" });
  hit.title = "Double-click for full mode";
  root.appendChild(hit);
  enableDrag(hit);
  // A double click opens the spellbook (decided 2026-12-22; Back returns to small mode).
  hit.addEventListener("dblclick", () => void openSpellbook());

  let snap: Snapshot = await getSnapshot();
  /** How long a ritual runs (seconds), from the core. */
  const ritualSecs = (await getGame()).ritualRules[0];
  let lastTyped = performance.now();
  let appearedAt = -Infinity;
  let frame = 0;
  let timer: number | undefined;
  let gone = false;
  /** A ritual just completed: the time left at 00:00 and the counter, for the shockwave between them. */
  let wave: { at: number; before: Uint8Array; after: Uint8Array } | null = null;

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
        pc.icon(shape, cx - 1 + dx, y);
      }
    });
  }

  function tick(): void {
    clearTimeout(timer);
    const now = performance.now();
    const idle = now - lastTyped;
    frame++;

    const ritual = snap.game.ritual;
    let visible = Math.min(1, (now - appearedAt) / FADE_IN_MS);
    // A running ritual keeps the time left on screen.
    if (idle >= FADE_AT && !ritual) visible = Math.max(0, 1 - (idle - FADE_AT) / FADE_OUT_MS);

    pc.clear();
    const counter = `${fmt(snap.today)} / ${fmt(snap.settings.dailyGoal)}`;
    if (wave) {
      const ms = now - wave.at;
      if (ms < 2 * WAVE_MS + WAVE_PAUSE_MS) {
        pc.setInk(shockwave(wave.before, wave.after, ms, W, H, WAVE_MS, WAVE_PAUSE_MS));
        pc.frame();
        pc.present(1);
        timer = window.setTimeout(tick, 1000 / 15);
        return;
      }
      wave = null;
    }
    pc.frame();
    let delay: number;
    if (ritual && !snap.paused) {
      const left = Math.max(0, ritual.started + ritualSecs - Date.now() / 1000);
      pc.text(formatClock(left), W / 2, TEXT_Y, "center");
      delay = 1000 - (Date.now() % 1000) + 5;
    } else if (snap.paused) {
      pc.text("PAUSED", W / 2, TEXT_Y, "center");
      delay = idle < FADE_AT ? FADE_AT - idle : 60;
    } else if (idle < MORPH_AT) {
      drawCounter(counter, 0);
      delay = MORPH_AT - idle;
    } else if (idle < MORPH_AT + MORPH_MS) {
      drawCounter(counter, (idle - MORPH_AT) / MORPH_MS);
      delay = 150;
    } else {
      drawSnoring();
      delay = idle < FADE_AT ? 300 : 60;
    }
    if (ritual && !snap.paused) {
      drawRunes(textWidth(formatClock(0)), Math.floor(now / RUNE_STEP_MS));
      delay = Math.min(delay, RUNE_STEP_MS);
    }
    if (visible < 1 && idle < FADE_AT) delay = 30; // fading in
    pc.present(visible);

    if (visible <= 0) {
      setGone(true);
      return; // fully gone: no timers until the next word
    }
    timer = window.setTimeout(tick, Math.max(16, delay));
  }

  await onRitualEnded((e) => {
    if (e.outcome !== "completed") return;
    // The time at 00:00 and the counter, drawn once, for the shockwave between them.
    pc.clear();
    pc.text(formatClock(0), W / 2, TEXT_Y, "center");
    const before = pc.getInk();
    pc.clear();
    drawCounter(`${fmt(snap.today)} / ${fmt(snap.settings.dailyGoal)}`, 0);
    wave = { at: performance.now(), before, after: pc.getInk() };
    lastTyped = performance.now();
    setGone(false);
    tick();
  });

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
