// Full mode: the room scene, a switchable progress footer and the spellbook menu.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  type Finished, type GameDetails, type Settings, type Snapshot, buyUpgrade, fmt, getGame, getSnapshot,
  onAssignmentFinished, onStats, setMode, startAssignment, updateSettings,
} from "./api";
import { type BookState, type Region, drawBook, newBookState } from "./book";
import { textWidth } from "./font";
import { GRADE_NAME, TIER_NAME } from "./names";
import { PixelCanvas } from "./pixel";
import { type Pose, type SceneArt, drawScene, loadSceneArt } from "./scene";
import { darkness, themeChanging } from "./theme";

const W = 168;
const H = 136;
const SCALE = 2;

const TYPING_MS = 1200; // pose stays "typing" this long after the last word key
const SLEEP_MS = 60_000; // falls asleep after a minute without typing
const NOTICE_MS = 8_000; // how long "assignment finished" stays in the footer

type Footer = "assignment" | "today";

const BTN_W = 11;
const BTN_H = 9;

export async function startFull(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);
  const input = document.createElement("div");
  Object.assign(input.style, { position: "absolute", inset: "0" });
  root.appendChild(input);

  let snap: Snapshot = await getSnapshot();
  let game: GameDetails | null = null;
  let art: SceneArt = {};
  let lastTyped = performance.now();
  let frame = 0;
  let timer: number | undefined;
  let footer: Footer = "assignment";
  let notice: { text: string; until: number } | null = null;
  let bookOpen = false;
  const book: BookState = newBookState();
  let regions: Region[] = [];
  let hover: string | null = null;

  const refreshGame = async () => {
    game = await getGame();
    render();
  };
  let lastGameFetch = 0;

  const openBook = (page?: BookState["page"]) => {
    bookOpen = true;
    if (page) book.page = page;
    // Preselect what's being worked on, so "switch" isn't the default.
    if (snap.game.assignment) {
      book.tier = snap.game.assignment.tier;
      book.subject = snap.game.assignment.subject;
    }
    void refreshGame();
  };

  const actions = {
    startAssignment: (tier: Parameters<typeof startAssignment>[0], subject: Parameters<typeof startAssignment>[1]) => {
      void startAssignment(tier, subject).then(() => {
        bookOpen = false;
        footer = "assignment";
        render();
      });
    },
    buyUpgrade: (u: Parameters<typeof buyUpgrade>[0]) => void buyUpgrade(u).then(refreshGame),
    updateSettings: (patch: Partial<Settings>) => void updateSettings(patch),
    redraw: () => render(),
  };

  const pose = (now: number): Pose => {
    const idle = now - lastTyped;
    if (idle < TYPING_MS && !snap.paused) return "typing";
    return idle >= SLEEP_MS ? "sleeping" : "idle";
  };

  // --------------------------------------------------------------------------------- drawing

  function header(): void {
    const buttons: { id: string; label: string; icon: (x: number, y: number) => void; action: () => void }[] = [
      {
        id: "btn-book",
        label: "Spellbook",
        icon: (x, y) => {
          pc.rect(x + 2, y + 2, 3, 5); pc.rect(x + 6, y + 2, 3, 5); pc.rect(x + 5, y + 3, 1, 4);
          pc.rect(x + 3, y + 3, 1, 3, 0); pc.rect(x + 7, y + 3, 1, 3, 0);
        },
        action: () => (bookOpen ? ((bookOpen = false), render()) : openBook()),
      },
      { id: "btn-mini", label: "Small mode", icon: (x, y) => pc.box(x + 2, y + 3, 7, 3), action: () => void setMode("mini") },
      {
        id: "btn-tray",
        label: "Hide to tray",
        icon: (x, y) => { pc.line(x + 2, y + 3, x + 5, y + 6); pc.line(x + 5, y + 6, x + 8, y + 3); },
        action: () => void setMode("tray"),
      },
    ];
    let bx = W - 4 - buttons.length * (BTN_W + 1) + 1;
    const buttonsLeft = bx;
    for (const b of buttons) {
      pc.box(bx, 3, BTN_W, BTN_H);
      b.icon(bx, 3);
      const active = b.id === "btn-book" && bookOpen;
      if (hover === b.id || active) pc.invert(bx + 1, 4, BTN_W - 2, BTN_H - 2);
      regions.push({ id: b.id, x: bx, y: 3, w: BTN_W, h: BTN_H, action: b.action });
      bx += BTN_W + 1;
    }

    // Crowns, right-aligned before the buttons
    const crowns = fmt(snap.game.crowns);
    const cw = textWidth(crowns, "small");
    const cx = buttonsLeft - 4 - cw;
    pc.small(crowns, cx, 5);
    pc.crown(cx - 7, 4);

    // Rank name: big font if it fits, otherwise the small one
    const room = cx - 7 - 4 - 5;
    const rank = snap.game.rankName.toUpperCase();
    if (textWidth(rank) <= room) pc.text(rank, 5, 4);
    else pc.small(rank, 5, 5);
    pc.rect(1, 14, W - 2, 1);
  }

  function footerBar(now: number): void {
    pc.rect(1, 117, W - 2, 1);
    if (notice && now < notice.until) {
      pc.small("FINISHED!", 5, 121);
      pc.small(notice.text, 5, 128);
      return;
    }
    // Tabs: active one inverted. Click anywhere in the footer to switch.
    let x = 5;
    for (const tab of ["assignment", "today"] as Footer[]) {
      const label = tab === "assignment" ? "ASSIGNMENT" : "TODAY";
      const w = textWidth(label, "small");
      if (footer === tab) pc.rect(x - 1, 120, w + 2, 7, 1);
      pc.small(label, x, 121, "left", footer === tab ? 0 : 1, footer !== tab);
      x += w + 5;
    }
    let value = "";
    let progress = 0;
    if (footer === "today") {
      value = snap.paused ? "PAUSED" : `${fmt(snap.today)} / ${fmt(snap.goal)}`;
      progress = snap.goal > 0 ? snap.today / snap.goal : 1;
    } else if (snap.game.assignment) {
      const a = snap.game.assignment;
      value = `${fmt(a.words)} / ${fmt(a.target)}`;
      progress = a.words / a.target;
    } else {
      value = "PICK ONE";
    }
    pc.small(value, W - 5, 121, "right");
    pc.box(5, 129, W - 10, 4);
    pc.rect(6, 130, Math.round((W - 12) * Math.min(1, progress)), 2);
    if (hover === "footer") pc.dither(5, 127, W - 10, 1);
    regions.push({
      id: "footer",
      x: 1, y: 118, w: W - 2, h: 16,
      action: () => {
        if (footer === "assignment" && !snap.game.assignment) openBook("assignments");
        else footer = footer === "assignment" ? "today" : "assignment";
        render();
      },
    });
  }

  function render(now = performance.now()): void {
    regions = [];
    pc.clear();
    pc.frame();
    header();
    drawScene(pc, 4, 16, { pose: pose(now), frame }, art);
    footerBar(now);
    if (bookOpen) drawBook(pc, book, snap, game, actions, hover, regions);
    pc.present(darkness(snap.settings));
  }

  // --------------------------------------------------------------------------------- input

  const at = (e: MouseEvent) => {
    const x = Math.floor(e.offsetX / SCALE);
    const y = Math.floor(e.offsetY / SCALE);
    // Later regions are drawn on top (the book), so search from the end.
    for (let i = regions.length - 1; i >= 0; i--) {
      const r = regions[i];
      if (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) return r;
    }
    return null;
  };

  let press: { x: number; y: number; region: Region | null } | null = null;
  input.addEventListener("mousedown", (e) => {
    if (e.button === 0) press = { x: e.screenX, y: e.screenY, region: at(e) };
  });
  input.addEventListener("mousemove", (e) => {
    if (press && (Math.abs(e.screenX - press.x) > 3 || Math.abs(e.screenY - press.y) > 3)) {
      press = null;
      void getCurrentWindow().startDragging();
      return;
    }
    const id = at(e)?.id ?? null;
    if (id !== hover) {
      hover = id;
      input.style.cursor = id ? "pointer" : "default";
      render();
    }
  });
  input.addEventListener("mouseleave", () => {
    if (hover) {
      hover = null;
      render();
    }
  });
  window.addEventListener("mouseup", (e) => {
    if (!press) return;
    const r = at(e);
    if (r && press.region && r.id === press.region.id) r.action();
    press = null;
  });

  // --------------------------------------------------------------------------------- timing

  // Only animates while something moves; otherwise sleeps until the next state change.
  function tick(): void {
    clearTimeout(timer);
    const now = performance.now();
    frame++;
    render(now);
    const p = pose(now);
    let delay: number;
    if (bookOpen) delay = 60_000;
    else if (p === "typing") delay = 125;
    else if (p === "sleeping") delay = 350;
    else delay = lastTyped + SLEEP_MS - now;
    if (notice && now < notice.until) delay = Math.min(delay, notice.until - now + 10);
    if (snap.settings.theme === "auto") delay = Math.min(delay, themeChanging(snap.settings) ? 5_000 : 30_000);
    timer = window.setTimeout(tick, Math.max(16, delay));
  }

  await onStats((s) => {
    snap = s;
    if (s.typed) lastTyped = performance.now();
    // Keep the open book's details (shelf, prices) fresh, at most once a second.
    if (bookOpen && performance.now() - lastGameFetch > 1000) {
      lastGameFetch = performance.now();
      void refreshGame();
    }
    tick();
  });
  await onAssignmentFinished((f: Finished) => {
    notice = { text: `${TIER_NAME[f.tier]}: ${GRADE_NAME[f.grade]} +${fmt(f.crowns)}`, until: performance.now() + NOTICE_MS };
    footer = "assignment";
    tick();
  });

  tick();
  void invoke<string | null>("debug_page").then((p) => p && openBook(p as BookState["page"]));
  void loadSceneArt((loaded) => {
    art = loaded;
    render();
  });
}
