// The update window: a small pixel window with the rune circle while an update downloads (no
// Setup window; the installer runs silently afterwards and starts the app again), and briefly
// after the restart to say it worked. A light sweeps around the circle as the loading sign.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { enableDrag } from "./drag";
import { PixelCanvas } from "./pixel";
import { INK, type Sprite, loadSprite } from "./sprites";

const W = 128;
const H = 88;
const SCALE = 2;
const RUNE = { x: 48, y: 8, size: 32 };
const BAR = { x: 16, y: 60, w: 96, h: 6 };
/** The light moves one step (30°) this often. */
const STEP_MS = 90;
/** How long "updated" stays before the window closes by itself. */
const DONE_MS = 2500;

type Mode = { mode: "install" } | { mode: "done"; version: string };
type State =
  | { kind: "downloading"; received: number; total: number | null }
  | { kind: "installing" }
  | { kind: "done"; version: string }
  | { kind: "failed" };

export async function startUpdate(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);
  enableDrag(canvas);
  const rune = await loadSprite("/sprites/ui/rune.png").catch(() => null);
  const mode = await invoke<Mode>("update_mode");
  let state: State = mode.mode === "done" ? { kind: "done", version: mode.version } : { kind: "downloading", received: 0, total: null };

  function draw(step: number): void {
    pc.clear();
    pc.frame();
    if (rune) drawRune(pc, rune, state.kind === "downloading" || state.kind === "installing" ? step : null);
    const title = state.kind === "done" ? "UPDATED" : state.kind === "failed" ? "UPDATE FAILED" : "UPDATING";
    pc.text(title, W / 2, 46, "center");
    // The bar: filled as far as the download got, full once it is installing or done.
    pc.box(BAR.x, BAR.y, BAR.w, BAR.h);
    const share = state.kind === "downloading" ? (state.total ? state.received / state.total : 0) : state.kind === "failed" ? 0 : 1;
    pc.rect(BAR.x + 2, BAR.y + 2, Math.round((BAR.w - 4) * Math.min(1, share)), BAR.h - 4);
    const line =
      state.kind === "downloading" ? (state.total ? `DOWNLOADING ${Math.floor(share * 100)}%` : "DOWNLOADING")
      : state.kind === "installing" ? "INSTALLING"
      : state.kind === "done" ? `VERSION ${state.version}`
      : "TRY AGAIN IN THE SETTINGS";
    pc.small(line, W / 2, 72, "center");
    pc.present();
  }

  let step = 0;
  draw(step);
  window.setInterval(() => draw(++step), STEP_MS);

  const close = () => void getCurrentWindow().close();
  if (state.kind === "done") {
    window.setTimeout(close, DONE_MS);
    return;
  }
  await listen<{ received: number; total: number | null }>("updateProgress", (e) => {
    if (state.kind === "downloading") state = { kind: "downloading", ...e.payload };
  });
  await listen("updateInstalling", () => (state = { kind: "installing" }));
  try {
    // On success the installer closes the app, so this only returns when something failed.
    await invoke("install_update");
  } catch (e) {
    console.error("update failed", e);
    state = { kind: "failed" };
    canvas.addEventListener("click", close);
    window.setTimeout(close, 6000);
  }
}

/**
 * The rune circle; while working, a 60° wedge of it is shown inverted (a light sweeping round),
 * moving 30° per step.
 */
function drawRune(pc: PixelCanvas, rune: Sprite, step: number | null): void {
  const { x: ox, y: oy, size } = RUNE;
  const c = (size - 1) / 2;
  const px = rune.pixels[0];
  const start = step === null ? 0 : ((step % 12) * 30 * Math.PI) / 180;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x - c, dy = y - c;
      const inside = Math.hypot(dx, dy) <= c + 0.5;
      let ink = px[y * rune.w + x] === INK;
      if (step !== null && inside) {
        // Angle clockwise from the top, 0..2π.
        const a = (Math.atan2(dx, -dy) + 2 * Math.PI) % (2 * Math.PI);
        const off = (a - start + 2 * Math.PI) % (2 * Math.PI);
        if (off < Math.PI / 3) ink = !ink;
      }
      pc.px(ox + x, oy + y, ink ? 1 : 0);
    }
  }
}
