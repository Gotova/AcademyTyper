// The spellbook menu: an open book over the scene with bookmark tabs on its right edge.
// Left page = list, right page = details and actions. Everything is drawn on the pixel
// canvas; clickable areas are returned as regions.

import type { GameDetails, Settings, Snapshot, Stats, Subject, Tier, Upgrade } from "./api";
import { DEFAULT_RULES, formatClock, secondsLeft } from "./ritual";
import { glyph, LETTER_SPACING, wrap } from "./font";
import {
  CHARACTERS, GRADE_NAME, MASTERY_FOR_CHARACTER, SUBJECTS, SUBJECT_NAME, TIERS, TIER_CAPACITY, TIER_NAME,
  TIER_WORDS, UPGRADES, UPGRADE_INFO, crownsPerWord,
} from "./names";
import type { PixelCanvas } from "./pixel";

export type Page = "assignments" | "ritual" | "stats" | "upgrades" | "shelf" | "characters" | "settings";
const PAGES: Page[] = ["assignments", "ritual", "stats", "upgrades", "shelf", "characters", "settings"];

export interface Region {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  action: () => void;
}

export interface BookState {
  page: Page;
  tier: Tier;
  subject: Subject;
  upgrade: Upgrade;
  character: number;
  /** Abandon needs a second click. */
  confirmAbandon: boolean;
}

export const newBookState = (): BookState => ({
  page: "assignments",
  tier: "lessonNotes",
  subject: "sorcery",
  upgrade: "quill",
  character: 0,
  confirmAbandon: false,
});

export interface BookActions {
  startAssignment(tier: Tier, subject: Subject): void;
  buyUpgrade(u: Upgrade): void;
  updateSettings(patch: Partial<Settings>): void;
  startRitual(): void;
  abandonRitual(): void;
  redraw(): void;
}

// Geometry (native pixels inside the 256 x 144 window)
const BX = 10, BY = 14, BW = 226, BH = 116;
const SPINE = BX + 113;
const LX = BX + 6, RX = SPINE + 6, PW = 100;
const TAB_X = BX + BW, TAB_W = 8, TAB_H = 13;

export function drawBook(
  pc: PixelCanvas,
  st: BookState,
  snap: Snapshot,
  game: GameDetails | null,
  stats: Stats | null,
  act: BookActions,
  hover: string | null,
  regions: Region[],
): void {
  // Cover and pages
  pc.rect(BX, BY, BW, BH, 1);
  pc.rect(BX + 2, BY + 2, BW - 4, BH - 4, 0);
  pc.rect(SPINE, BY + 2, 1, BH - 4, 1);
  pc.dither(SPINE - 2, BY + 2, 2, BH - 4);
  pc.dither(SPINE + 1, BY + 2, 2, BH - 4);

  // Bookmark tabs (blank the strip first so nothing behind peeks through)
  pc.rect(TAB_X, BY, TAB_W, BH, 0);
  PAGES.forEach((p, i) => {
    const y = BY + 5 + i * (TAB_H + 2);
    const active = st.page === p;
    pc.rect(TAB_X, y, TAB_W, TAB_H, 1);
    if (!active) pc.rect(TAB_X, y + 1, TAB_W - 1, TAB_H - 2, 0);
    else pc.rect(TAB_X - 2, y + 1, 2, TAB_H - 2, 1);
    tabIcon(pc, p, TAB_X + 1, y + 4, active ? 0 : 1);
    if (hover === `tab-${p}` && !active) pc.dither(TAB_X + 1, y + 1, TAB_W - 2, TAB_H - 2);
    regions.push({ id: `tab-${p}`, x: TAB_X - 1, y, w: TAB_W + 1, h: TAB_H, action: () => { st.page = p; act.redraw(); } });
  });

  const ui = new Ui(pc, hover, regions);
  switch (st.page) {
    case "assignments": return assignmentsPage(ui, st, snap, game, act);
    case "ritual": return ritualPage(ui, st, snap, game, act);
    case "stats": return statsPage(ui, snap, stats);
    case "upgrades": return upgradesPage(ui, st, snap, game, act);
    case "shelf": return shelfPage(ui, game);
    case "characters": return charactersPage(ui, st, game, act);
    case "settings": return settingsPage(ui, snap.settings, act);
  }
}

// ---------------------------------------------------------------------------------------------

class Ui {
  constructor(readonly pc: PixelCanvas, readonly hover: string | null, readonly regions: Region[]) {}

  title(text: string): void {
    this.pc.text(text, LX, BY + 5);
    this.pc.rect(LX, BY + 13, PW, 1);
  }

  /** A list row: label left, value right; selected rows are inverted. */
  row(id: string, x: number, y: number, label: string, value: string, selected: boolean, dim: boolean, action: () => void): void {
    const pc = this.pc;
    if (selected) pc.rect(x - 1, y - 1, PW + 1, 7, 1);
    const on = selected ? 0 : 1;
    pc.small(label, x, y, "left", on);
    if (dim) {
      // padlock
      const lx = x + PW - 6;
      for (const [i, j] of [[1, 0], [2, 0], [0, 1], [3, 1], [0, 2], [1, 2], [2, 2], [3, 2], [0, 3], [1, 3], [2, 3], [3, 3], [0, 4], [1, 4], [2, 4], [3, 4]]) pc.px(lx + i, y + j, on);
      pc.px(lx + 1, y + 3, selected ? 1 : 0);
    } else if (value) pc.small(value, x + PW - 2, y, "right", on);
    if (this.hover === id && !selected) pc.dither(x - 1, y + 6, PW + 1, 1);
    this.regions.push({ id, x: x - 1, y: y - 1, w: PW + 1, h: 7, action });
  }

  button(id: string, x: number, y: number, w: number, label: string, enabled: boolean, action: () => void): void {
    const pc = this.pc;
    const hovered = this.hover === id && enabled;
    pc.rect(x, y, w, 11, 1);
    if (!hovered) pc.rect(x + 1, y + 1, w - 2, 9, 0);
    pc.small(label, x + Math.floor(w / 2), y + 3, "center", hovered ? 0 : 1, !enabled);
    if (enabled) this.regions.push({ id, x, y, w, h: 11, action });
  }

  /** Small clickable value like "- 500 +" pieces. */
  chip(id: string, x: number, y: number, label: string, action: () => void): number {
    const pc = this.pc;
    const w = pc.small(label, x + 2, y, "left", 1) + 4;
    pc.rect(x, y - 2, w, 1);
    pc.rect(x, y + 6, w, 1);
    pc.rect(x - 1, y - 1, 1, 7);
    pc.rect(x + w, y - 1, 1, 7);
    if (this.hover === id) pc.dither(x, y - 1, w, 7);
    this.regions.push({ id, x: x - 1, y: y - 2, w: w + 2, h: 9, action });
    return w + 3;
  }

  para(text: string, x: number, y: number, width = PW - 2): number {
    for (const line of wrap(text, width)) {
      this.pc.small(line, x, y);
      y += 7;
    }
    return y;
  }
}

function tabIcon(pc: PixelCanvas, page: Page, x: number, y: number, on: number): void {
  const icons: Record<Page, string> = {
    assignments: "....#|...#.|..#..|.#...|#....", // quill stroke
    upgrades: "..#..|.###.|#.#.#|..#..|..#..", // arrow up
    shelf: "##.##|##.##|##.##|##.##|#####", // books
    characters: ".###.|#.#.#|#####|#...#|.###.", // face
    settings: "#.#.#|.###.|##.##|.###.|#.#.#", // gear
    ritual: "..#..|.#.#.|#####|.#.#.|..#..", // rune
    stats: "....#|..#.#|..#.#|#.#.#|#####", // bars
  };
  icons[page].split("|").forEach((row, j) => {
    for (let i = 0; i < row.length; i++) if (row[i] === "#") pc.px(x + i, y + j, on);
  });
}

// ---------------------------------------------------------------------------------------------

function assignmentsPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const capacity = snap.game.upgrades.capacity;
  ui.title("ASSIGNMENTS");
  TIERS.forEach((t, i) => {
    const locked = capacity < TIER_CAPACITY[t];
    const words = TIER_WORDS[t];
    const value = locked ? `CAP ${TIER_CAPACITY[t]}` : words >= 1000 ? `${words / 1000}K` : String(words);
    ui.row(`tier-${t}`, LX, BY + 18 + i * 8, TIER_NAME[t], value, st.tier === t, locked, () => { st.tier = t; act.redraw(); });
  });

  const cur = snap.game.assignment;
  pc.small("WORKING ON", LX, BY + 80);
  pc.rect(LX, BY + 86, PW - 2, 1);
  if (cur) {
    pc.small(TIER_NAME[cur.tier], LX, BY + 89);
    pc.small(SUBJECT_NAME(cur.subject), LX, BY + 96);
    pc.small(`${cur.words.toLocaleString("en-US")} / ${cur.target.toLocaleString("en-US")}`, LX, BY + 103);
  } else {
    ui.para("NOTHING. PICK THE NEXT ONE.", LX, BY + 89);
  }

  pc.small("SUBJECT", RX, BY + 4);
  pc.rect(RX, BY + 10, PW - 2, 1);
  SUBJECTS.forEach((s, i) => {
    ui.row(`subject-${s}`, RX, BY + 14 + i * 8, SUBJECT_NAME(s), "", st.subject === s, false, () => { st.subject = s; act.redraw(); });
  });
  const locked = capacity < TIER_CAPACITY[st.tier];
  const same = !!cur && cur.tier === st.tier && cur.subject === st.subject;
  const label = locked ? `NEEDS CAPACITY ${TIER_CAPACITY[st.tier]}` : same ? "WORKING ON THIS" : cur ? "SWITCH TO THIS" : "BEGIN";
  ui.button("begin", RX - 1, BY + 96, PW + 1, label, !locked && !same, () => act.startAssignment(st.tier, st.subject));
  void game;
}

function upgradesPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const levels = snap.game.upgrades;
  ui.title("UPGRADES");
  UPGRADES.forEach((u, i) => {
    ui.row(`upgrade-${u}`, LX, BY + 18 + i * 8, UPGRADE_INFO[u].short, `LV ${levels[u]}`, st.upgrade === u, false, () => { st.upgrade = u; act.redraw(); });
  });
  pc.small("YOU HAVE", LX, BY + 80, "left", 1, true);
  pc.crown(LX, BY + 88);
  pc.text(snap.game.crowns.toLocaleString("en-US"), LX + 8, BY + 87);

  const u = st.upgrade;
  const info = UPGRADE_INFO[u];
  const level = levels[u];
  let y = ui.para(info.name, RX, BY + 5);
  pc.rect(RX, y, PW - 2, 1);
  y = ui.para(info.text, RX, y + 4);
  y += 3;
  if (u === "quill") {
    pc.small(`NOW ${crownsPerWord(level).toFixed(3)} / WORD`, RX, y);
    if (level < info.max) pc.small(`NEXT ${crownsPerWord(level + 1).toFixed(3)}`, RX, y + 7);
  } else if (u === "insight") {
    pc.small(`LEVEL ${level} OF ${info.max}`, RX, y);
  } else {
    const next = TIERS.find((t) => TIER_CAPACITY[t] === level + 1);
    pc.small(`LEVEL ${level} OF ${info.max}`, RX, y);
    if (next) ui.para(`NEXT: ${TIER_NAME[next]}`, RX, y + 7);
  }

  const idx = UPGRADES.indexOf(u);
  const cost = game?.upgradeCosts[idx] ?? null;
  if (cost === null) {
    ui.button("buy", RX - 1, BY + 95, PW + 1, "MAX LEVEL", false, () => {});
  } else {
    pc.small("COST", RX, BY + 84, "left", 1, true);
    pc.crown(RX + 20, BY + 83);
    pc.small(cost.toLocaleString("en-US"), RX + 27, BY + 84);
    ui.button("buy", RX - 1, BY + 95, PW + 1, snap.game.crowns >= cost ? "BUY" : "NOT ENOUGH CROWNS", snap.game.crowns >= cost, () => act.buyUpgrade(u));
  }
}

function shelfPage(ui: Ui, game: GameDetails | null): void {
  const pc = ui.pc;
  ui.title("SHELF");
  const shelf = game?.state.shelf ?? [];
  SUBJECTS.forEach((s, i) => {
    const n = shelf.filter((f) => f.subject === s).length;
    pc.small(SUBJECT_NAME(s), LX, BY + 18 + i * 8, "left", 1, n === 0);
    pc.small(String(n), LX + PW - 2, BY + 18 + i * 8, "right", 1, n === 0);
  });

  pc.small("RECENTLY FINISHED", RX, BY + 5, "left", 1, true);
  if (shelf.length === 0) {
    ui.para("NOTHING YET. FINISH AN ASSIGNMENT TO FILL THE SHELF.", RX, BY + 15);
    return;
  }
  shelf.slice(-11).reverse().forEach((f, i) => {
    const y = BY + 15 + i * 8;
    pc.small(TIER_NAME[f.tier].split(" ").pop()!, RX, y);
    pc.small(GRADE_NAME[f.grade], RX + PW - 2, y, "right");
  });
}

function charactersPage(ui: Ui, st: BookState, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const unlocked = game?.unlockedCharacters ?? ["apprentice"];
  ui.title("CHARACTERS");
  CHARACTERS.forEach((c, i) => {
    const open = unlocked.includes(c.id);
    ui.row(`char-${c.id}`, LX, BY + 18 + i * 8, c.short, open ? "" : "LOCKED", st.character === i, !open, () => { st.character = i; act.redraw(); });
  });

  const c = CHARACTERS[st.character];
  let y = ui.para(c.name, RX, BY + 5);
  pc.rect(RX, y, PW - 2, 1);
  y += 4;
  if (!c.subject) {
    ui.para("THE STUDENT YOU START WITH.", RX, y);
    return;
  }
  const mastery = (game?.state.shelf ?? []).filter(
    (f) => f.subject === c.subject && TIER_CAPACITY[f.tier] >= 1,
  ).length;
  pc.small(SUBJECT_NAME(c.subject), RX, y);
  y = ui.para(`FINISH ${MASTERY_FOR_CHARACTER} ESSAYS OR BIGGER IN THIS SUBJECT.`, RX, y + 9);
  pc.text(`${Math.min(mastery, MASTERY_FOR_CHARACTER)} / ${MASTERY_FOR_CHARACTER}`, RX, y + 3);
  pc.small(unlocked.includes(c.id) ? "UNLOCKED" : "LOCKED", RX, y + 14, "left", 1, !unlocked.includes(c.id));
}

function settingsPage(ui: Ui, s: Settings, act: BookActions): void {
  const pc = ui.pc;
  ui.title("SETTINGS");
  const line = (label: string, y: number) => pc.small(label, LX, y, "left", 1, true);

  line("THEME", BY + 19);
  const themes: Settings["theme"][] = ["light", "dark", "auto"];
  ui.chip("theme", LX + 34, BY + 19, s.theme.toUpperCase(), () =>
    act.updateSettings({ theme: themes[(themes.indexOf(s.theme) + 1) % themes.length] }));

  line("DAILY GOAL", BY + 31);
  let x = LX;
  x += ui.chip("goal-down", x, BY + 39, "-", () => act.updateSettings({ dailyGoal: Math.max(50, s.dailyGoal - 100) }));
  x += pc.small(s.dailyGoal.toLocaleString("en-US"), x + 1, BY + 39) + 4;
  ui.chip("goal-up", x, BY + 39, "+", () => act.updateSettings({ dailyGoal: s.dailyGoal + 100 }));

  line("FULLSCREEN APPS", BY + 51);
  ui.chip("fullscreen", LX, BY + 59, s.fullscreenAutoHide ? "HIDE AND PAUSE" : "KEEP SHOWING", () =>
    act.updateSettings({ fullscreenAutoHide: !s.fullscreenAutoHide }));

  line("COUNTING", BY + 71);
  ui.chip("paused", LX, BY + 79, s.paused ? "PAUSED" : "ON", () => act.updateSettings({ paused: !s.paused }));

  pc.small("AUTOMATIC THEME", RX, BY + 5, "left", 1, true);
  if (s.theme !== "auto") {
    ui.para("SET THEME TO AUTO TO FADE BETWEEN LIGHT AND DARK BY TIME.", RX, BY + 15);
  } else {
    const shift = (t: string, mins: number) => {
      const [h, m] = t.split(":").map(Number);
      const v = (((h * 60 + m + mins) % 1440) + 1440) % 1440;
      return `${String(Math.floor(v / 60)).padStart(2, "0")}:${String(v % 60).padStart(2, "0")}`;
    };
    const timeRow = (label: string, key: "darkFrom" | "lightFrom", y: number) => {
      pc.small(label, RX, y);
      let tx = RX;
      tx += ui.chip(`${key}-down`, tx, y + 8, "-", () => act.updateSettings({ [key]: shift(s[key], -30) }));
      tx += pc.small(s[key], tx + 1, y + 8) + 4;
      ui.chip(`${key}-up`, tx, y + 8, "+", () => act.updateSettings({ [key]: shift(s[key], 30) }));
    };
    timeRow("DARK FROM", "darkFrom", BY + 15);
    timeRow("LIGHT FROM", "lightFrom", BY + 34);
  }
  ui.para("CTRL+ALT+W SWITCHES BETWEEN FULL, SMALL AND TRAY.", RX, BY + 82);
}

function ritualPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const rules = game?.ritualRules ?? DEFAULT_RULES;
  const [secs, warn, brk, bonus] = rules;
  ui.title("FOCUS RITUAL");
  let y = ui.para(
    `WRITE FOR ${secs / 60} MINUTES WITHOUT STOPPING. AFTER ${warn / 60} MINUTES WITHOUT A WORD THE RUNES ` +
      `FLICKER. AFTER ${brk / 60} MINUTES THE RITUAL BREAKS.`,
    LX,
    BY + 18,
  );
  y = ui.para(`A COMPLETED RITUAL EARNS ${bonus} CROWNS AND COUNTS TOWARD NEW PLACES TO STUDY.`, LX, y + 4);
  ui.para("IT DOES NOT CHANGE YOUR STREAK.", LX, y + 4);

  const done = snap.game.ritualsCompleted;
  pc.small(`COMPLETED: ${done}`, RX, BY + 4);
  pc.rect(RX, BY + 10, PW - 2, 1);
  const locations = game?.locations ?? [];
  locations.forEach(([name, need], i) => {
    const ry = BY + 14 + i * 8;
    const open = done >= need;
    pc.small(name.toUpperCase(), RX, ry);
    pc.small(open ? "OPEN" : String(need), RX + PW - 2, ry, "right");
  });

  const r = snap.game.ritual;
  if (!r) {
    st.confirmAbandon = false;
    ui.button("ritual-start", RX - 1, BY + 96, PW + 1, "BEGIN RITUAL", true, () => act.startRitual());
    return;
  }
  pc.small(`TIME LEFT ${formatClock(secondsLeft(r, rules))}`, RX, BY + 86);
  const label = st.confirmAbandon ? "CLICK AGAIN TO ABANDON" : "ABANDON";
  ui.button("ritual-abandon", RX - 1, BY + 96, PW + 1, label, true, () => {
    if (st.confirmAbandon) {
      st.confirmAbandon = false;
      act.abandonRitual();
    } else {
      st.confirmAbandon = true;
      act.redraw();
    }
  });
}

/** Big-font text at double size (for the streak). Returns the width. */
function bigText(pc: PixelCanvas, text: string, x: number, y: number): number {
  let cx = x;
  for (const c of text) {
    const g = glyph(c);
    for (const [i, j] of g.pixels) pc.rect(cx + i * 2, y + j * 2, 2, 2, 1);
    cx += (g.width + LETTER_SPACING) * 2;
  }
  return cx - x - LETTER_SPACING * 2;
}

const WEEKDAY = ["S", "M", "T", "W", "T", "F", "S"];

function statsPage(ui: Ui, snap: Snapshot, s: Stats | null): void {
  const pc = ui.pc;
  ui.title("STATS");
  const fmt = (n: number) => n.toLocaleString("en-US");
  const today = s?.today ?? snap.today;
  const goal = s?.goal ?? snap.goal;

  // Streak, big
  pc.small("STREAK", LX, BY + 18, "left", 1, true);
  const streak = s?.streak ?? 0;
  const w = bigText(pc, String(streak), LX, BY + 25);
  pc.small(streak === 1 ? "DAY" : "DAYS", LX + w + 4, BY + 34);
  pc.small(`BEST ${s?.bestStreak ?? 0}`, LX + PW - 2, BY + 34, "right", 1, true);

  // Today against the goal
  pc.small("TODAY", LX, BY + 45);
  pc.small(today >= goal ? "GOAL MET" : `${fmt(goal - today)} TO GO`, LX + PW - 2, BY + 45, "right");
  pc.rect(LX, BY + 52, PW - 2, 4);
  pc.rect(LX + 1, BY + 53, PW - 4, 2, 0);
  pc.rect(LX + 1, BY + 53, Math.round((PW - 4) * Math.min(1, today / Math.max(1, goal))), 2);

  // This week: seven bars, solid when the goal was met; the dotted line is the goal.
  pc.small("THIS WEEK", LX, BY + 62, "left", 1, true);
  const days = s?.heatmap.slice(-7) ?? [];
  const met = s?.heatmapGoal.slice(-7) ?? [];
  const top = BY + 70, bottom = BY + 101, maxH = bottom - top;
  const scale = Math.max(goal, ...days, 1);
  const goalY = bottom - Math.round((goal / scale) * maxH);
  for (let x = LX; x < LX + PW - 2; x += 2) pc.px(x, goalY);
  // Day letters: the last bar is today (shifted by the rollover hour like the counter).
  const todayDow = new Date(Date.now() - snap.settings.dayRolloverHour * 3_600_000).getDay();
  days.forEach((words, i) => {
    const bx = LX + 2 + i * 14;
    const h = words > 0 ? Math.max(1, Math.round((words / scale) * maxH)) : 0;
    if (h > 0) {
      pc.rect(bx, bottom - h, 10, h);
      if (!met[i]) pc.rect(bx + 1, bottom - h + 1, 8, h - 1, 0), pc.dither(bx + 1, bottom - h + 1, 8, h - 1);
    }
    pc.rect(bx - 1, bottom, 12, 1);
    const dow = (todayDow - (days.length - 1 - i) + 7) % 7;
    pc.small(WEEKDAY[dow], bx + 5, bottom + 3, "center", 1, i !== days.length - 1);
  });

  // Right page: the numbers
  pc.small("NUMBERS", RX, BY + 4);
  pc.rect(RX, BY + 10, PW - 2, 1);
  const rows: [string, string][] = [
    ["THIS WEEK", fmt(s?.week ?? 0)],
    ["ALL TIME", fmt(s?.total ?? snap.lifetime)],
    ["BEST DAY", s?.bestDay ? fmt(s.bestDay[1]) : "-"],
    ["DAYS WRITTEN", fmt(s?.daysWritten ?? 0)],
    ["SPEED TODAY", s?.wpmToday ? `${s.wpmToday} WPM` : "-"],
    ["SPEED OVERALL", s?.wpmAll ? `${s.wpmAll} WPM` : "-"],
  ];
  rows.forEach(([label, value], i) => {
    const y = BY + 15 + i * 9;
    pc.small(label, RX, y);
    pc.small(value, RX + PW - 2, y, "right");
  });
  ui.para("SPEED ONLY COUNTS TIME SPENT WRITING. SET THE GOAL IN SETTINGS.", RX, BY + 84);
}
