// The spellbook (spellbook mode, design "Grimoire" picked 2026-12-22): an open book filling a
// 640 x 400 window at 1x, finer than the other modes. Chapters are bookmarks along the top, a
// chapter's pages are links at the top of the left page. Text is Jersey 10 (the Sovereign Gate's
// font, with lowercase). Everything is drawn on the pixel canvas; clickable and hoverable areas
// are returned as regions, and every region's tip is shown in the strip at the bottom.

import { type GameDetails, type RitualInfo, type Snapshot, type Stats, type Subject, type Tier, type Upgrade, fmt } from "./api";
import { formatClock, ritualWhen, secondsLeft } from "./ritual";
import { hasGlyph, textWidth, wrap } from "./font";
import { CHARACTERS, GRADE_NAME, SUBJECTS, SUBJECT_NAME, TIER_NAME, UPGRADES, UPGRADE_INFO } from "./names";
import type { PixelCanvas, Region } from "./pixel";
import { ROOMS } from "./scene";

export type Page =
  | "assignments" | "shelf"
  | "ritual" | "rituals" | "places"
  | "stats" | "calendar" | "streaks" | "keys"
  | "upgrades"
  | "characters";

export const PAGES: Page[] = ["assignments", "shelf", "ritual", "rituals", "places", "stats", "calendar", "streaks", "keys", "upgrades", "characters"];

/** Icons, 11 x 11. */
export const ICON = {
  back: ["...........", "....#......", "...##......", "..#########", ".##########", "..#########", "...##......", "....#......", "...........", "...........", "..........."],
  crown: ["...........", "...........", "#....#....#", "##..###..##", "###########", "###########", "###########", "...........", "###########", "...........", "..........."],
  assignments: ["#########..", "#.......#..", "#.#####.#..", "#.......#..", "#.#####.#..", "#.......#..", "#.###...#.#", "#.......##.", "#########..", "...........", "..........."],
  ritual: ["....###....", "..##...##..", ".#...#...#.", ".#..###..#.", "#..#####..#", "#...###...#", ".#...#...#.", ".#.......#.", "..##...##..", "....###....", "..........."],
  stats: ["..........#", "........#.#", "........#.#", ".....#..#.#", ".....#..#.#", "..#..#..#.#", "..#..#..#.#", "..#..#..#.#", "###########", "...........", "..........."],
  upgrades: [".....#.....", "....###....", "...#####...", "..##.#.##..", ".##..#..##.", ".....#.....", ".....#.....", ".....#.....", "...#####...", "...........", "..........."],
  characters: ["...#####...", "..#.....#..", "..#.#.#.#..", "..#.....#..", "..#.###.#..", "...#####...", "..#######..", ".#.......#.", "#.........#", "###########", "..........."],
};

/** A chapter of the book (a bookmark along the top); its first page names it. */
interface Section {
  name: string;
  icon: keyof typeof ICON;
  pages: Page[];
}

const SECTIONS: Section[] = [
  { name: "Assignments", icon: "assignments", pages: ["assignments", "shelf"] },
  { name: "Focus ritual", icon: "ritual", pages: ["ritual", "rituals", "places"] },
  { name: "Stats", icon: "stats", pages: ["stats", "calendar", "streaks", "keys"] },
  { name: "Upgrades", icon: "upgrades", pages: ["upgrades"] },
  { name: "Characters", icon: "characters", pages: ["characters"] },
];

/** Pages that show statistics (the window fetches those only while one is open). */
export const STATS_PAGES: Page[] = SECTIONS[2].pages;

/** The page links at the top of the left page, for chapters with more than one page. */
const PAGE_LINKS: Partial<Record<Page, { name: string; tip: string }>> = {
  assignments: { name: "Assignments", tip: "Pick an assignment" },
  shelf: { name: "Shelf", tip: "Shelf of finished work" },
  ritual: { name: "Ritual", tip: "The focus ritual" },
  rituals: { name: "Log", tip: "Ritual log" },
  places: { name: "Places", tip: "Places to study" },
  stats: { name: "Overview", tip: "Your writing at a glance" },
  calendar: { name: "Calendar", tip: "Every day you wrote" },
  streaks: { name: "Streaks", tip: "Days in a row with the goal met" },
  keys: { name: "Keys", tip: "How often you press each key" },
};

const sectionOf = (p: Page) => SECTIONS.find((s) => s.pages.includes(p))!;

const PADLOCK = [".####.", "#....#", "#....#", "######", "###.##", "##..##", "###.##", "######"];

export interface BookState {
  page: Page;
  /** Last page shown per section (by its first page), so a section reopens where you left it. */
  lastPage: Partial<Record<Page, Page>>;
  tier: Tier;
  subject: Subject;
  upgrade: Upgrade;
  character: number;
  /** Place selected on the places page (-1: the current one). */
  place: number;
  /** Abandon needs a second click. */
  confirmAbandon: boolean;
  /** Ritual log: the selected ritual (index, newest first) and the shown list page. */
  ritual: number;
  ritualListPage: number;
  /** Calendar: shown year and selected month (1-12); 0 = not chosen yet. */
  calYear: number;
  calMonth: number;
}

export const newBookState = (): BookState => ({
  page: "assignments",
  lastPage: {},
  tier: "lessonNotes",
  subject: "sorcery",
  upgrade: "quill",
  character: 0,
  place: -1,
  confirmAbandon: false,
  ritual: 0,
  ritualListPage: 0,
  calYear: 0,
  calMonth: 0,
});

export interface BookActions {
  startAssignment(tier: Tier, subject: Subject): void;
  buyUpgrade(u: Upgrade): void;
  startRitual(): void;
  abandonRitual(): void;
  setCharacter(id: string): void;
  setLocation(id: string): void;
  /** Shows a ritual's numbers over the whole window. */
  showRitual(r: RitualInfo): void;
  redraw(): void;
}

// Geometry (pixels in the 640 x 400 window; the window draws the header above y 22 and the tip
// strip below y 378)
const RIB_Y = 26, RIB_H = 21, RIB_W = 124;
const BX = 4, BY = 46, BW = 632, BH = 330;
const SPINE = 320;
const LX = 20, RX = 336, PW = 284;
/** The page links (or the chapter's name), the left page's heading, its content. */
const LINKS_Y = 58, LT = 84, C = 108;
/** The right page's heading and content. */
const RT = 58, RC = 82;
const BTN_Y = 350, BTN_H = 18;
const ROW = 16;

const pct = (part: number, whole: number) => {
  if (whole <= 0) return "0%";
  const p = (part / whole) * 100;
  return `${p.toFixed(p < 1 ? 2 : p < 10 ? 1 : 0)}%`;
};
const plural = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;

export function drawBook(
  pc: PixelCanvas,
  st: BookState,
  snap: Snapshot,
  game: GameDetails,
  stats: Stats | null,
  rituals: RitualInfo[] | null,
  act: BookActions,
  hover: string | null,
  regions: Region[],
): void {
  const section = sectionOf(st.page);
  const goTo = (p: Page) => {
    st.page = p;
    st.lastPage[sectionOf(p).pages[0]] = p;
    act.redraw();
  };
  const ui = new Ui(pc, hover, regions);

  // Chapter bookmarks along the top; the open one joins the page below it.
  SECTIONS.forEach((s, i) => {
    const x = 8 + i * RIB_W, active = s === section;
    const id = `tab-${s.pages[0]}`;
    pc.icon(ICON[s.icon], x + 8, RIB_Y + 5);
    ui.t(s.name, x + 24, RIB_Y + 6);
    if (active) pc.box(x, RIB_Y, RIB_W - 4, RIB_H + 2);
    else if (hover === id) pc.dither(x + 2, RIB_Y + RIB_H - 2, RIB_W - 8, 1);
    regions.push({ id, x, y: RIB_Y, w: RIB_W - 4, h: RIB_H, tip: s.name, action: active ? undefined : () => goTo(st.lastPage[s.pages[0]] ?? s.pages[0]) });
  });

  // The book: a double frame, two pages and the spine.
  pc.box(BX, BY, BW, BH);
  pc.box(BX + 2, BY + 2, BW - 4, BH - 4);
  const open = SECTIONS.indexOf(section);
  pc.rect(8 + open * RIB_W + 1, BY, RIB_W - 6, 3, 0);
  for (let y = BY + 4; y < BY + BH - 4; y += 2) {
    pc.px(SPINE - 1, y);
    pc.px(SPINE + 1, y);
  }
  regions.push({ id: "book", x: BX, y: BY, w: BW, h: BH });

  // The chapter's pages as links, or its name when it has one page.
  if (section.pages.length > 1) {
    let x = LX;
    section.pages.forEach((p) => {
      const link = PAGE_LINKS[p]!;
      const w = ui.t(link.name, x, LINKS_Y);
      const id = `page-${p}`;
      if (p === st.page) pc.rect(x, LINKS_Y + 13, w, 2);
      else if (hover === id) pc.dither(x, LINKS_Y + 13, w, 1);
      regions.push({ id, x: x - 2, y: LINKS_Y - 3, w: w + 4, h: 18, tip: link.tip, action: p === st.page ? undefined : () => goTo(p) });
      x += w + 16;
    });
  } else {
    ui.t(section.name, LX, LINKS_Y - 2, "left", 1, 2);
  }
  for (let x = LX; x < LX + PW; x += 2) pc.px(x, LINKS_Y + 19);

  switch (st.page) {
    case "assignments": return assignmentsPage(ui, st, snap, game, act);
    case "shelf": return shelfPage(ui, game);
    case "ritual": return ritualPage(ui, st, snap, game, act);
    case "rituals": return ritualLogPage(ui, st, snap, game, rituals, act);
    case "places": return placesPage(ui, st, snap, game, act);
    case "stats": return overviewPage(ui, snap, stats);
    case "calendar": return calendarPage(ui, st, snap, stats, act);
    case "streaks": return streaksPage(ui, stats);
    case "keys": return keysPage(ui, stats);
    case "upgrades": return upgradesPage(ui, st, snap, game, act);
    case "characters": return charactersPage(ui, st, snap, game, act);
  }
}

// ---------------------------------------------------------------------------------------------

class Ui {
  constructor(readonly pc: PixelCanvas, readonly hover: string | null, readonly regions: Region[]) {}

  /** Jersey 10 text (`scale` x the pixel); returns its width. */
  t(text: string, x: number, y: number, align: "left" | "center" | "right" = "left", on = 1, scale = 1): number {
    return this.pc.text(text, x, y, align, on, "jersey", scale);
  }

  /** A hover-only area (no click). */
  tip(id: string, x: number, y: number, w: number, h: number, tip: string): void {
    this.regions.push({ id, x, y, w, h, tip });
  }

  /** The left page's heading (wrapped when long) with a rule; returns where the content starts. */
  title(text: string, y = LT): number {
    y = this.para(text, LX, y, PW, 14);
    this.pc.rect(LX, y - 1, PW, 1);
    return Math.max(C, y + 10);
  }

  /** A heading with a rule under it. */
  heading(text: string, x: number, y: number, tip?: string): void {
    this.t(text, x, y);
    this.pc.rect(x, y + 14, PW, 1);
    if (tip) this.tip(`heading-${text}`, x - 1, y - 3, PW, 18, tip);
  }

  /** A list row: label left, value right (a padlock when locked); selected rows are inverted. */
  row(id: string, x: number, y: number, label: string, value: string, selected: boolean, locked: boolean, action: () => void, tip?: string): void {
    const pc = this.pc;
    if (selected) pc.rect(x - 3, y - 3, PW + 6, ROW, 1);
    const on = selected ? 0 : 1;
    this.t(label, x, y, "left", on);
    if (locked) pc.icon(PADLOCK, x + PW - 7, y + 1, on);
    else if (value) this.t(value, x + PW, y, "right", on);
    if (this.hover === id && !selected) pc.dither(x - 3, y + 12, PW + 6, 1);
    this.regions.push({ id, x: x - 3, y: y - 3, w: PW + 6, h: ROW, action, tip });
  }

  /** An information line: label left, value right, dots between, a tip on hover. */
  line(id: string, x: number, y: number, label: string, value: string, tip: string, w = PW): void {
    const pc = this.pc;
    const a = x + this.t(label, x, y) + 4;
    const b = x + w - this.t(value, x + w, y, "right") - 4;
    for (let i = a; i < b; i += 2) pc.px(i, y + 9);
    if (this.hover === id) pc.rect(x, y + 12, w, 1);
    this.tip(id, x - 2, y - 3, w + 4, ROW, tip);
  }

  button(id: string, x: number, y: number, w: number, label: string, enabled: boolean, action: () => void, tip?: string): void {
    const pc = this.pc;
    const hovered = this.hover === id && enabled;
    pc.box(x, y, w, BTN_H);
    pc.box(x + 1, y + 1, w - 2, BTN_H - 2);
    this.t(label, x + Math.floor(w / 2), y + 5, "center");
    if (hovered) pc.invert(x + 2, y + 2, w - 4, BTN_H - 4);
    this.regions.push({ id, x, y, w, h: BTN_H, action: enabled ? action : undefined, tip });
  }

  /** A small framed link such as "< Newer". Returns its width. */
  chip(id: string, x: number, y: number, label: string, action: () => void, tip?: string): number {
    const pc = this.pc;
    const w = this.t(label, x + 4, y) + 8;
    pc.box(x, y - 4, w, 17);
    if (this.hover === id) pc.invert(x + 1, y - 3, w - 2, 15);
    this.regions.push({ id, x, y: y - 4, w, h: 17, action, tip });
    return w;
  }

  para(text: string, x: number, y: number, width = PW, lead = 14): number {
    for (const line of wrap(text, width, "jersey")) {
      this.t(line, x, y);
      y += lead;
    }
    return y;
  }
}

/** Jersey 10 at three times its size (the streak and other big numbers). Returns the width. */
const bigNumber = (ui: Ui, text: string, x: number, y: number) => ui.t(text, x, y, "left", 1, 3);

// ------------------------------------------------------------------------------------- dates

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTH_NAMES = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DOW = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DOW_LONG = ["Sundays", "Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays"];

const pad = (n: number) => String(n).padStart(2, "0");
const keyOf = (y: number, m: number, d: number) => `${y}-${pad(m)}-${pad(d)}`;
const parseKey = (k: string) => {
  const [y, m, d] = k.split("-").map(Number);
  return { y, m, d };
};
const utc = (k: string) => {
  const { y, m, d } = parseKey(k);
  return new Date(Date.UTC(y, m - 1, d));
};
const addDays = (k: string, n: number) => {
  const t = utc(k);
  t.setUTCDate(t.getUTCDate() + n);
  return keyOf(t.getUTCFullYear(), t.getUTCMonth() + 1, t.getUTCDate());
};
const weekday = (k: string) => utc(k).getUTCDay();
const longDate = (k: string) => {
  const { y, m, d } = parseKey(k);
  return `${DOW[weekday(k)]} ${d} ${MONTHS[m - 1]} ${y}`;
};
const shortDate = (k: string) => {
  const { m, d } = parseKey(k);
  return `${d} ${MONTHS[m - 1]}`;
};
const daysInMonth = (y: number, m: number) => new Date(Date.UTC(y, m, 0)).getUTCDate();

/** How a day looks in the calendar (7 x 7): solid = goal met, checkered = at least half the
 * goal, a frame = some words, a dot = nothing. */
function dayCell(pc: PixelCanvas, x: number, y: number, words: number, goal: number, met: boolean): void {
  if (met) pc.rect(x, y, 7, 7);
  else if (words >= goal / 2) { pc.box(x, y, 7, 7); pc.dither(x + 1, y + 1, 5, 5); }
  else if (words > 0) pc.box(x, y, 7, 7);
  else pc.px(x + 3, y + 3);
}

const dayTip = (k: string, words: number, met: boolean) =>
  `${longDate(k)}: ${words ? plural(words, "word") : "nothing written"}${met ? ", goal met" : ""}`;

// ------------------------------------------------------------------------------- assignments

function assignmentsPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, act: BookActions): void {
  const pc = ui.pc;
  const capacity = snap.game.upgrades.capacity;
  const needs = (t: Tier) => game.tiers.find((x) => x.id === t)?.capacity ?? 0;
  const top = ui.title("Pick a size, then a subject");
  game.tiers.forEach(({ id: t, words, capacity: need }, i) => {
    const locked = capacity < need;
    const value = locked ? `Capacity ${need}` : `${fmt(words)} words`;
    const tip = locked ? `${TIER_NAME[t]}: ${fmt(words)} words. Needs arcane capacity ${need}` : `${TIER_NAME[t]}: ${fmt(words)} words`;
    ui.row(`tier-${t}`, LX, top + i * ROW, TIER_NAME[t], locked ? "" : value, st.tier === t, locked, () => { st.tier = t; act.redraw(); }, tip);
  });

  const cur = snap.game.assignment;
  ui.heading("Working on", LX, 262, "The assignment your words go into");
  if (cur) {
    ui.t(`${TIER_NAME[cur.tier]} - ${SUBJECT_NAME(cur.subject)}`, LX, 284);
    ui.t(`${fmt(cur.words)} / ${fmt(cur.target)}`, LX + PW, 284, "right");
    bar(pc, LX, 302, PW, 8, cur.words / Math.max(1, cur.target));
    ui.tip("current", LX - 2, 281, PW + 4, 32, `${TIER_NAME[cur.tier]} on ${SUBJECT_NAME(cur.subject)}: ${fmt(cur.target - cur.words)} words to go`);
  } else {
    ui.para("Nothing. Pick the next one.", LX, 284);
  }

  ui.heading("Subject", RX, RT, "What the assignment is about. Some subjects unlock characters");
  SUBJECTS.forEach((s, i) => {
    const ch = CHARACTERS.find((c) => c.subject === s);
    const tip = ch
      ? `${SUBJECT_NAME(s)}: ${game.masteryForCharacter} essays or bigger unlock ${ch.short}`
      : `${SUBJECT_NAME(s)}: will unlock items`;
    ui.row(`subject-${s}`, RX, RC + 4 + i * ROW, SUBJECT_NAME(s), ch ? ch.short : "", st.subject === s, false, () => { st.subject = s; act.redraw(); }, tip);
  });
  const locked = capacity < needs(st.tier);
  const same = !!cur && cur.tier === st.tier && cur.subject === st.subject;
  const label = locked ? `Needs capacity ${needs(st.tier)}` : same ? "Working on this" : cur ? "Switch to this" : "Begin";
  const tip = locked
    ? "Buy arcane capacity in Upgrades first"
    : same ? "You are already writing this"
    : cur ? "Switch: the current assignment's words are lost"
    : `Start ${TIER_NAME[st.tier]} on ${SUBJECT_NAME(st.subject)}`;
  ui.button("begin", RX, BTN_Y, PW, label, !locked && !same, () => act.startAssignment(st.tier, st.subject), tip);
}

function shelfPage(ui: Ui, game: GameDetails): void {
  const top = ui.title("Every assignment you finished");
  const shelf = game.shelf;
  SUBJECTS.forEach((s, i) => {
    const n = shelf.filter((f) => f.subject === s).length;
    ui.line(`shelf-${s}`, LX, top + i * ROW, SUBJECT_NAME(s), String(n), `${SUBJECT_NAME(s)}: ${plural(n, "finished assignment")}`);
  });

  ui.heading("Recently finished", RX, RT);
  if (shelf.length === 0) {
    ui.para("Nothing yet. Finish an assignment to fill the shelf.", RX, RC + 4);
    return;
  }
  shelf.slice(-16).reverse().forEach((f, i) => {
    ui.line(`finished-${i}`, RX, RC + 4 + i * ROW, `${TIER_NAME[f.tier]}, ${shortDate(f.day)}`, GRADE_NAME[f.grade],
      `${TIER_NAME[f.tier]} on ${SUBJECT_NAME(f.subject)}, ${shortDate(f.day)}: +${fmt(f.crowns)} crowns`);
  });
}

// ------------------------------------------------------------------------------------ ritual

function ritualPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, act: BookActions): void {
  const rules = game.ritualRules;
  const [secs, , brk, bonus] = rules;
  let y = ui.title("One hour of writing without long breaks");
  y = ui.para(
    `Write for ${secs / 60} minutes without stopping. After ${brk / 60} minutes without a word the ritual ` +
      "breaks. While it runs, only your student and the time left are shown.",
    LX,
    y,
  );
  y = ui.para(`A completed ritual earns ${bonus} crowns and counts toward new places to study.`, LX, y + 8);
  ui.para("It does not change your streak.", LX, y + 8);

  const done = snap.game.ritualsCompleted;
  const next = game.locations.find(([, , need]) => done < need);
  ui.heading("Your rituals", RX, RT);
  ui.line("ritual-done", RX, RC + 4, "Completed", String(done), `You have completed ${plural(done, "ritual")}`);
  ui.line("ritual-bonus", RX, RC + 4 + ROW, "Crowns earned", fmt(done * bonus), `${fmt(bonus)} crowns for each completed ritual`);
  if (next) ui.line("ritual-next", RX, RC + 4 + 2 * ROW, "Next place", `${next[2] - done} more`, `${next[1]} opens after ${plural(next[2], "ritual")}`);

  const r = snap.game.ritual;
  if (!r) {
    st.confirmAbandon = false;
    ui.button("ritual-start", RX, BTN_Y, PW, "Begin ritual", true, () => act.startRitual(), "Start the one-hour timer now");
    return;
  }
  ui.heading("Running now", RX, RC + 4 + 4 * ROW);
  ui.t(formatClock(secondsLeft(r, rules)), RX, RC + 4 + 6 * ROW, "left", 1, 3);
  ui.tip("ritual-left", RX - 2, RC + 4 + 6 * ROW - 3, PW, 36, "Time left. Keep writing until the timer runs out");
  ui.line("ritual-words", RX, RC + 4 + 9 * ROW, "Words so far", fmt(r.words), "Words written during this ritual");
  const label = st.confirmAbandon ? "Click again to abandon" : "Abandon";
  ui.button("ritual-abandon", RX, BTN_Y, PW, label, true, () => {
    if (st.confirmAbandon) {
      st.confirmAbandon = false;
      act.abandonRitual();
    } else {
      st.confirmAbandon = true;
      act.redraw();
    }
  }, "End the ritual without a reward");
}

/** Rows of the ritual list on one page. */
const RITUAL_ROWS = 12;

/** Every completed ritual on the left; the selected one's main numbers and minutes on the right. */
function ritualLogPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, rituals: RitualInfo[] | null, act: BookActions): void {
  const pc = ui.pc;
  const top = ui.title("Every completed focus ritual with its numbers");
  const list = rituals ?? [];
  const unrecorded = snap.game.ritualsCompleted - list.length;
  if (!list.length) {
    const y = ui.para("No ritual in the log yet. Complete one and its numbers land here.", LX, top);
    if (unrecorded > 0) ui.para(`${plural(unrecorded, "earlier ritual")} from before the log only count.`, LX, y + 8);
    return;
  }
  st.ritual = Math.min(st.ritual, list.length - 1);
  const pages = Math.ceil(list.length / RITUAL_ROWS);
  st.ritualListPage = Math.min(st.ritualListPage, pages - 1);
  const first = st.ritualListPage * RITUAL_ROWS;
  list.slice(first, first + RITUAL_ROWS).forEach((r, k) => {
    const i = first + k;
    const d = new Date(r.started * 1000);
    const label = `No. ${r.number}   ${d.getDate()} ${MONTHS[d.getMonth()]}`;
    ui.row(`ritual-${i}`, LX, top + k * ROW, label, `${fmt(r.words)} words`, i === st.ritual, false, () => { st.ritual = i; act.redraw(); }, `${ritualWhen(r)}: ${plural(r.words, "word")}`);
  });
  if (pages > 1) {
    const y = BTN_Y + 4;
    if (st.ritualListPage > 0) ui.chip("ritual-newer", LX, y, "< Newer", () => { st.ritualListPage--; act.redraw(); }, "Newer rituals");
    ui.t(`${st.ritualListPage + 1} / ${pages}`, LX + PW / 2, y, "center");
    if (st.ritualListPage < pages - 1) {
      const w = textWidth("Older >", "jersey") + 8;
      ui.chip("ritual-older", LX + PW - w, y, "Older >", () => { st.ritualListPage++; act.redraw(); }, "Older rituals");
    }
  }

  // The selected ritual.
  const r = list[st.ritual];
  ui.heading(`Ritual no. ${r.number}`, RX, RT, ritualWhen(r));
  ui.t(ritualWhen(r), RX, RC + 4);
  ui.line("rl-words", RX, RC + 4 + ROW + 4, "Words", fmt(r.words), "Words written during the ritual");
  ui.line("rl-wpm", RX, RC + 4 + 2 * ROW + 4, "Words / min", String(r.wpm), "Words per minute over the whole ritual");
  ui.line("rl-crowns", RX, RC + 4 + 3 * ROW + 4, "Crowns", `+${fmt(r.crowns)}`, "Crowns from its words and the ritual bonus");
  ui.line("rl-best", RX, RC + 4 + 4 * ROW + 4, "Best minute", String(r.bestMinute), "The most words in one minute");
  ui.line("rl-flow", RX, RC + 4 + 5 * ROW + 4, "Longest flow", `${Math.round(r.longestFlow / 60)} min`, "The longest stretch without a break of half a minute");
  if (r.best) {
    // The record it set, as an inverted badge (as after the ritual).
    const text = `Record: ${{ words: "words", bestMinute: "best minute", longestFlow: "longest flow" }[r.best]}`;
    const tw = textWidth(text, "jersey") + 12;
    const bx = RX + Math.floor((PW - tw) / 2), by = RC + 4 + 7 * ROW;
    pc.rect(bx, by - 3, tw, 16);
    ui.t(text, RX + Math.floor(PW / 2), by, "center", 0);
  }
  // Minute by minute.
  const n = Math.max(1, r.perMinute.length), gw = PW, gh = 70, base = 336;
  const step = Math.max(1, Math.floor(gw / n));
  const gx = RX + Math.floor((gw - n * step) / 2);
  const max = Math.max(1, ...r.perMinute);
  r.perMinute.forEach((m, i) => {
    const h = Math.round((m * gh) / max);
    pc.rect(gx + i * step, base - h, step > 2 ? step - 1 : step, h);
  });
  pc.rect(gx, base + 1, n * step, 1);
  ui.tip("rl-graph", RX, base - gh, gw, gh + 2, "Words in each minute of the ritual");
  const room = game.locations.find(([id]) => id === r.location)?.[1] ?? r.location;
  ui.button("rl-show", RX, BTN_Y, PW, "All numbers", true, () => act.showRitual(r), `Everything this ritual collected, in the ${room}`);
}

function placesPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, act: BookActions): void {
  const done = snap.game.ritualsCompleted;
  const locations = game.locations;
  const here = snap.game.location;
  if (locations.length && (st.place < 0 || st.place >= locations.length)) {
    st.place = Math.max(0, locations.findIndex(([id]) => id === here));
  }
  const top = ui.title("Places to study, opened by completed rituals");
  locations.forEach(([id, name, need], i) => {
    const open = done >= need;
    ui.row(`place-${id}`, LX, top + i * ROW, name, id === here ? "Here" : "", st.place === i, !open,
      () => { st.place = i; act.redraw(); },
      open ? `${name}: open${id === here ? ", you study here" : ""}` : `${name}: opens after ${plural(need, "ritual")} (${need - done} more)`);
  });
  ui.line("places-done", LX, top + locations.length * ROW + 12, "Rituals done", fmt(done), `You have completed ${plural(done, "ritual")}`);

  const sel = locations[st.place];
  if (!sel) return;
  const [id, name, need] = sel;
  const open = done >= need;
  ui.t(name, RX, RT - 2, "left", 1, 2);
  ui.pc.rect(RX, RT + 22, PW, 1);
  const y = ui.para(ROOMS[id]?.about ?? "", RX, RT + 32);
  if (!open) {
    ui.para(`Opens after ${plural(need, "completed ritual")}. ${fmt(need - done)} more to go.`, RX, y + 8);
    ui.button("place-go", RX, BTN_Y, PW, "Locked", false, () => {}, `Complete ${plural(need - done, "more ritual")} first`);
  } else if (id === here) {
    ui.button("place-go", RX, BTN_Y, PW, "You study here", false, () => {}, `The ${name} is shown now`);
  } else {
    ui.button("place-go", RX, BTN_Y, PW, "Study here", true, () => act.setLocation(id), `Move your desk to the ${name}`);
  }
}

// ------------------------------------------------------------------------------------- stats

const goalSet = (s: Stats | null) => new Set(s?.goalDays ?? []);

/** A progress bar: a frame, checkered where empty, solid where done. */
function bar(pc: PixelCanvas, x: number, y: number, w: number, h: number, part: number): void {
  pc.box(x, y, w, h);
  pc.dither(x + 1, y + 1, w - 2, h - 2);
  pc.rect(x + 1, y + 1, Math.round((w - 2) * Math.max(0, Math.min(1, part))), h - 2);
}

/** "4 days": a big number and a word beside it, with a tip. */
function bigCount(ui: Ui, id: string, x: number, y: number, n: number, one: string, tip: string): void {
  const w = bigNumber(ui, fmt(n), x, y);
  ui.t(n === 1 ? one : `${one}s`, x + w + 8, y + 20);
  ui.tip(id, x - 2, y - 3, w + 60, 36, tip);
}

function overviewPage(ui: Ui, snap: Snapshot, s: Stats | null): void {
  const pc = ui.pc;
  const top = ui.title("Your writing at a glance");
  const today = snap.today;
  const goal = snap.settings.dailyGoal;
  const goals = goalSet(s);

  // Streak, big, and the best one beside it
  const streak = s?.streak ?? 0;
  ui.t("Streak", LX, top);
  bigCount(ui, "streak", LX, top + 18, streak, "day", `${plural(streak, "day")} in a row with the goal met`);
  ui.line("best-streak", LX + 160, top + 38, "Best", plural(s?.bestStreak ?? 0, "day"), `Longest streak ever: ${plural(s?.bestStreak ?? 0, "day")}`, PW - 160);

  // Today against the goal
  const ty = top + 64;
  ui.line("today", LX, ty, "Today", today >= goal ? "Goal met" : `${fmt(today)} / ${fmt(goal)}`,
    `Today: ${fmt(today)} of ${fmt(goal)} words (${pct(today, goal)})`);
  bar(pc, LX, ty + 16, PW, 8, today / Math.max(1, goal));

  // This week: seven bars, solid when the goal was met; the dotted line is the goal.
  const wy = ty + 36;
  ui.t("This week", LX, wy);
  ui.tip("week-label", LX - 2, wy - 3, 70, 16, "The last 7 days. Solid bars met the goal");
  const todayKey = s?.todayKey;
  const keys = todayKey ? Array.from({ length: 7 }, (_, i) => addDays(todayKey, i - 6)) : [];
  const words = keys.map((k) => s?.days[k] ?? 0);
  const barTop = wy + 18, bottom = 330, maxH = bottom - barTop;
  const scale = Math.max(goal, ...words, 1);
  const goalY = bottom - Math.round((goal / scale) * maxH);
  for (let x = LX; x < LX + PW; x += 2) pc.px(x, goalY);
  keys.forEach((k, i) => {
    const bx = LX + 6 + i * 40;
    const n = words[i];
    const met = goals.has(k);
    const h = n > 0 ? Math.max(1, Math.round((n / scale) * maxH)) : 0;
    if (h > 0) {
      pc.rect(bx, bottom - h, 30, h);
      if (!met) pc.rect(bx + 1, bottom - h + 1, 28, h - 1, 0), pc.dither(bx + 1, bottom - h + 1, 28, h - 1);
    }
    pc.rect(bx - 2, bottom, 34, 1);
    ui.t(DOW[weekday(k)], bx + 15, bottom + 6, "center");
    if (ui.hover === `week-${i}`) pc.rect(bx - 2, bottom + 19, 34, 1);
    ui.tip(`week-${i}`, bx - 4, barTop, 38, maxH + 22, dayTip(k, n, met));
  });
  // The goal line's tip only where no bar is hovered (bars were pushed first, so this is on top: keep it thin)
  ui.tip("goal-line", LX, goalY, PW, 1, `Dotted line: your daily goal of ${fmt(goal)} words`);

  // Right page: the numbers
  ui.heading("Numbers", RX, RT);
  const best = s?.bestDay;
  const rows: [string, string, string][] = [
    ["This week", fmt(s?.week ?? 0), "Words in the last 7 days, today included"],
    ["All time", fmt(s?.total ?? snap.lifetime), "Every word since you started"],
    ["Best day", best ? fmt(best[1]) : "-", best ? `Best day: ${longDate(best[0])}` : "No writing yet"],
    ["Days written", fmt(s?.daysWritten ?? 0), "Days with at least one word"],
    ["Speed today", s?.wpmToday ? `${s.wpmToday} wpm` : "-", "Words per minute while writing today"],
    ["Speed overall", s?.wpmAll ? `${s.wpmAll} wpm` : "-", "Words per minute while writing, all time"],
  ];
  rows.forEach(([label, value, tip], i) => ui.line(`num-${i}`, RX, RC + 4 + i * 20, label, value, tip));
  ui.para("Speed only counts time spent writing. Set the daily goal in the settings.", RX, RC + 4 + 6 * 20 + 12);
}

function calendarPage(ui: Ui, st: BookState, snap: Snapshot, s: Stats | null, act: BookActions): void {
  const pc = ui.pc;
  const d0 = new Date();
  const todayKey = s?.todayKey ?? keyOf(d0.getFullYear(), d0.getMonth() + 1, d0.getDate());
  const now = parseKey(todayKey);
  if (!st.calYear) st.calYear = now.y;
  if (!st.calMonth) st.calMonth = now.m;
  const days = s?.days ?? {};
  const goals = goalSet(s);
  const goal = snap.settings.dailyGoal;
  const firstYear = Math.min(now.y, ...Object.keys(days).map((k) => parseKey(k).y));
  const year = st.calYear;

  // Heading with the year and arrows
  const top = ui.title("Every day you wrote");
  const arrow = (id: string, x: number, dir: -1 | 1, enabled: boolean) => {
    const w = ui.t(dir < 0 ? "<" : ">", x, LT);
    if (!enabled) pc.dither(x, LT - 1, w, 12);
    if (ui.hover === id && enabled) pc.rect(x - 1, LT + 12, w + 2, 1);
    ui.regions.push({
      id, x: x - 4, y: LT - 4, w: w + 8, h: 18,
      tip: enabled ? `Show ${year + dir}` : dir < 0 ? `No writing before ${year}` : "The future isn't written yet",
      action: enabled ? () => { st.calYear += dir; act.redraw(); } : undefined,
    });
  };
  arrow("cal-prev", LX + PW - 64, -1, year > firstYear);
  ui.t(String(year), LX + PW - 32, LT, "center");
  ui.tip("cal-year", LX + PW - 50, LT - 3, 36, 16, `${year}: ${plural(Object.entries(days).filter(([k]) => k.startsWith(`${year}-`)).reduce((a, [, n]) => a + n, 0), "word")}`);
  arrow("cal-next", LX + PW - 8, 1, year < now.y);

  // Twelve months, 4 across, 3 down. Weeks start on Monday.
  const monthWords = (y: number, m: number) => {
    let sum = 0;
    for (let d = 1; d <= daysInMonth(y, m); d++) sum += days[keyOf(y, m, d)] ?? 0;
    return sum;
  };
  for (let m = 1; m <= 12; m++) {
    const mx = LX + ((m - 1) % 4) * 73;
    const my = top + Math.floor((m - 1) / 4) * 80;
    const selected = m === st.calMonth;
    const lw = textWidth(MONTHS[m - 1], "jersey");
    if (selected) pc.rect(mx - 2, my - 3, lw + 4, 16);
    ui.t(MONTHS[m - 1], mx, my, "left", selected ? 0 : 1);
    const select = () => { st.calMonth = m; act.redraw(); };
    ui.regions.push({
      id: `month-${m}`, x: mx - 3, y: my - 3, w: 68, h: 76, action: select,
      tip: `${MONTH_NAMES[m - 1]} ${year}: ${plural(monthWords(year, m), "word")}`,
    });
    if (ui.hover === `month-${m}` && !selected) pc.rect(mx - 2, my + 13, lw + 4, 1);
    const firstCol = (weekday(keyOf(year, m, 1)) + 6) % 7;
    for (let d = 1; d <= daysInMonth(year, m); d++) {
      const k = keyOf(year, m, d);
      if (k > todayKey) break;
      const slot = firstCol + d - 1;
      const cx = mx + (slot % 7) * 9;
      const cy = my + 18 + Math.floor(slot / 7) * 9;
      const words = days[k] ?? 0;
      dayCell(pc, cx, cy, words, goal, goals.has(k));
      const id = `day-${k}`;
      if (ui.hover === id) pc.box(cx - 1, cy - 1, 9, 9);
      ui.regions.push({ id, x: cx - 1, y: cy - 1, w: 9, h: 9, action: select, tip: dayTip(k, words, goals.has(k)) });
    }
  }

  // Right page: the selected month
  const m = st.calMonth;
  const keys = Array.from({ length: daysInMonth(year, m) }, (_, i) => keyOf(year, m, i + 1)).filter((k) => k <= todayKey);
  const written = keys.filter((k) => (days[k] ?? 0) > 0);
  const total = keys.reduce((a, k) => a + (days[k] ?? 0), 0);
  const met = keys.filter((k) => goals.has(k)).length;
  const best = keys.reduce<string | null>((b, k) => ((days[k] ?? 0) > (b ? days[b] ?? 0 : 0) ? k : b), null);
  const [py, pm] = m === 1 ? [year - 1, 12] : [year, m - 1];
  const prevTotal = monthWords(py, pm);

  ui.heading(`${MONTH_NAMES[m - 1]} ${year}`, RX, RT);
  if (keys.length === 0) {
    ui.para("This month hasn't started yet.", RX, RC + 4);
  } else {
    const rows: [string, string, string, string][] = [
      ["cal-words", "Words", fmt(total), `Words written in ${MONTH_NAMES[m - 1]}`],
      ["cal-written", "Days written", `${written.length} of ${keys.length}`, "Days with at least one word"],
      ["cal-goal", "Goal met", plural(met, "day"), `Goal met on ${pct(met, keys.length)} of the days`],
      ["cal-best", "Best day", best ? fmt(days[best]) : "-", best ? `Best day: ${longDate(best)}` : "No writing this month"],
      ["cal-avg", "Average", written.length ? fmt(Math.round(total / written.length)) : "-", "Average words on the days you wrote"],
    ];
    rows.forEach(([id, label, value, tip], i) => ui.line(id, RX, RC + 4 + i * 20, label, value, tip));
    const diff = prevTotal ? Math.round(((total - prevTotal) / prevTotal) * 100) : null;
    ui.line("cal-prev-month", RX, RC + 4 + 5 * 20, `Compared with ${MONTH_NAMES[pm - 1]}`, diff === null ? "-" : `${diff >= 0 ? "+" : ""}${diff}%`,
      `${MONTH_NAMES[pm - 1]} ${py}: ${plural(prevTotal, "word")}`);
  }
  ui.para("Hover a day for details. Click a month to see it here.", RX, RC + 4 + 6 * 20 + 12);

  // Legend
  const legend: [string, number, boolean, string][] = [
    ["Goal", goal, true, "Solid: goal met"],
    ["Half", goal / 2, false, "Checkered: at least half the goal"],
    ["Some", 1, false, "A frame: some words"],
    ["None", 0, false, "A dot: nothing written"],
  ];
  legend.forEach(([label, words, isMet, tip], i) => {
    const x = RX + i * 71, y = 324;
    dayCell(pc, x, y + 1, words, goal, isMet);
    const w = ui.t(label, x + 12, y);
    if (ui.hover === `legend-${i}`) pc.rect(x, y + 13, w + 12, 1);
    ui.tip(`legend-${i}`, x - 2, y - 3, w + 16, 16, tip);
  });
}

interface Run {
  start: string;
  end: string;
  len: number;
}

function streakRuns(goalDays: string[]): Run[] {
  const runs: Run[] = [];
  for (const k of [...goalDays].sort()) {
    const last = runs[runs.length - 1];
    if (last && addDays(last.end, 1) === k) {
      last.end = k;
      last.len++;
    } else runs.push({ start: k, end: k, len: 1 });
  }
  return runs;
}

function streaksPage(ui: Ui, s: Stats | null): void {
  const pc = ui.pc;
  const top = ui.title("Days in a row with the daily goal met");
  const streak = s?.streak ?? 0;
  ui.t("Current", LX, top);
  bigCount(ui, "streak-now", LX, top + 18, streak, "day", `${plural(streak, "day")} in a row. Meet today's goal to add one`);
  ui.line("streak-best", LX + 160, top + 38, "Best", plural(s?.bestStreak ?? 0, "day"), `Longest streak ever: ${plural(s?.bestStreak ?? 0, "day")}`, PW - 160);

  ui.heading("Longest streaks", LX, top + 66);
  const todayKey = s?.todayKey ?? "";
  const runs = streakRuns(s?.goalDays ?? []);
  const best = [...runs].sort((a, b) => b.len - a.len || (a.end < b.end ? 1 : -1)).slice(0, 8);
  if (best.length === 0) ui.para("None yet. Meet your daily goal to start one.", LX, top + 90);
  best.forEach((r, i) => {
    const running = !!todayKey && (r.end === todayKey || r.end === addDays(todayKey, -1));
    const span = r.len === 1 ? shortDate(r.start) : `${shortDate(r.start)} - ${shortDate(r.end)}`;
    ui.line(`run-${i}`, LX, top + 90 + i * ROW, span, plural(r.len, "day"),
      `${longDate(r.start)} to ${longDate(r.end)}${running ? ", still going" : ""}`);
  });

  // Right page: how often the goal is met on each weekday (since the first day you wrote)
  ui.heading("Goal by weekday", RX, RT, "How often you meet the goal on each day of the week");
  const dayKeys = Object.keys(s?.days ?? {}).sort();
  const goals = goalSet(s);
  const seen = Array(7).fill(0), hit = Array(7).fill(0);
  if (dayKeys.length && todayKey) {
    // Today only counts once its goal is met, like the streak.
    const last = goals.has(todayKey) ? todayKey : addDays(todayKey, -1);
    for (let k = dayKeys[0]; k <= last; k = addDays(k, 1)) {
      const d = weekday(k);
      seen[d]++;
      if (goals.has(k)) hit[d]++;
    }
  }
  [1, 2, 3, 4, 5, 6, 0].forEach((d, i) => {
    const y = RC + 4 + i * 22;
    const rate = seen[d] ? hit[d] / seen[d] : 0;
    ui.t(DOW[d], RX, y);
    bar(pc, RX + 44, y, 180, 10, rate);
    ui.t(seen[d] ? `${Math.round(rate * 100)}%` : "-", RX + PW, y, "right");
    if (ui.hover === `wd-${d}`) pc.rect(RX, y + 14, PW, 1);
    ui.tip(`wd-${d}`, RX - 2, y - 4, PW + 4, 20, `${DOW_LONG[d]}: goal met ${hit[d]} of ${seen[d]} times`);
  });
  const allSeen = seen.reduce((a, b) => a + b, 0), allHit = hit.reduce((a, b) => a + b, 0);
  ui.line("goal-days", RX, RC + 4 + 7 * 22 + 12, "Goal days", fmt(goals.size), "Days the goal was met, ever");
  ui.line("goal-rate", RX, RC + 4 + 7 * 22 + 12 + 20, "Goal rate", allSeen ? pct(allHit, allSeen) : "-", "Share of days with the goal met since you started");
}

// One row per keyboard row: [x offset, [scan code, width]...]. ISO layout, main block only.
const span = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const KEY = 34, GAP = 2;
const keyRow = (codes: number[]) => codes.map((c): [number, number] => [c, KEY]);
const KEY_ROWS: [number, [number, number][]][] = [
  [0, [...keyRow([0x29, ...span(0x02, 0x0d)]), [0x0e, 70]]],
  [0, [[0x0f, 52], ...keyRow(span(0x10, 0x1b)), [0x1c, 52]]],
  [62, keyRow([...span(0x1e, 0x28), 0x2b])],
  [44, keyRow([0x56, ...span(0x2c, 0x35)])],
  [146, [[0x39, 252]]],
];
const SHORT_LABEL: Record<string, string> = { BACKSPACE: "Back", TAB: "Tab", ENTER: "Enter", SPACE: "Space" };

function keysPage(ui: Ui, s: Stats | null): void {
  const pc = ui.pc;
  const keys = s?.keys ?? [];
  const byCode = new Map(keys.map((k) => [k.code, k]));
  const total = keys.reduce((a, k) => a + k.count, 0);
  const max = Math.max(1, ...keys.map((k) => k.count));

  // The keyboard crosses the spine: one heading over both pages.
  ui.t("How often you press each key", LX, LT);
  ui.t(`${fmt(total)} presses`, RX + PW, LT, "right");
  pc.rect(LX, LT + 14, RX + PW - LX, 1);
  ui.tip("keys-total", RX + PW - 110, LT - 3, 112, 16, "Every counted key press. Shortcuts and held keys don't count");

  const x0 = LX + 14, y0 = C + 4;
  pc.rect(x0 - 6, y0 - 4, 590, 4 * (KEY + GAP) + 24 + 8, 0);
  const drawn = new Set<number>();
  KEY_ROWS.forEach(([off, row], j) => {
    let x = x0 + off;
    const y = y0 + j * (KEY + GAP);
    for (const [code, w] of row) {
      const k = byCode.get(code);
      const count = k?.count ?? 0;
      const label = k?.label ?? "";
      const h = j === 4 ? 24 : KEY;
      drawn.add(code);
      const level = count === 0 ? 0 : count >= max * 0.5 ? 3 : count >= max * 0.2 ? 2 : 1;
      pc.box(x, y, w, h);
      if (level === 3) pc.rect(x + 1, y + 1, w - 2, h - 2);
      else if (level === 2) pc.dither(x + 1, y + 1, w - 2, h - 2);
      else if (level === 1) for (let a = 3; a < w - 2; a += 4) for (let b = 3; b < h - 2; b += 4) pc.px(x + a, y + b);
      // Label on a clear patch so it stays readable over the shading
      const text = SHORT_LABEL[label] ?? ([...label].length === 1 && (hasGlyph(label, "jersey") || hasGlyph(label)) ? label : "");
      if (text) {
        const tw = textWidth(text, "jersey");
        const tx = x + Math.floor((w - tw) / 2), ty = y + Math.floor((h - 10) / 2);
        if (level > 0) pc.rect(tx - 2, ty - 3, tw + 4, 16, level === 3 ? 1 : 0);
        ui.t(text, tx, ty, "left", level === 3 ? 0 : 1);
      }
      const id = `key-${code}`;
      if (ui.hover === id) pc.invert(x, y, w, h);
      const name = label || "This key";
      ui.tip(id, x, y, w, h, count ? `${name}: ${plural(count, "press", "presses")}, ${pct(count, total)}` : `${name}: not pressed yet`);
      x += w + GAP;
    }
  });

  // Below: the most used key and everything not on the drawn keyboard
  const top = [...keys].sort((a, b) => b.count - a.count)[0];
  const others = keys.filter((k) => !drawn.has(k.code) && k.count > 0).sort((a, b) => b.count - a.count);
  const otherTotal = others.reduce((a, k) => a + k.count, 0);
  const y1 = 306;
  if (top && top.count) {
    const shown = hasGlyph(top.label, "jersey") || top.label.length > 1 ? top.label : "?";
    ui.line("keys-top", LX, y1, "Most used", `${shown} ${pct(top.count, total)}`, `${top.label}: ${plural(top.count, "press", "presses")}`);
  }
  ui.line("keys-other", RX, y1, "Other keys", fmt(otherTotal),
    others.length ? `Most used: ${others.slice(0, 4).map((k) => `${k.label} ${fmt(k.count)}`).join(", ")}` : "Arrows, Delete and other keys not drawn above");
  ui.t("Only totals are kept.", LX, 330);
  ui.tip("keys-privacy", LX - 2, 327, 150, 16, "Only a total per key is saved, never what you type or in which order");
  ui.t("Hover a key for details.", RX, 330);
}

// ---------------------------------------------------------------------------------- upgrades

function upgradesPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, act: BookActions): void {
  const pc = ui.pc;
  const levels = snap.game.upgrades;
  const max = (u: Upgrade) => game.upgradeMax[UPGRADES.indexOf(u)];
  const top = ui.title("Spend crowns on better tools. Each one also furnishes the room.");
  UPGRADES.forEach((u, i) => {
    ui.row(`upgrade-${u}`, LX, top + i * ROW, UPGRADE_INFO[u].name, `Lv ${levels[u]}`, st.upgrade === u, false,
      () => { st.upgrade = u; act.redraw(); }, `${UPGRADE_INFO[u].name}: level ${levels[u]} of ${max(u)}`);
  });
  ui.t("You have", LX, 300);
  pc.icon(ICON.crown, LX, 320);
  ui.t(fmt(snap.game.crowns), LX + 16, 318, "left", 1, 2);
  ui.tip("have-crowns", LX - 2, 297, PW, 46, `${fmt(snap.game.crowns)} crowns, earned by writing`);

  const u = st.upgrade;
  const info = UPGRADE_INFO[u];
  const level = levels[u];
  ui.t(info.name, RX, RT - 2, "left", 1, 2);
  pc.rect(RX, RT + 22, PW, 1);
  let y = ui.para(info.text, RX, RT + 32);
  y += 8;
  // One box per level, filled up to the current one.
  ui.t("Level", RX, y);
  const m = max(u);
  const box = Math.min(14, Math.floor((PW - 56) / Math.max(1, m)));
  for (let i = 0; i < m; i++) {
    pc.box(RX + 56 + i * box, y, box - 3, box - 3);
    if (i < level) pc.rect(RX + 58 + i * box, y + 2, box - 7, box - 7);
  }
  ui.tip("level-boxes", RX - 2, y - 3, PW, 18, `Level ${level} of ${m}`);
  y += 28;
  if (u === "quill") {
    const [now, next] = game.crownsPerWord;
    ui.line("quill-now", RX, y, "Now", `${now.toFixed(3)} / word`, "Crowns per word at this level");
    if (level < m) ui.line("quill-next", RX, y + 20, "Next", `${next.toFixed(3)} / word`, "Crowns per word after the next level");
  } else if (u === "insight") {
    ui.line("insight-level", RX, y, "Level", `${level} of ${m}`, "Higher insight makes better grades more likely");
  } else {
    const next = game.tiers.find((t) => t.capacity === level + 1);
    ui.line("capacity-level", RX, y, "Level", `${level} of ${m}`, "Each level opens a bigger assignment");
    if (next) ui.line("capacity-next", RX, y + 20, "Opens next", TIER_NAME[next.id], `The next level opens ${TIER_NAME[next.id]}`);
  }

  const cost = game.upgradeCosts[UPGRADES.indexOf(u)];
  if (cost === null) {
    ui.button("buy", RX, BTN_Y, PW, "Max level", false, () => {}, `${info.name} is fully upgraded`);
  } else {
    pc.icon(ICON.crown, RX, 326);
    ui.t(`Cost ${fmt(cost)}`, RX + 16, 326);
    const can = snap.game.crowns >= cost;
    ui.button("buy", RX, BTN_Y, PW, can ? "Buy" : "Not enough crowns", can, () => act.buyUpgrade(u),
      can ? `Buy level ${level + 1} for ${fmt(cost)} crowns` : `${fmt(cost - snap.game.crowns)} more crowns needed`);
  }
}

function charactersPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails, act: BookActions): void {
  const unlocked = game.unlockedCharacters;
  const need = game.masteryForCharacter;
  const atDesk = snap.game.character;
  const top = ui.title("Students who can join you");
  CHARACTERS.forEach((c, i) => {
    const open = unlocked.includes(c.id);
    ui.row(`char-${c.id}`, LX, top + i * ROW, c.short, c.id === atDesk ? "At the desk" : "", st.character === i, !open,
      () => { st.character = i; act.redraw(); },
      open ? `${c.name}: unlocked` : `${c.name}: ${need} essays or bigger in ${SUBJECT_NAME(c.subject!)}`);
  });

  const c = CHARACTERS[st.character];
  // The full name, big when it fits.
  const big = textWidth(c.name, "jersey") * 2 <= PW;
  ui.t(c.name, RX, big ? RT - 2 : RT + 6, "left", 1, big ? 2 : 1);
  ui.pc.rect(RX, RT + 22, PW, 1);
  let y = RT + 34;
  if (c.id === atDesk) {
    ui.button("char-use", RX, BTN_Y, PW, "At the desk", false, () => {}, `${c.short} is writing with you now`);
  } else if (unlocked.includes(c.id)) {
    ui.button("char-use", RX, BTN_Y, PW, "Sit at the desk", true, () => act.setCharacter(c.id), `Let ${c.short} write with you`);
  }
  if (!c.subject) {
    ui.para("The student you start with.", RX, y);
    return;
  }
  const mastery = game.mastery.find(([subject]) => subject === c.subject)?.[1] ?? 0;
  ui.line("char-subject", RX, y, "Subject", SUBJECT_NAME(c.subject), `${c.short} studies ${SUBJECT_NAME(c.subject)}`);
  y = ui.para(`Finish ${need} essays or bigger in this subject.`, RX, y + 24);
  ui.t(`${Math.min(mastery, need)} / ${need}`, RX, y + 6, "left", 1, 3);
  ui.tip("mastery", RX - 2, y + 3, 120, 36, `${plural(mastery, "essay")} or bigger finished in ${SUBJECT_NAME(c.subject)}`);
  ui.t(unlocked.includes(c.id) ? "Unlocked" : "Locked", RX, y + 46);
}
