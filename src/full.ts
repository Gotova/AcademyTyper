// Full mode: the room scene, a switchable progress footer and the spellbook menu.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  type Finished, type GameDetails, type RitualInfo, type Snapshot, type Stats, buyUpgrade, debugEnv, fmt, getGame, getSnapshot,
  getRituals, getStats, abandonRitual, onAssignmentFinished, onRitualEnded, onStats, setCharacter, setLocation, setMode,
  startAssignment, startRitual,
} from "./api";
import { auraAnimated, auraNextFrameMs } from "./aura";
import { type BookState, STATS_PAGES, drawBook, newBookState } from "./book";
import { enableDrag } from "./drag";
import { hasGlyph, textWidth } from "./font";
import { CHARACTERS, GRADE_NAME, TIER_NAME } from "./names";
import { PixelCanvas, type Region } from "./pixel";
import { AFTER_MS, SHOCKWAVE_MS, drawFocus, drawRitualStats, drawRunes, formatClock, isWarning, secondsLeft, shockwave } from "./ritual";
import { type Principal, newPrincipal, principalDelay, updatePrincipal } from "./principal";
import {
  type Pose, type SceneArt, SNOW_STEP_MS, deskShift, drawScene, emptySceneArt, hasSnow, loadSceneArt, sceneTips,
} from "./scene";
import { pinSkyTime } from "./sky";

const W = 256;
const H = 144;
/** Height of the top bar and bottom strip that sit over the scene. */
const TOP_H = 11;
const BOTTOM_H = 11;
const SCALE = 2;

const TYPING_MS = 1200; // pose stays "typing" this long after the last word key
const SLEEP_MS = 60_000; // falls asleep after a minute without typing
const NOTICE_MS = 8_000; // how long "assignment finished" stays in the footer

type Footer = "assignment" | "today" | "ritual";

const BTN_W = 11;
const BTN_H = 9;

/** The spellbook in the top bar: an open book with lines (13 x 9). */
const SPELLBOOK = [
  ".###.....###.",
  "#...##.##...#",
  "#.....#.....#",
  "#.###.#.###.#",
  "#.....#.....#",
  "#.###.#.###.#",
  "#.....#.....#",
  "####..#..####",
  "....#####....",
];
/** The settings button: two sliders (7 x 5). */
const SLIDERS = [".#.....", "#######", ".#...#.", "#######", ".....#."];

export async function startFull(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);
  const input = document.createElement("div");
  Object.assign(input.style, { position: "absolute", inset: "0" });
  root.appendChild(input);

  let snap: Snapshot = await getSnapshot();
  /** The game's details and rules (ritual length, prices); fetched again after changes. */
  let game: GameDetails = await getGame();
  let stats: Stats | null = null;
  /** The ritual log (fetched while its page is open). */
  let rituals: RitualInfo[] | null = null;
  /** A ritual from the log shown over the whole window ("ALL NUMBERS"). */
  let ritualView: RitualInfo | null = null;
  let art: SceneArt = emptySceneArt();
  /** The principal's state while her office is shown. */
  let principal: Principal | null = null;
  /** Debug builds: shows another character and room than the save's (ACADEMYTYPER_DEBUG_SCENE). */
  let debugScene: { character: string; location: string } | null = null;
  let lastTyped = performance.now();
  let frame = 0;
  let timer: number | undefined;
  let footer: Footer = "assignment";
  let notice: { text: string; until: number } | null = null;
  let bookOpen = false;
  const book: BookState = newBookState();
  let regions: Region[] = [];
  let hover: string | null = null;
  /** The pointer is over the window (the ritual's give-up button only shows then). */
  let pointerIn = false;
  /** The give-up button was clicked once and waits for a second click (until this time). */
  let confirmAbandonUntil = 0;
  /** A ritual just completed: when, the focus screen at its end and the screen with its numbers. */
  let ritualEnd: { at: number; before: Uint8Array; after: Uint8Array } | null = null;
  if (snap.game.ritual) footer = "ritual";

  /** Fetches what the open book shows: the game's details, and the statistics on their pages. */
  const refreshGame = async () => {
    [game, stats, rituals] = await Promise.all([
      getGame(),
      STATS_PAGES.includes(book.page) ? getStats() : stats,
      book.page === "rituals" ? getRituals() : rituals,
    ]);
    render();
  };
  let lastGameFetch = 0;

  const openBook = (page?: BookState["page"]) => {
    bookOpen = true;
    if (page) book.page = page;
    book.place = -1; // the places page starts on the current room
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
    startRitual: () => {
      void startRitual().then(() => {
        bookOpen = false;
        footer = "ritual";
        tick();
      });
    },
    abandonRitual: () => void abandonRitual(),
    setCharacter: (id: string) => void setCharacter(id).then(refreshGame),
    setLocation: (id: string) => void setLocation(id).then(refreshGame),
    showRitual: (r: RitualInfo) => {
      ritualView = r;
      render();
    },
    // Turning to a stats page or the ritual log fetches it (they are only kept fresh while open).
    redraw: () => (STATS_PAGES.includes(book.page) || book.page === "rituals" ? void refreshGame() : render()),
  };

  const pose = (now: number): Pose => {
    const idle = now - lastTyped;
    if (idle < TYPING_MS && !snap.paused) return "typing";
    return idle >= SLEEP_MS ? "sleeping" : "idle";
  };

  // --------------------------------------------------------------------------------- drawing

  function header(): void {
    const buttons: { id: string; label: string; icon: (x: number, y: number) => void; action: () => void }[] = [
      { id: "btn-settings", label: "Settings", icon: (x, y) => pc.icon(SLIDERS, x + 2, y + 2), action: () => void invoke("open_settings") },
      { id: "btn-mini", label: "Small mode", icon: (x, y) => pc.box(x + 2, y + 3, 7, 3), action: () => void setMode("mini") },
      {
        id: "btn-tray",
        label: "Hide to tray",
        icon: (x, y) => { pc.line(x + 2, y + 3, x + 5, y + 6); pc.line(x + 5, y + 6, x + 8, y + 3); },
        action: () => void setMode("tray"),
      },
    ];
    // Top bar over the scene
    pc.rect(1, 1, W - 2, TOP_H - 1, 0);
    pc.rect(1, TOP_H, W - 2, 1);
    let bx = W - 4 - buttons.length * (BTN_W + 1) + 1;
    const buttonsLeft = bx;
    for (const b of buttons) {
      pc.box(bx, 2, BTN_W, BTN_H);
      b.icon(bx, 2);
      if (hover === b.id) pc.invert(bx + 1, 3, BTN_W - 2, BTN_H - 2);
      regions.push({ id: b.id, x: bx, y: 2, w: BTN_W, h: BTN_H, action: b.action, tip: b.label.toUpperCase() });
      bx += BTN_W + 1;
    }

    // Crowns, right-aligned before the buttons
    const crowns = fmt(snap.game.crowns);
    const cw = textWidth(crowns);
    const cx = buttonsLeft - 5 - cw;
    pc.text(crowns, cx, 3);
    pc.crown(cx - 8, 4);

    // The spellbook: its own look (no button frame), left of the crowns
    const bookW = SPELLBOOK[0].length;
    const kx = cx - 8 - 7 - bookW;
    pc.icon(SPELLBOOK, kx, 2);
    if (hover === "btn-book" || bookOpen) pc.invert(kx - 2, 2, bookW + 4, BTN_H);
    regions.push({
      id: "btn-book", x: kx - 2, y: 2, w: bookW + 4, h: BTN_H, tip: "SPELLBOOK",
      action: () => (bookOpen ? ((bookOpen = false), render()) : openBook()),
    });

    // Rank name: big font if it fits, otherwise the small one
    const room = kx - 2 - 6 - 5;
    const rank = snap.game.rankName.toUpperCase();
    const rw = textWidth(rank) <= room ? pc.text(rank, 5, 3) : pc.small(rank, 5, 4);
    const g = snap.game;
    regions.push({
      id: "rank", x: 3, y: 1, w: rw + 4, h: TOP_H - 1,
      tip: g.nextRankAt === null
        ? `${rank}: THE HIGHEST RANK. ${fmt(snap.lifetime)} WORDS`
        : `${rank}: ${fmt(snap.lifetime)} WORDS. NEXT RANK AT ${fmt(g.nextRankAt)}`,
    });
    regions.push({ id: "crowns", x: cx - 9, y: 1, w: cw + 11, h: TOP_H - 1, tip: `${crowns} CROWNS. EARNED BY WRITING, SPENT ON UPGRADES` });
  }

  /** While something with a tip is hovered, the bottom strip shows the tip instead. */
  function drawTip(): void {
    const tip = hover ? regions.find((r) => r.id === hover)?.tip : undefined;
    if (!tip) return;
    const y0 = H - BOTTOM_H;
    pc.rect(1, y0, W - 2, BOTTOM_H - 1, 0);
    const big = [...tip].every((c) => hasGlyph(c)) && textWidth(tip) <= W - 10;
    if (big) {
      pc.text(tip, 5, y0 + 2);
      return;
    }
    let text = tip;
    while (textWidth(text, "small") > W - 10) text = `${text.slice(0, -4)}...`;
    pc.small(text, 5, y0 + 3);
  }

  const footerTabs = (): Footer[] => (snap.game.ritual ? ["assignment", "today", "ritual"] : ["assignment", "today"]);

  function footerBar(now: number): void {
    // Bottom strip over the scene
    const y0 = H - BOTTOM_H;
    pc.rect(1, y0, W - 2, BOTTOM_H - 1, 0);
    pc.rect(1, y0 - 1, W - 2, 1);
    if (notice && now < notice.until) {
      pc.text(notice.text, 5, y0 + 2);
      return;
    }
    // Tabs: active one inverted. Click anywhere in the strip to switch.
    let x = 5;
    if (footer === "ritual" && !snap.game.ritual) footer = "assignment";
    for (const tab of footerTabs()) {
      const label = tab.toUpperCase();
      const w = textWidth(label, "small");
      if (footer === tab) pc.rect(x - 1, y0 + 2, w + 2, 7, 1);
      pc.small(label, x, y0 + 3, "left", footer === tab ? 0 : 1);
      x += w + 5;
    }
    let value = "";
    let progress = 0;
    const ritual = snap.game.ritual;
    if (footer === "ritual" && ritual) {
      const left = secondsLeft(ritual, game.ritualRules);
      value = formatClock(left);
      progress = 1 - left / game.ritualRules[0];
    } else if (footer === "today") {
      const goal = snap.settings.dailyGoal;
      value = snap.paused ? "PAUSED" : `${fmt(snap.today)} / ${fmt(goal)}`;
      progress = goal > 0 ? snap.today / goal : 1;
    } else if (snap.game.assignment) {
      const a = snap.game.assignment;
      value = `${fmt(a.words)} / ${fmt(a.target)}`;
      progress = a.words / a.target;
    } else {
      value = "PICK ONE";
    }
    const barW = 80;
    const barX = W - 5 - barW;
    pc.text(value, barX - 6, y0 + 2, "right");
    pc.box(barX, y0 + 3, barW, 5);
    pc.rect(barX + 1, y0 + 4, Math.round((barW - 2) * Math.min(1, progress)), 3);
    // Clickable, but no hover tip: the bar itself stays put while the pointer is over it.
    regions.push({
      id: "footer",
      x: 1, y: y0 - 1, w: W - 2, h: BOTTOM_H,
      action: () => {
        if (footer === "assignment" && !snap.game.assignment) openBook("assignments");
        else {
          const tabs = footerTabs();
          footer = tabs[(tabs.indexOf(footer) + 1) % tabs.length];
        }
        render();
      },
    });
  }

  /** The writing animation of the character at the desk (the apprentice's while art loads). */
  const typingArt = (character: string) => art.characters.get(character)?.typing ?? art.characters.get("apprentice")?.typing;

  /** The end of a ritual: the shockwave, then its numbers. Returns false once it is over. */
  function renderRitualEnd(now: number): boolean {
    if (!ritualEnd) return false;
    const ms = now - ritualEnd.at;
    if (ms >= SHOCKWAVE_MS + AFTER_MS) {
      ritualEnd = null;
      return false;
    }
    pc.setInk(ms < SHOCKWAVE_MS ? shockwave(ritualEnd.before, ritualEnd.after, ms, W, H) : ritualEnd.after);
    // A click skips the shockwave, a second one closes the numbers.
    regions.push({
      id: "ritual-end", x: 0, y: 0, w: W, h: H,
      action: () => {
        if (!ritualEnd) return;
        if (performance.now() - ritualEnd.at < SHOCKWAVE_MS) ritualEnd.at = performance.now() - SHOCKWAVE_MS;
        else ritualEnd = null;
        tick();
      },
    });
    return true;
  }

  /** During a ritual: only the writing student and the time left, and a give-up button on hover. */
  function renderFocus(now: number): void {
    const ritual = snap.game.ritual!;
    const { character } = debugScene ?? snap.game;
    drawFocus(pc, typingArt(character), frame, secondsLeft(ritual, game.ritualRules), hasSnow(character) ? now : null);
    if (!pointerIn) return;
    const bx = W - 4 - BTN_W, by = 3;
    pc.rect(bx, by, BTN_W, BTN_H, 0);
    pc.box(bx, by, BTN_W, BTN_H);
    pc.line(bx + 3, by + 2, bx + 7, by + 6);
    pc.line(bx + 7, by + 2, bx + 3, by + 6);
    if (hover === "ritual-abandon") pc.invert(bx + 1, by + 1, BTN_W - 2, BTN_H - 2);
    const confirming = now < confirmAbandonUntil;
    if (confirming || hover === "ritual-abandon") {
      const label = confirming ? "CLICK AGAIN TO ABANDON THE RITUAL" : "ABANDON THE RITUAL";
      const lw = textWidth(label, "small");
      pc.rect(bx - lw - 6, by + 1, lw + 4, 7, 0);
      pc.small(label, bx - 4, by + 2, "right");
    }
    regions.push({
      id: "ritual-abandon", x: bx, y: by, w: BTN_W, h: BTN_H,
      action: () => {
        if (performance.now() < confirmAbandonUntil) {
          confirmAbandonUntil = 0;
          void abandonRitual();
        } else {
          confirmAbandonUntil = performance.now() + 4000;
          tick();
        }
      },
    });
  }

  function render(now = performance.now()): void {
    regions = [];
    pc.clear();
    if (ritualView && !snap.game.ritual) {
      // A ritual from the log: its numbers over the whole window, a click closes them.
      const r = ritualView;
      const room = game.locations.find(([id]) => id === r.location)?.[1].toUpperCase() ?? r.location.toUpperCase();
      drawRitualStats(pc, r, room, 0, 0, W);
      regions.push({ id: "ritual-view", x: 0, y: 0, w: W, h: H, action: () => { ritualView = null; render(); } });
      pc.frame();
      pc.present();
      return;
    }
    if (renderRitualEnd(now) || snap.game.ritual) {
      if (!ritualEnd) renderFocus(now);
      pc.frame();
      pc.present();
      return;
    }
    const p = pose(now);
    const aura = snap.game.rank;
    const { character, location } = debugScene ?? snap.game;
    if (location !== "office") principal = null;
    else {
      principal ??= newPrincipal(now);
      updatePrincipal(principal, now, p === "typing");
    }
    const scene = { pose: p, frame, upgrades: snap.game.upgrades, aura, ms: now, character, location, principal };
    drawScene(pc, scene, art);
    const ritual = snap.game.ritual;
    if (ritual && !bookOpen) drawRunes(pc, now, isWarning(ritual, game.ritualRules), deskShift(location));
    const info = CHARACTERS.find((c) => c.id === character);
    const who = !info || info.id === "apprentice" ? "THE APPRENTICE" : info.short;
    const apprentice = ritual
      ? `${who}, IN A FOCUS RITUAL: ${formatClock(secondsLeft(ritual, game.ritualRules))} LEFT`
      : p === "typing" ? `${who}, WRITING ALONG WITH YOU`
      : p === "sleeping" ? `${who}, ASLEEP. WRITE TO WAKE THEM`
      : `${who}, WAITING FOR YOUR NEXT WORD`;
    const sigil = `${snap.game.rankName.toUpperCase()}'S SIGIL. IT GROWS WITH YOUR RANK`;
    regions.push(...sceneTips(scene, art, { apprentice, sigil }));
    header();
    footerBar(now);
    if (bookOpen) drawBook(pc, book, snap, game, stats, rituals, actions, hover, regions);
    if (!(notice && now < notice.until)) drawTip();
    pc.frame();
    pc.present();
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

  // A click counts when it is pressed and released on the same region; moving drags the window.
  enableDrag(input, (down, up) => {
    const r = at(up);
    if (r?.action && r.id === at(down)?.id) r.action();
  });
  input.addEventListener("mousemove", (e) => {
    if (!pointerIn) {
      pointerIn = true;
      if (snap.game.ritual) render();
    }
    const r = at(e);
    if ((r?.id ?? null) !== hover) {
      hover = r?.id ?? null;
      input.style.cursor = r?.action ? "pointer" : "default";
      render();
    }
  });
  input.addEventListener("mouseleave", () => {
    pointerIn = false;
    hover = null;
    render();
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
    if (ritualEnd) {
      // The shockwave at about 15 frames a second (as the display), then until the numbers close.
      const ms = now - ritualEnd.at;
      timer = window.setTimeout(tick, ms < SHOCKWAVE_MS ? 1000 / 15 : Math.max(16, SHOCKWAVE_MS + AFTER_MS - ms + 10));
      return;
    }
    if (snap.game.ritual) {
      // The writing student, the countdown, the give-up question running out.
      timer = window.setTimeout(tick, 140);
      return;
    }
    if (bookOpen) delay = snap.game.ritual && book.page === "ritual" ? 1_000 : 60_000;
    else if (snap.game.ritual) delay = 125; // rising runes
    else if (p === "typing") delay = 125;
    else if (p === "sleeping") delay = 350;
    else delay = Math.min(lastTyped + SLEEP_MS - now, 4_000); // sky clouds drift slowly
    if (!bookOpen && auraAnimated(snap.game.rank)) delay = Math.min(delay, auraNextFrameMs(snap.game.rank, now));
    if (!bookOpen && principal) delay = Math.min(delay, principalDelay(principal, now));
    if (!bookOpen && hasSnow((debugScene ?? snap.game).character)) delay = Math.min(delay, SNOW_STEP_MS);
    if (snap.game.ritual && footer === "ritual") delay = Math.min(delay, 1_000); // countdown
    if (notice && now < notice.until) delay = Math.min(delay, notice.until - now + 10);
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
    notice = { text: `FINISHED! ${TIER_NAME[f.tier]}: ${GRADE_NAME[f.grade]} +${fmt(f.crowns)}`, until: performance.now() + NOTICE_MS };
    footer = "assignment";
    tick();
  });

  await onRitualEnded((e) => {
    footer = "assignment";
    confirmAbandonUntil = 0;
    if (e.outcome === "completed") startRitualEnd(e.ritual);
    else notice = { text: "THE RITUAL BROKE.", until: performance.now() + NOTICE_MS };
    void refreshGame();
    tick();
  });

  /** Draws the focus screen at 00:00 and the ritual's numbers once, for the shockwave between them. */
  function startRitualEnd(info: RitualInfo): void {
    const room = game.locations.find(([id]) => id === info.location)?.[1].toUpperCase() ?? info.location.toUpperCase();
    pc.clear();
    drawFocus(pc, typingArt(info.character), 0, 0, hasSnow(info.character) ? performance.now() : null);
    const before = pc.getInk();
    pc.clear();
    drawRitualStats(pc, info, room, 0, 0, W);
    const after = pc.getInk();
    ritualEnd = { at: performance.now(), before, after };
  }

  // BOOT on the Sovereign Gate asks for the spellbook (this window may have opened for it).
  const takeSpellbookRequest = () =>
    void invoke<boolean>("take_spellbook_request").then((wanted) => {
      if (wanted && !bookOpen) openBook();
    });
  await listen("openSpellbook", takeSpellbookRequest);
  takeSpellbookRequest();

  tick();
  void debugEnv("page").then((p) => p && openBook(p as BookState["page"]));
  void debugEnv("time").then((t) => {
    if (!t) return;
    const [h, m] = t.split(":").map(Number);
    pinSkyTime(h * 60 + (m || 0));
    render();
  });
  void debugEnv("scene").then((v) => {
    if (!v) return;
    const [character, location] = v.split("@");
    debugScene = { character: character || "apprentice", location: location || "dorm" };
    render();
  });
  void loadSceneArt().then((loaded) => {
    art = loaded;
    render();
  });
}
