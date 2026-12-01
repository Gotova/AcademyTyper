// Full mode: the room scene, a switchable progress footer and the spellbook menu.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  type Finished, type GameDetails, type Settings, type Snapshot, type Stats, buyUpgrade, fmt, getGame, getSnapshot, getStats,
  abandonRitual, onAssignmentFinished, onRitualEnded, onStats, setCharacter, setLocation, setMode, startAssignment,
  startRitual, updateSettings,
} from "./api";
import { auraAnimated, auraNextFrameMs } from "./aura";
import { DEFAULT_RULES, type RitualRules, drawRunes, formatClock, isWarning, secondsLeft } from "./ritual";
import { type BookState, type Region, drawBook, newBookState } from "./book";
import { hasGlyph, textWidth } from "./font";
import { CHARACTERS, GRADE_NAME, TIER_NAME } from "./names";
import { PixelCanvas } from "./pixel";
import { type Principal, newPrincipal, principalDelay, updatePrincipal } from "./principal";
import {
  type Pose, type SceneArt, SNOW_STEP_MS, deskShift, drawScene, emptySceneArt, hasSnow, loadSceneArt, sceneTips,
} from "./scene";
import { pinSkyTime } from "./sky";
import { darkness, themeChanging } from "./theme";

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

export async function startFull(root: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  root.appendChild(canvas);
  const pc = new PixelCanvas(canvas, W, H, SCALE);
  const input = document.createElement("div");
  Object.assign(input.style, { position: "absolute", inset: "0" });
  root.appendChild(input);

  let snap: Snapshot = await getSnapshot();
  let game: GameDetails | null = null;
  let stats: Stats | null = null;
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
  let rules: RitualRules = DEFAULT_RULES;
  void getGame().then((g) => (rules = g.ritualRules));
  if (snap.game.ritual) footer = "ritual";

  const refreshGame = async () => {
    [game, stats] = await Promise.all([getGame(), getStats()]);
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
    updateSettings: (patch: Partial<Settings>) => void updateSettings(patch),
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
    // Top bar over the scene
    pc.rect(1, 1, W - 2, TOP_H - 1, 0);
    pc.rect(1, TOP_H, W - 2, 1);
    let bx = W - 4 - buttons.length * (BTN_W + 1) + 1;
    const buttonsLeft = bx;
    for (const b of buttons) {
      pc.box(bx, 2, BTN_W, BTN_H);
      b.icon(bx, 2);
      const active = b.id === "btn-book" && bookOpen;
      if (hover === b.id || active) pc.invert(bx + 1, 3, BTN_W - 2, BTN_H - 2);
      regions.push({ id: b.id, x: bx, y: 2, w: BTN_W, h: BTN_H, action: b.action, tip: b.label.toUpperCase() });
      bx += BTN_W + 1;
    }

    // Crowns, right-aligned before the buttons
    const crowns = fmt(snap.game.crowns);
    const cw = textWidth(crowns);
    const cx = buttonsLeft - 5 - cw;
    pc.text(crowns, cx, 3);
    pc.crown(cx - 8, 4);

    // Rank name: big font if it fits, otherwise the small one
    const room = cx - 8 - 6 - 5;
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
      const left = secondsLeft(ritual, rules);
      value = formatClock(left);
      progress = 1 - left / rules[0];
    } else if (footer === "today") {
      value = snap.paused ? "PAUSED" : `${fmt(snap.today)} / ${fmt(snap.goal)}`;
      progress = snap.goal > 0 ? snap.today / snap.goal : 1;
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
    const tabs = footerTabs();
    const nextTab = tabs[(tabs.indexOf(footer) + 1) % tabs.length].toUpperCase();
    const a = snap.game.assignment;
    const tip =
      footer === "ritual" && ritual ? `RITUAL: ${formatClock(secondsLeft(ritual, rules))} LEFT, ${fmt(ritual.words)} WORDS. CLICK: ${nextTab}`
      : footer === "today" ? `TODAY: ${fmt(snap.today)} OF ${fmt(snap.goal)} WORDS. CLICK: ${nextTab}`
      : a ? `${TIER_NAME[a.tier]} ON ${a.subject.toUpperCase()}: ${Math.floor((a.words / a.target) * 100)}%. CLICK: ${nextTab}`
      : "NO ASSIGNMENT. CLICK TO PICK ONE";
    regions.push({
      id: "footer",
      tip,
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

  function render(now = performance.now()): void {
    regions = [];
    pc.clear();
    const p = pose(now);
    const aura = snap.settings.rankAura ? snap.game.rank : null;
    const { character, location } = debugScene ?? snap.game;
    if (location !== "office") principal = null;
    else {
      principal ??= newPrincipal(now);
      updatePrincipal(principal, now, p === "typing");
    }
    const scene = { pose: p, frame, upgrades: snap.game.upgrades, aura, ms: now, character, location, principal };
    drawScene(pc, 0, 0, scene, art);
    const ritual = snap.game.ritual;
    if (ritual && !bookOpen) drawRunes(pc, now, isWarning(ritual, rules), deskShift(location));
    const info = CHARACTERS.find((c) => c.id === character);
    const who = !info || info.id === "apprentice" ? "THE APPRENTICE" : info.short;
    const apprentice = ritual
      ? `${who}, IN A FOCUS RITUAL: ${formatClock(secondsLeft(ritual, rules))} LEFT`
      : p === "typing" ? `${who}, WRITING ALONG WITH YOU`
      : p === "sleeping" ? `${who}, ASLEEP. WRITE TO WAKE THEM`
      : `${who}, WAITING FOR YOUR NEXT WORD`;
    const sigil = `${snap.game.rankName.toUpperCase()}'S SIGIL. IT GROWS WITH YOUR RANK`;
    regions.push(...sceneTips(scene, art, { apprentice, sigil }));
    header();
    footerBar(now);
    if (bookOpen) drawBook(pc, book, snap, game, stats, actions, hover, regions);
    if (!(notice && now < notice.until)) drawTip();
    pc.frame();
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
      input.style.cursor = at(e)?.action ? "pointer" : "default";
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
    if (r?.action && press.region && r.id === press.region.id) r.action();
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
    if (bookOpen) delay = snap.game.ritual && book.page === "ritual" ? 1_000 : 60_000;
    else if (snap.game.ritual) delay = 125; // rising runes
    else if (p === "typing") delay = 125;
    else if (p === "sleeping") delay = 350;
    else delay = Math.min(lastTyped + SLEEP_MS - now, 4_000); // sky clouds drift slowly
    if (!bookOpen && snap.settings.rankAura && auraAnimated(snap.game.rank)) delay = Math.min(delay, auraNextFrameMs(snap.game.rank, now));
    if (!bookOpen && p === "sleeping") delay = Math.min(delay, 350);
    if (!bookOpen && principal) delay = Math.min(delay, principalDelay(principal, now));
    if (!bookOpen && hasSnow((debugScene ?? snap.game).character)) delay = Math.min(delay, SNOW_STEP_MS);
    if (snap.game.ritual && footer === "ritual") delay = Math.min(delay, 1_000); // countdown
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
    notice = { text: `FINISHED! ${TIER_NAME[f.tier]}: ${GRADE_NAME[f.grade]} +${fmt(f.crowns)}`, until: performance.now() + NOTICE_MS };
    footer = "assignment";
    tick();
  });

  await onRitualEnded((e) => {
    notice = {
      text: e.outcome === "completed" ? `RITUAL COMPLETE! +${fmt(e.crowns)} CROWNS` : "THE RITUAL BROKE.",
      until: performance.now() + NOTICE_MS,
    };
    footer = "assignment";
    void refreshGame();
    tick();
  });

  tick();
  void invoke<string | null>("debug_page").then((p) => p && openBook(p as BookState["page"]));
  void invoke<string | null>("debug_time").then((t) => {
    if (!t) return;
    const [h, m] = t.split(":").map(Number);
    pinSkyTime(h * 60 + (m || 0));
    render();
  });
  void invoke<string | null>("debug_scene").then((v) => {
    if (!v) return;
    const [character, location] = v.split("@");
    debugScene = { character: character || "apprentice", location: location || "dorm" };
    render();
  });
  void loadSceneArt((loaded) => {
    art = loaded;
    render();
  });
}
