// Full mode: the room scene with today's progress, draggable anywhere.

import { fmt, getSnapshot, onStats, setMode, type Snapshot } from "./api";
import { enableDrag } from "./drag";
import { PixelCanvas } from "./pixel";
import { type Pose, type SceneArt, drawScene, loadSceneArt } from "./scene";
import { darkness, themeChanging } from "./theme";

const W = 168;
const H = 136;
const SCALE = 2;

const TYPING_MS = 1200; // pose stays "typing" this long after the last word key
const SLEEP_MS = 60_000; // falls asleep after a minute without typing

interface Button {
  id: string;
  x: number;
  y: number;
  label: string;
  action: () => void;
  icon: (pc: PixelCanvas, x: number, y: number) => void;
}

const BUTTONS: Button[] = [
  {
    id: "mini",
    x: W - 26,
    y: 3,
    label: "Small mode",
    action: () => void setMode("mini"),
    icon: (pc, x, y) => pc.box(x + 2, y + 3, 6, 3),
  },
  {
    id: "tray",
    x: W - 14,
    y: 3,
    label: "Hide to tray",
    action: () => void setMode("tray"),
    icon: (pc, x, y) => {
      pc.line(x + 2, y + 3, x + 5, y + 6);
      pc.line(x + 5, y + 6, x + 8, y + 3);
    },
  },
];
const BTN_W = 11;
const BTN_H = 9;

export async function startFull(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);

  const drag = document.createElement("div");
  Object.assign(drag.style, { position: "absolute", inset: "0" });
  root.appendChild(drag);
  enableDrag(drag);

  let hover: string | null = null;
  for (const b of BUTTONS) {
    const el = document.createElement("button");
    el.className = "hit";
    el.title = b.label;
    el.setAttribute("aria-label", b.label);
    Object.assign(el.style, {
      left: `${b.x * SCALE}px`,
      top: `${b.y * SCALE}px`,
      width: `${BTN_W * SCALE}px`,
      height: `${BTN_H * SCALE}px`,
    });
    el.addEventListener("click", b.action);
    el.addEventListener("mouseenter", () => ((hover = b.id), render()));
    el.addEventListener("mouseleave", () => ((hover = null), render()));
    root.appendChild(el);
  }

  let snap: Snapshot = await getSnapshot();
  let lastTyped = performance.now();
  let frame = 0;
  let timer: number | undefined;
  let art: SceneArt = {};

  const pose = (now: number): Pose => {
    const idle = now - lastTyped;
    if (idle < TYPING_MS && !snap.paused) return "typing";
    return idle >= SLEEP_MS ? "sleeping" : "idle";
  };

  function render(now = performance.now()): void {
    pc.clear();
    pc.frame();

    pc.text(snap.game.rankName.toUpperCase(), 5, 4);
    for (const b of BUTTONS) {
      pc.box(b.x, b.y, BTN_W, BTN_H);
      b.icon(pc, b.x, b.y);
      if (hover === b.id) pc.invert(b.x + 1, b.y + 1, BTN_W - 2, BTN_H - 2);
    }
    pc.rect(1, 14, W - 2, 1);

    drawScene(pc, 4, 16, { pose: pose(now), frame }, art);

    pc.rect(1, 117, W - 2, 1);
    pc.text(snap.paused ? "PAUSED" : "TODAY", 5, 121);
    pc.text(`${fmt(snap.today)} / ${fmt(snap.goal)}`, W - 5, 121, "right");
    const progress = snap.goal > 0 ? Math.min(1, snap.today / snap.goal) : 1;
    pc.box(5, 129, W - 10, 4);
    pc.rect(6, 130, Math.round((W - 12) * progress), 2);

    pc.present(darkness(snap.settings));
  }

  // Only animates while something moves; otherwise sleeps until the next state change.
  function tick(): void {
    clearTimeout(timer);
    const now = performance.now();
    frame++;
    render(now);
    const p = pose(now);
    let delay: number;
    if (p === "typing") delay = 125;
    else if (p === "sleeping") delay = 350;
    else delay = lastTyped + SLEEP_MS - now;
    if (snap.settings.theme === "auto") delay = Math.min(delay, themeChanging(snap.settings) ? 5_000 : 30_000);
    timer = window.setTimeout(tick, Math.max(16, delay));
  }

  await onStats((s) => {
    snap = s;
    if (s.typed) lastTyped = performance.now();
    tick();
  });

  tick();
  void loadSceneArt((loaded) => {
    art = loaded;
    render();
  });
}
