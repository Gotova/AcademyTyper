// Spellbook mode (decided 2026-12-22): the spellbook in a window of its own, 640 x 400 at 1x.
// It opens from the full-mode book icon, a double click on small mode and BOOT on the Sovereign
// Gate; Back returns to the mode it was opened from. The book itself is drawn by book.ts; this
// file is the window around it: the header, the tip strip, input and keeping the numbers fresh.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  type GameDetails, type RitualInfo, type Snapshot, type Stats, abandonRitual, buyUpgrade, fmt, getGame, getRituals, getSnapshot,
  getStats, onRitualEnded, onStats, setCharacter, setLocation, startAssignment, startRitual,
} from "./api";
import { type BookState, ICON, PAGES, type Page, STATS_PAGES, drawBook, newBookState } from "./book";
import { enableDrag } from "./drag";
import { textWidth } from "./font";
import { PixelCanvas, type Region } from "./pixel";
import { drawRitualStats } from "./ritual";

const W = 640;
const H = 400;
/** The header above the book and the tip strip below it. */
const HEAD_H = 22;
const TIP_Y = 378;
const HINT = "Hover anything to see what it means.";

export async function startSpellbook(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, 1);
  canvas.style.imageRendering = "pixelated";

  let snap: Snapshot = await getSnapshot();
  let game: GameDetails = await getGame();
  let stats: Stats | null = null;
  let rituals: RitualInfo[] | null = null;
  /** A ritual from the log shown over the book ("All numbers"). */
  let ritualView: RitualInfo | null = null;
  const book: BookState = newBookState();
  let regions: Region[] = [];
  let hover: string | null = null;
  let timer: number | undefined;

  const back = () => void invoke("close_spellbook");

  /** Fetches what the open page shows: the game's details, and the statistics on their pages. */
  const refreshGame = async () => {
    [game, stats, rituals] = await Promise.all([
      getGame(),
      STATS_PAGES.includes(book.page) || !stats ? getStats() : stats,
      book.page === "rituals" ? getRituals() : rituals,
    ]);
    render();
  };
  let lastGameFetch = 0;

  /** Opens a page (from another mode's request), with what is being worked on preselected. */
  const openPage = (page?: Page) => {
    if (page) book.page = page;
    book.place = -1; // the places page starts on the current room
    if (snap.game.assignment) {
      book.tier = snap.game.assignment.tier;
      book.subject = snap.game.assignment.subject;
    }
    void refreshGame();
  };
  const takePage = () =>
    void invoke<string | null>("take_book_page").then((p) => openPage(p && PAGES.includes(p as Page) ? (p as Page) : undefined));

  const actions = {
    startAssignment: (tier: Parameters<typeof startAssignment>[0], subject: Parameters<typeof startAssignment>[1]) =>
      void startAssignment(tier, subject).then(refreshGame),
    buyUpgrade: (u: Parameters<typeof buyUpgrade>[0]) => void buyUpgrade(u).then(refreshGame),
    // The book closes once the ritual runs (see onStats).
    startRitual: () => void startRitual(),
    abandonRitual: () => void abandonRitual().then(refreshGame),
    setCharacter: (id: string) => void setCharacter(id).then(refreshGame),
    setLocation: (id: string) => void setLocation(id).then(refreshGame),
    showRitual: (r: RitualInfo) => {
      ritualView = r;
      render();
    },
    // Turning to a stats page or the ritual log fetches it (they are only kept fresh while open).
    redraw: () => (STATS_PAGES.includes(book.page) || book.page === "rituals" ? void refreshGame() : render()),
  };

  // ------------------------------------------------------------------------------- drawing

  function header(): void {
    const id = "back";
    pc.icon(ICON.back, 8, 6);
    const w = pc.text("Back", 23, 7, "left", 1, "jersey");
    if (hover === id) pc.rect(23, 19, w, 1);
    regions.push({ id, x: 4, y: 2, w: w + 24, h: 18, tip: "Back to where you were", action: back });
    pc.text("Spellbook", W / 2, 7, "center", 1, "jersey");
    const crowns = fmt(snap.game.crowns);
    const cw = pc.text(crowns, W - 10, 7, "right", 1, "jersey");
    pc.icon(ICON.crown, W - 10 - cw - 15, 7);
    regions.push({ id: "crowns", x: W - 10 - cw - 17, y: 2, w: cw + 19, h: 18, tip: `${crowns} crowns, earned by writing` });
    pc.rect(1, HEAD_H, W - 2, 1);
  }

  function tipStrip(): void {
    pc.rect(1, TIP_Y, W - 2, 1);
    let text = [...regions].reverse().find((r) => r.id === hover)?.tip ?? HINT;
    while (textWidth(text, "jersey") > W - 20 && text.length > 4) text = `${text.slice(0, -4)}...`;
    pc.text(text, 10, TIP_Y + 7, "left", 1, "jersey");
  }

  /** A ritual from the log: its numbers, drawn at the size of the other modes and doubled. */
  function ritualOverlay(r: RitualInfo): void {
    const small = new PixelCanvas(document.createElement("canvas"), 256, 144, 1);
    const room = game.locations.find(([id]) => id === r.location)?.[1].toUpperCase() ?? r.location.toUpperCase();
    drawRitualStats(small, r, room, 0, 0, 256);
    const x = (W - 512) / 2, y = HEAD_H + 2 + Math.floor((TIP_Y - HEAD_H - 2 - 288) / 2);
    pc.rect(x - 4, y - 4, 520, 296, 0);
    pc.box(x - 4, y - 4, 520, 296);
    pc.blit(small.getInk(), 256, 144, x, y, 2);
    regions.push({ id: "ritual-view", x: 0, y: HEAD_H + 1, w: W, h: TIP_Y - HEAD_H - 1, tip: "Click to close", action: () => { ritualView = null; render(); } });
  }

  function render(): void {
    pc.clear();
    regions = [];
    header();
    drawBook(pc, book, snap, game, stats, rituals, actions, hover, regions);
    if (ritualView) ritualOverlay(ritualView);
    tipStrip();
    pc.frame();
    pc.present();
  }

  // --------------------------------------------------------------------------------- input

  const at = (e: MouseEvent) => {
    const x = Math.floor(e.offsetX), y = Math.floor(e.offsetY);
    // Later regions are drawn on top, so search from the end.
    for (let i = regions.length - 1; i >= 0; i--) {
      const r = regions[i];
      if (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) return r;
    }
    return null;
  };
  // A click counts when it is pressed and released on the same region; moving drags the window.
  enableDrag(canvas, (down, up) => {
    const r = at(up);
    if (r?.action && r.id === at(down)?.id) r.action();
  });
  canvas.addEventListener("mousemove", (e) => {
    const r = at(e);
    if ((r?.id ?? null) !== hover) {
      hover = r?.id ?? null;
      canvas.style.cursor = r?.action ? "pointer" : "default";
      render();
    }
  });
  canvas.addEventListener("mouseleave", () => {
    hover = null;
    render();
  });
  window.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    if (ritualView) {
      ritualView = null;
      render();
    } else back();
  });

  // --------------------------------------------------------------------------------- timing

  // A running ritual's countdown ticks every second on its page; otherwise the book redraws when
  // something changes (and once a minute, for the date).
  function tick(): void {
    clearTimeout(timer);
    render();
    timer = window.setTimeout(tick, snap.game.ritual && book.page === "ritual" ? 1_000 : 60_000);
  }

  await onStats((s) => {
    // A ritual began (here, or with BOOT on the Sovereign Gate): it shows the writing student and
    // the time left, so the book closes and the mode it came from comes back.
    const began = !snap.game.ritual && !!s.game.ritual;
    snap = s;
    if (began) return back();
    // Keep the details (shelf, prices, stats) fresh, at most once a second.
    if (performance.now() - lastGameFetch > 1000) {
      lastGameFetch = performance.now();
      void refreshGame();
    }
    tick();
  });
  await onRitualEnded(() => void refreshGame());
  // Another mode asked for a page while the book is open.
  await listen("bookPage", takePage);
  takePage();
  tick();
}
