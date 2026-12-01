// The spellbook menu: an open book over the scene. Bookmarks on the right edge pick a
// section, bookmarks on the left edge pick a page inside it (only when a section has more
// than one). Everything is drawn on the pixel canvas; clickable and hoverable areas are
// returned as regions, and every region's tip is shown in the bottom strip while hovered.

import type { GameDetails, Settings, Snapshot, Stats, Subject, Tier, Upgrade } from "./api";
import { DEFAULT_RULES, formatClock, secondsLeft } from "./ritual";
import { glyph, hasGlyph, LETTER_SPACING, textWidth, wrap } from "./font";
import {
  CHARACTERS, GRADE_NAME, MASTERY_FOR_CHARACTER, SUBJECTS, SUBJECT_NAME, TIERS, TIER_CAPACITY, TIER_NAME,
  TIER_WORDS, UPGRADES, UPGRADE_INFO, crownsPerWord,
} from "./names";
import type { PixelCanvas } from "./pixel";

export type Page =
  | "assignments" | "shelf"
  | "ritual" | "places"
  | "stats" | "calendar" | "streaks" | "keys"
  | "upgrades"
  | "characters"
  | "settings" | "theme";

interface Section {
  id: string;
  name: string;
  icon: string;
  pages: Page[];
}

const SECTIONS: Section[] = [
  { id: "assignments", name: "ASSIGNMENTS", icon: "....#|...#.|..#..|.#...|#....", pages: ["assignments", "shelf"] },
  { id: "ritual", name: "FOCUS RITUAL", icon: "..#..|.#.#.|#####|.#.#.|..#..", pages: ["ritual", "places"] },
  { id: "stats", name: "STATS", icon: "....#|..#.#|..#.#|#.#.#|#####", pages: ["stats", "calendar", "streaks", "keys"] },
  { id: "upgrades", name: "UPGRADES", icon: "..#..|.###.|#.#.#|..#..|..#..", pages: ["upgrades"] },
  { id: "characters", name: "CHARACTERS", icon: ".###.|#.#.#|#####|#...#|.###.", pages: ["characters"] },
  { id: "settings", name: "SETTINGS", icon: "#.#.#|.###.|##.##|.###.|#.#.#", pages: ["settings", "theme"] },
];

const PAGE_INFO: Record<Page, { name: string; icon: string }> = {
  assignments: { name: "PICK AN ASSIGNMENT", icon: "#.###|.....|#.###|.....|#.###" },
  shelf: { name: "SHELF OF FINISHED WORK", icon: "##.##|##.##|##.##|##.##|#####" },
  ritual: { name: "FOCUS RITUAL", icon: "#####|.#.#.|..#..|.#.#.|#####" },
  places: { name: "PLACES TO STUDY", icon: "..#..|.#.#.|#...#|#.#.#|#.#.#" },
  stats: { name: "OVERVIEW", icon: "....#|..#.#|..#.#|#.#.#|#####" },
  calendar: { name: "CALENDAR", icon: "#####|#.#.#|#####|#.#.#|#####" },
  streaks: { name: "STREAKS", icon: "..#..|.##..|.###.|#####|.###." },
  keys: { name: "KEYS", icon: "#####|#.#.#|#####|#...#|#####" },
  upgrades: { name: "UPGRADES", icon: "" },
  characters: { name: "CHARACTERS", icon: "" },
  settings: { name: "GENERAL SETTINGS", icon: "#.#.#|.###.|##.##|.###.|#.#.#" },
  theme: { name: "THEME", icon: ".##..|#....|#....|#....|.##.." },
};

const sectionOf = (p: Page) => SECTIONS.find((s) => s.pages.includes(p))!;

export interface Region {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Clickable when set. */
  action?: () => void;
  /** Shown in the bottom strip while hovered. */
  tip?: string;
}

export interface BookState {
  page: Page;
  /** Last page shown per section, so a section reopens where you left it. */
  lastPage: Record<string, Page>;
  tier: Tier;
  subject: Subject;
  upgrade: Upgrade;
  character: number;
  /** Place selected on the places page (-1: the current one). */
  place: number;
  /** Abandon needs a second click. */
  confirmAbandon: boolean;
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
  calYear: 0,
  calMonth: 0,
});

export interface BookActions {
  startAssignment(tier: Tier, subject: Subject): void;
  buyUpgrade(u: Upgrade): void;
  updateSettings(patch: Partial<Settings>): void;
  startRitual(): void;
  abandonRitual(): void;
  setCharacter(id: string): void;
  setLocation(id: string): void;
  redraw(): void;
}

// Geometry (native pixels inside the 256 x 144 window)
const BX = 10, BY = 14, BW = 226, BH = 116;
const SPINE = BX + 113;
const LX = BX + 6, RX = SPINE + 6, PW = 100;
const TAB_W = 8, TAB_H = 13;
const TAB_RX = BX + BW, TAB_LX = BX - TAB_W;

const fmt = (n: number) => n.toLocaleString("en-US");
const pct = (part: number, whole: number) => {
  if (whole <= 0) return "0%";
  const p = (part / whole) * 100;
  return `${p.toFixed(p < 1 ? 2 : p < 10 ? 1 : 0)}%`;
};
const plural = (n: number, one: string, many = `${one}S`) => `${fmt(n)} ${n === 1 ? one : many}`;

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
  regions.push({ id: "book", x: BX, y: BY, w: BW, h: BH }); // blank paper: no tip from the scene behind

  const section = sectionOf(st.page);
  const goTo = (p: Page) => {
    st.page = p;
    st.lastPage[sectionOf(p).id] = p;
    act.redraw();
  };

  // Section bookmarks on the right (blank the strip first so nothing behind peeks through)
  pc.rect(TAB_RX, BY, TAB_W, BH, 0);
  SECTIONS.forEach((s, i) => {
    const y = BY + 5 + i * (TAB_H + 2);
    const active = s === section;
    pc.rect(TAB_RX, y, TAB_W, TAB_H, 1);
    if (!active) pc.rect(TAB_RX, y + 1, TAB_W - 1, TAB_H - 2, 0);
    else pc.rect(TAB_RX - 2, y + 1, 2, TAB_H - 2, 1);
    icon(pc, s.icon, TAB_RX + 1, y + 4, active ? 0 : 1);
    if (hover === `tab-${s.id}` && !active) pc.dither(TAB_RX + 1, y + 1, TAB_W - 2, TAB_H - 2);
    regions.push({
      id: `tab-${s.id}`, x: TAB_RX - 1, y, w: TAB_W + 1, h: TAB_H, tip: s.name,
      action: () => goTo(st.lastPage[s.id] ?? s.pages[0]),
    });
  });

  // Page bookmarks on the left
  if (section.pages.length > 1) {
    pc.rect(TAB_LX, BY, TAB_W, BH, 0);
    section.pages.forEach((p, i) => {
      const y = BY + 5 + i * (TAB_H + 2);
      const active = p === st.page;
      pc.rect(TAB_LX, y, TAB_W, TAB_H, 1);
      if (!active) pc.rect(TAB_LX + 1, y + 1, TAB_W - 1, TAB_H - 2, 0);
      else pc.rect(TAB_LX + TAB_W, y + 1, 2, TAB_H - 2, 1);
      icon(pc, PAGE_INFO[p].icon, TAB_LX + 2, y + 4, active ? 0 : 1);
      if (hover === `page-${p}` && !active) pc.dither(TAB_LX + 1, y + 1, TAB_W - 2, TAB_H - 2);
      regions.push({ id: `page-${p}`, x: TAB_LX, y, w: TAB_W + 1, h: TAB_H, tip: PAGE_INFO[p].name, action: () => goTo(p) });
    });
  }

  const ui = new Ui(pc, hover, regions);
  switch (st.page) {
    case "assignments": return assignmentsPage(ui, st, snap, act);
    case "shelf": return shelfPage(ui, game);
    case "ritual": return ritualPage(ui, st, snap, game, act);
    case "places": return placesPage(ui, st, snap, game, act);
    case "stats": return overviewPage(ui, snap, stats);
    case "calendar": return calendarPage(ui, st, snap, stats, act);
    case "streaks": return streaksPage(ui, stats);
    case "keys": return keysPage(ui, stats);
    case "upgrades": return upgradesPage(ui, st, snap, game, act);
    case "characters": return charactersPage(ui, st, snap, game, act);
    case "settings": return settingsPage(ui, snap.settings, act);
    case "theme": return themePage(ui, snap.settings, act);
  }
}

// ---------------------------------------------------------------------------------------------

class Ui {
  constructor(readonly pc: PixelCanvas, readonly hover: string | null, readonly regions: Region[]) {}

  /** A hover-only area (no click). */
  tip(id: string, x: number, y: number, w: number, h: number, tip: string): void {
    this.regions.push({ id, x, y, w, h, tip });
  }

  title(text: string, tip?: string): void {
    this.pc.text(text, LX, BY + 5);
    this.pc.rect(LX, BY + 13, PW, 1);
    if (tip) this.tip(`title-${text}`, LX, BY + 4, textWidth(text) + 2, 9, tip);
  }

  /** Small heading with a rule under it (right page). */
  heading(text: string, x: number, y: number, tip?: string): void {
    this.pc.small(text, x, y);
    this.pc.rect(x, y + 6, PW - 2, 1);
    if (tip) this.tip(`heading-${text}`, x, y - 1, PW - 2, 7, tip);
  }

  /** A list row: label left, value right; selected rows are inverted. */
  row(id: string, x: number, y: number, label: string, value: string, selected: boolean, dim: boolean, action: () => void, tip?: string): void {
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
    this.regions.push({ id, x: x - 1, y: y - 1, w: PW + 1, h: 7, action, tip });
  }

  /** An information line: label left, value right, a tip on hover. */
  line(id: string, x: number, y: number, label: string, value: string, tip: string, w = PW - 2): void {
    const pc = this.pc;
    pc.small(label, x, y);
    pc.small(value, x + w, y, "right");
    if (this.hover === id) pc.dither(x, y + 6, w, 1);
    this.tip(id, x - 1, y - 1, w + 2, 8, tip);
  }

  button(id: string, x: number, y: number, w: number, label: string, enabled: boolean, action: () => void, tip?: string): void {
    const pc = this.pc;
    const hovered = this.hover === id && enabled;
    pc.rect(x, y, w, 11, 1);
    if (!hovered) pc.rect(x + 1, y + 1, w - 2, 9, 0);
    pc.small(label, x + Math.floor(w / 2), y + 3, "center", hovered ? 0 : 1, !enabled);
    this.regions.push({ id, x, y, w, h: 11, action: enabled ? action : undefined, tip });
  }

  /** Small clickable value like "- 500 +" pieces. */
  chip(id: string, x: number, y: number, label: string, action: () => void, tip?: string): number {
    const pc = this.pc;
    const w = pc.small(label, x + 2, y, "left", 1) + 4;
    pc.rect(x, y - 2, w, 1);
    pc.rect(x, y + 6, w, 1);
    pc.rect(x - 1, y - 1, 1, 7);
    pc.rect(x + w, y - 1, 1, 7);
    if (this.hover === id) pc.dither(x, y - 1, w, 7);
    this.regions.push({ id, x: x - 1, y: y - 2, w: w + 2, h: 9, action, tip });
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

function icon(pc: PixelCanvas, pattern: string, x: number, y: number, on: number): void {
  pattern.split("|").forEach((row, j) => {
    for (let i = 0; i < row.length; i++) if (row[i] === "#") pc.px(x + i, y + j, on);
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

// ------------------------------------------------------------------------------------- dates

const MONTHS = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const MONTH_NAMES = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
const DOW = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const DOW_LONG = ["SUNDAYS", "MONDAYS", "TUESDAYS", "WEDNESDAYS", "THURSDAYS", "FRIDAYS", "SATURDAYS"];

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

/** How a day looks in the calendar: 2x2 pixels, fuller = more words, solid = goal met. */
function dayCell(pc: PixelCanvas, x: number, y: number, words: number, goal: number, met: boolean): void {
  if (met) pc.rect(x, y, 2, 2);
  else if (words >= goal / 2) { pc.px(x, y); pc.px(x, y + 1); pc.px(x + 1, y + 1); }
  else if (words > 0) { pc.px(x + 1, y); pc.px(x, y + 1); }
  else pc.px(x, y + 1);
}

const dayTip = (k: string, words: number, met: boolean) =>
  `${longDate(k)}: ${words ? plural(words, "WORD") : "NOTHING WRITTEN"}${met ? ", GOAL MET" : ""}`;

// ------------------------------------------------------------------------------- assignments

function assignmentsPage(ui: Ui, st: BookState, snap: Snapshot, act: BookActions): void {
  const pc = ui.pc;
  const capacity = snap.game.upgrades.capacity;
  ui.title("ASSIGNMENTS", "PICK A SIZE, THEN A SUBJECT");
  TIERS.forEach((t, i) => {
    const locked = capacity < TIER_CAPACITY[t];
    const words = TIER_WORDS[t];
    const value = locked ? `CAP ${TIER_CAPACITY[t]}` : words >= 1000 ? `${words / 1000}K` : String(words);
    const tip = locked
      ? `${TIER_NAME[t]}: ${fmt(words)} WORDS. NEEDS ARCANE CAPACITY ${TIER_CAPACITY[t]}`
      : `${TIER_NAME[t]}: ${fmt(words)} WORDS`;
    ui.row(`tier-${t}`, LX, BY + 18 + i * 8, TIER_NAME[t], value, st.tier === t, locked, () => { st.tier = t; act.redraw(); }, tip);
  });

  const cur = snap.game.assignment;
  pc.small("WORKING ON", LX, BY + 80);
  ui.tip("working-on", LX - 1, BY + 79, 45, 7, "THE ASSIGNMENT YOUR WORDS GO INTO");
  pc.rect(LX, BY + 86, PW - 2, 1);
  if (cur) {
    pc.small(TIER_NAME[cur.tier], LX, BY + 89);
    pc.small(SUBJECT_NAME(cur.subject), LX, BY + 96);
    pc.small(`${fmt(cur.words)} / ${fmt(cur.target)}`, LX, BY + 103);
    ui.tip("current", LX - 1, BY + 88, PW, 21,
      `${TIER_NAME[cur.tier]} ON ${SUBJECT_NAME(cur.subject)}: ${fmt(cur.target - cur.words)} WORDS TO GO`);
  } else {
    ui.para("NOTHING. PICK THE NEXT ONE.", LX, BY + 89);
  }

  pc.small("SUBJECT", RX, BY + 4);
  ui.tip("subject-heading", RX - 1, BY + 3, 30, 7, "WHAT THE ASSIGNMENT IS ABOUT. SOME SUBJECTS UNLOCK CHARACTERS");
  pc.rect(RX, BY + 10, PW - 2, 1);
  SUBJECTS.forEach((s, i) => {
    const ch = CHARACTERS.find((c) => c.subject === s);
    const tip = ch
      ? `${SUBJECT_NAME(s)}: ${MASTERY_FOR_CHARACTER} ESSAYS OR BIGGER UNLOCK ${ch.short}`
      : `${SUBJECT_NAME(s)}: WILL UNLOCK ITEMS`;
    ui.row(`subject-${s}`, RX, BY + 14 + i * 8, SUBJECT_NAME(s), "", st.subject === s, false, () => { st.subject = s; act.redraw(); }, tip);
  });
  const locked = capacity < TIER_CAPACITY[st.tier];
  const same = !!cur && cur.tier === st.tier && cur.subject === st.subject;
  const label = locked ? `NEEDS CAPACITY ${TIER_CAPACITY[st.tier]}` : same ? "WORKING ON THIS" : cur ? "SWITCH TO THIS" : "BEGIN";
  const tip = locked
    ? "BUY ARCANE CAPACITY IN UPGRADES FIRST"
    : same ? "YOU ARE ALREADY WRITING THIS"
    : cur ? "SWITCH: THE CURRENT ASSIGNMENT'S WORDS ARE LOST"
    : `START ${TIER_NAME[st.tier]} ON ${SUBJECT_NAME(st.subject)}`;
  ui.button("begin", RX - 1, BY + 96, PW + 1, label, !locked && !same, () => act.startAssignment(st.tier, st.subject), tip);
}

function shelfPage(ui: Ui, game: GameDetails | null): void {
  const pc = ui.pc;
  ui.title("SHELF", "EVERY ASSIGNMENT YOU FINISHED");
  const shelf = game?.state.shelf ?? [];
  SUBJECTS.forEach((s, i) => {
    const n = shelf.filter((f) => f.subject === s).length;
    ui.line(`shelf-${s}`, LX, BY + 18 + i * 8, SUBJECT_NAME(s), String(n), `${SUBJECT_NAME(s)}: ${plural(n, "FINISHED ASSIGNMENT")}`);
  });

  pc.small("RECENTLY FINISHED", RX, BY + 5);
  if (shelf.length === 0) {
    ui.para("NOTHING YET. FINISH AN ASSIGNMENT TO FILL THE SHELF.", RX, BY + 15);
    return;
  }
  shelf.slice(-11).reverse().forEach((f, i) => {
    ui.line(`finished-${i}`, RX, BY + 15 + i * 8, TIER_NAME[f.tier].split(" ").pop()!, GRADE_NAME[f.grade],
      `${TIER_NAME[f.tier]} ON ${SUBJECT_NAME(f.subject)}, ${shortDate(f.day)}: +${fmt(f.crowns)} CROWNS`);
  });
}

// ------------------------------------------------------------------------------------ ritual

function ritualPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const rules = game?.ritualRules ?? DEFAULT_RULES;
  const [secs, warn, brk, bonus] = rules;
  ui.title("FOCUS RITUAL", "ONE HOUR OF WRITING WITHOUT LONG BREAKS");
  let y = ui.para(
    `WRITE FOR ${secs / 60} MINUTES WITHOUT STOPPING. AFTER ${warn / 60} MINUTES WITHOUT A WORD THE RUNES ` +
      `FLICKER. AFTER ${brk / 60} MINUTES THE RITUAL BREAKS.`,
    LX,
    BY + 18,
  );
  y = ui.para(`A COMPLETED RITUAL EARNS ${bonus} CROWNS AND COUNTS TOWARD NEW PLACES TO STUDY.`, LX, y + 4);
  ui.para("IT DOES NOT CHANGE YOUR STREAK.", LX, y + 4);

  const done = snap.game.ritualsCompleted;
  const locations = game?.locations ?? [];
  const next = locations.find(([, , need]) => done < need);
  ui.heading("YOUR RITUALS", RX, BY + 4);
  ui.line("ritual-done", RX, BY + 15, "COMPLETED", String(done), `YOU HAVE COMPLETED ${plural(done, "RITUAL")}`);
  ui.line("ritual-bonus", RX, BY + 24, "CROWNS EARNED", fmt(done * bonus), `${fmt(bonus)} CROWNS FOR EACH COMPLETED RITUAL`);
  if (next) ui.line("ritual-next", RX, BY + 33, "NEXT PLACE", `${next[2] - done} MORE`, `${next[1].toUpperCase()} OPENS AFTER ${plural(next[2], "RITUAL")}`);

  const r = snap.game.ritual;
  if (!r) {
    st.confirmAbandon = false;
    ui.button("ritual-start", RX - 1, BY + 96, PW + 1, "BEGIN RITUAL", true, () => act.startRitual(), "START THE ONE-HOUR TIMER NOW");
    return;
  }
  ui.line("ritual-left", RX, BY + 51, "TIME LEFT", formatClock(secondsLeft(r, rules)), "KEEP WRITING UNTIL THE TIMER RUNS OUT");
  ui.line("ritual-words", RX, BY + 60, "WORDS SO FAR", fmt(r.words), "WORDS WRITTEN DURING THIS RITUAL");
  const label = st.confirmAbandon ? "CLICK AGAIN TO ABANDON" : "ABANDON";
  ui.button("ritual-abandon", RX - 1, BY + 96, PW + 1, label, true, () => {
    if (st.confirmAbandon) {
      st.confirmAbandon = false;
      act.abandonRitual();
    } else {
      st.confirmAbandon = true;
      act.redraw();
    }
  }, "END THE RITUAL WITHOUT A REWARD");
}

function placesPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const done = snap.game.ritualsCompleted;
  const locations = game?.locations ?? [];
  const here = snap.game.location;
  if (locations.length && (st.place < 0 || st.place >= locations.length)) {
    st.place = Math.max(0, locations.findIndex(([id]) => id === here));
  }
  ui.title("PLACES", "PLACES TO STUDY, OPENED BY COMPLETED RITUALS");
  locations.forEach(([id, name, need], i) => {
    const open = done >= need;
    ui.row(`place-${id}`, LX, BY + 18 + i * 8, name.toUpperCase(), id === here ? "HERE" : "", st.place === i, !open,
      () => { st.place = i; act.redraw(); },
      open ? `${name.toUpperCase()}: OPEN${id === here ? ", YOU STUDY HERE" : ""}` : `${name.toUpperCase()}: OPENS AFTER ${plural(need, "RITUAL")} (${need - done} MORE)`);
  });
  ui.line("places-done", LX, BY + 18 + locations.length * 8 + 6, "RITUALS DONE", fmt(done), `YOU HAVE COMPLETED ${plural(done, "RITUAL")}`);

  const sel = locations[st.place];
  if (!sel) return;
  const [id, name, need] = sel;
  const open = done >= need;
  let y = ui.para(name.toUpperCase(), RX, BY + 5);
  pc.rect(RX, y, PW - 2, 1);
  y += 4;
  y = ui.para(PLACE_TEXT[id] ?? "", RX, y);
  if (id === "office") y = ui.para("THE PRINCIPAL WORKS HERE. SHE DOES NOT LIKE NOISE.", RX, y + 4);
  if (!open) {
    ui.para(`OPENS AFTER ${plural(need, "COMPLETED RITUAL")}. ${fmt(need - done)} MORE TO GO.`, RX, y + 4);
    ui.button("place-go", RX - 1, BY + 95, PW + 1, "LOCKED", false, () => {}, `COMPLETE ${plural(need - done, "MORE RITUAL")} FIRST`);
  } else if (id === here) {
    ui.button("place-go", RX - 1, BY + 95, PW + 1, "YOU STUDY HERE", false, () => {}, `${name.toUpperCase()} IS SHOWN NOW`);
  } else {
    ui.button("place-go", RX - 1, BY + 95, PW + 1, "STUDY HERE", true, () => act.setLocation(id), `MOVE YOUR DESK TO THE ${name.toUpperCase()}`);
  }
}

const PLACE_TEXT: Record<string, string> = {
  dorm: "YOUR ATTIC ROOM. THE UPGRADES YOU BUY FURNISH IT.",
  library: "TALL SHELVES AND A ROLLING LADDER. QUIET, MOSTLY.",
  alchemy: "SHELVES OF VIALS AND A CAULDRON THAT IS NEVER QUITE COLD.",
  greenhouse: "GLASS WALLS, VINES AND THE SMELL OF WET SOIL.",
  tower: "A BRASS TELESCOPE UNDER THE DOME. BEST AT NIGHT.",
  hall: "HIGH ARCHES, BANNERS AND LONG TABLES.",
  office: "PORTRAITS, A FIREPLACE AND A VERY LARGE DESK.",
};

// ------------------------------------------------------------------------------------- stats

const goalSet = (s: Stats | null) => new Set(s?.goalDays ?? []);

function overviewPage(ui: Ui, snap: Snapshot, s: Stats | null): void {
  const pc = ui.pc;
  ui.title("STATS", "YOUR WRITING AT A GLANCE");
  const today = s?.today ?? snap.today;
  const goal = s?.goal ?? snap.goal;
  const goals = goalSet(s);

  // Streak, big
  pc.small("STREAK", LX, BY + 18);
  const streak = s?.streak ?? 0;
  const w = bigText(pc, String(streak), LX, BY + 25);
  pc.small(streak === 1 ? "DAY" : "DAYS", LX + w + 4, BY + 34);
  ui.tip("streak", LX - 1, BY + 17, w + 24, 24, `${plural(streak, "DAY")} IN A ROW WITH THE GOAL MET`);
  ui.line("best-streak", LX + 60, BY + 34, "BEST", String(s?.bestStreak ?? 0), `LONGEST STREAK EVER: ${plural(s?.bestStreak ?? 0, "DAY")}`, PW - 62);

  // Today against the goal
  ui.line("today", LX, BY + 45, "TODAY", today >= goal ? "GOAL MET" : `${fmt(goal - today)} TO GO`,
    `TODAY: ${fmt(today)} OF ${fmt(goal)} WORDS (${pct(today, goal)})`);
  pc.rect(LX, BY + 53, PW - 2, 4);
  pc.rect(LX + 1, BY + 54, PW - 4, 2, 0);
  pc.rect(LX + 1, BY + 54, Math.round((PW - 4) * Math.min(1, today / Math.max(1, goal))), 2);

  // This week: seven bars, solid when the goal was met; the dotted line is the goal.
  pc.small("THIS WEEK", LX, BY + 62);
  ui.tip("week-label", LX - 1, BY + 61, 40, 7, "THE LAST 7 DAYS. SOLID BARS MET THE GOAL");
  const todayKey = s?.todayKey;
  const keys = todayKey ? Array.from({ length: 7 }, (_, i) => addDays(todayKey, i - 6)) : [];
  const words = keys.map((k) => s?.days[k] ?? 0);
  const top = BY + 70, bottom = BY + 101, maxH = bottom - top;
  const scale = Math.max(goal, ...words, 1);
  const goalY = bottom - Math.round((goal / scale) * maxH);
  for (let x = LX; x < LX + PW - 2; x += 2) pc.px(x, goalY);
  keys.forEach((k, i) => {
    const bx = LX + 2 + i * 14;
    const n = words[i];
    const met = goals.has(k);
    const h = n > 0 ? Math.max(1, Math.round((n / scale) * maxH)) : 0;
    if (h > 0) {
      pc.rect(bx, bottom - h, 10, h);
      if (!met) pc.rect(bx + 1, bottom - h + 1, 8, h - 1, 0), pc.dither(bx + 1, bottom - h + 1, 8, h - 1);
    }
    pc.rect(bx - 1, bottom, 12, 1);
    pc.small(DOW[weekday(k)][0], bx + 5, bottom + 3, "center", 1, i !== keys.length - 1);
    if (ui.hover === `week-${i}`) pc.dither(bx - 1, bottom + 9, 12, 1);
    ui.tip(`week-${i}`, bx - 2, top, 14, maxH + 10, dayTip(k, n, met));
  });
  // The goal line's tip only where no bar is hovered (bars were pushed first, so this is on top: keep it thin)
  ui.tip("goal-line", LX, goalY, PW - 2, 1, `DOTTED LINE: YOUR DAILY GOAL OF ${fmt(goal)} WORDS`);

  // Right page: the numbers
  ui.heading("NUMBERS", RX, BY + 4);
  const best = s?.bestDay;
  const rows: [string, string, string][] = [
    ["THIS WEEK", fmt(s?.week ?? 0), "WORDS IN THE LAST 7 DAYS, TODAY INCLUDED"],
    ["ALL TIME", fmt(s?.total ?? snap.lifetime), "EVERY WORD SINCE YOU STARTED"],
    ["BEST DAY", best ? fmt(best[1]) : "-", best ? `BEST DAY: ${longDate(best[0])}` : "NO WRITING YET"],
    ["DAYS WRITTEN", fmt(s?.daysWritten ?? 0), "DAYS WITH AT LEAST ONE WORD"],
    ["SPEED TODAY", s?.wpmToday ? `${s.wpmToday} WPM` : "-", "WORDS PER MINUTE WHILE WRITING TODAY"],
    ["SPEED OVERALL", s?.wpmAll ? `${s.wpmAll} WPM` : "-", "WORDS PER MINUTE WHILE WRITING, ALL TIME"],
  ];
  rows.forEach(([label, value, tip], i) => ui.line(`num-${i}`, RX, BY + 15 + i * 9, label, value, tip));
  ui.para("SPEED ONLY COUNTS TIME SPENT WRITING. SET THE GOAL IN SETTINGS.", RX, BY + 84);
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
  const goal = s?.goal ?? snap.goal;
  const firstYear = Math.min(now.y, ...Object.keys(days).map((k) => parseKey(k).y));
  const year = st.calYear;

  // Title with the year and arrows
  pc.text("CALENDAR", LX, BY + 5);
  pc.rect(LX, BY + 13, PW, 1);
  const arrow = (id: string, x: number, dir: -1 | 1, enabled: boolean) => {
    pc.small(dir < 0 ? "<" : ">", x, BY + 6);
    if (!enabled) pc.dither(x, BY + 6, 3, 5);
    if (ui.hover === id && enabled) pc.dither(x - 1, BY + 12, 5, 1);
    ui.regions.push({
      id, x: x - 2, y: BY + 4, w: 7, h: 9,
      tip: enabled ? `SHOW ${year + dir}` : dir < 0 ? `NO WRITING BEFORE ${year}` : "THE FUTURE ISN'T WRITTEN YET",
      action: enabled ? () => { st.calYear += dir; act.redraw(); } : undefined,
    });
  };
  arrow("cal-prev", LX + 72, -1, year > firstYear);
  pc.small(String(year), LX + 85, BY + 6, "center");
  ui.tip("cal-year", LX + 76, BY + 4, 18, 9, `${year}: ${plural(Object.entries(days).filter(([k]) => k.startsWith(`${year}-`)).reduce((a, [, n]) => a + n, 0), "WORD")}`);
  arrow("cal-next", LX + 95, 1, year < now.y);

  // Twelve months, 4 across, 3 down. Weeks start on Monday.
  const monthWords = (y: number, m: number) => {
    let sum = 0;
    for (let d = 1; d <= daysInMonth(y, m); d++) sum += days[keyOf(y, m, d)] ?? 0;
    return sum;
  };
  for (let m = 1; m <= 12; m++) {
    const mx = LX + ((m - 1) % 4) * 26;
    const my = BY + 18 + Math.floor((m - 1) / 4) * 29;
    const selected = m === st.calMonth;
    if (selected) pc.rect(mx - 1, my - 1, 21, 7, 1);
    pc.small(MONTHS[m - 1], mx, my, "left", selected ? 0 : 1);
    const select = () => { st.calMonth = m; act.redraw(); };
    ui.regions.push({
      id: `month-${m}`, x: mx - 2, y: my - 2, w: 24, h: 27, action: select,
      tip: `${MONTH_NAMES[m - 1]} ${year}: ${plural(monthWords(year, m), "WORD")}`,
    });
    if (ui.hover === `month-${m}` && !selected) pc.dither(mx - 1, my + 6, 21, 1);
    const firstCol = (weekday(keyOf(year, m, 1)) + 6) % 7;
    for (let d = 1; d <= daysInMonth(year, m); d++) {
      const k = keyOf(year, m, d);
      if (k > todayKey) break;
      const slot = firstCol + d - 1;
      const cx = mx + (slot % 7) * 3;
      const cy = my + 8 + Math.floor(slot / 7) * 3;
      const words = days[k] ?? 0;
      dayCell(pc, cx, cy, words, goal, goals.has(k));
      const id = `day-${k}`;
      if (ui.hover === id) pc.box(cx - 1, cy - 1, 4, 4);
      ui.regions.push({ id, x: cx - 1, y: cy - 1, w: 3, h: 3, action: select, tip: dayTip(k, words, goals.has(k)) });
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

  ui.heading(`${MONTH_NAMES[m - 1]} ${year}`, RX, BY + 4);
  if (keys.length === 0) {
    ui.para("THIS MONTH HASN'T STARTED YET.", RX, BY + 15);
  } else {
    ui.line("cal-words", RX, BY + 15, "WORDS", fmt(total), `WORDS WRITTEN IN ${MONTH_NAMES[m - 1]}`);
    ui.line("cal-written", RX, BY + 24, "DAYS WRITTEN", `${written.length} OF ${keys.length}`, "DAYS WITH AT LEAST ONE WORD");
    ui.line("cal-goal", RX, BY + 33, "GOAL MET", plural(met, "DAY"), `GOAL MET ON ${pct(met, keys.length)} OF THE DAYS`);
    ui.line("cal-best", RX, BY + 42, "BEST DAY", best ? fmt(days[best]) : "-", best ? `BEST DAY: ${longDate(best)}` : "NO WRITING THIS MONTH");
    ui.line("cal-avg", RX, BY + 51, "AVERAGE", written.length ? fmt(Math.round(total / written.length)) : "-", "AVERAGE WORDS ON THE DAYS YOU WROTE");
    const diff = prevTotal ? Math.round(((total - prevTotal) / prevTotal) * 100) : null;
    ui.line("cal-prev-month", RX, BY + 60, `VS ${MONTHS[pm - 1]}`, diff === null ? "-" : `${diff >= 0 ? "+" : ""}${diff}%`,
      `${MONTH_NAMES[pm - 1]} ${py}: ${plural(prevTotal, "WORD")}`);
  }
  ui.para("HOVER A DAY FOR DETAILS.", RX, BY + 80);

  // Legend
  const legend: [string, number, boolean, string][] = [
    ["GOAL", goal, true, "SOLID: GOAL MET"],
    ["HALF", goal / 2, false, "THREE DOTS: AT LEAST HALF THE GOAL"],
    ["SOME", 1, false, "TWO DOTS: SOME WORDS"],
    ["NONE", 0, false, "ONE DOT: NOTHING WRITTEN"],
  ];
  legend.forEach(([label, words, isMet, tip], i) => {
    const x = RX + i * 25;
    dayCell(pc, x, BY + 99, words, goal, isMet);
    pc.small(label, x + 4, BY + 98);
    if (ui.hover === `legend-${i}`) pc.dither(x, BY + 104, 22, 1);
    ui.tip(`legend-${i}`, x - 1, BY + 96, 24, 9, tip);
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
  ui.title("STREAKS", "DAYS IN A ROW WITH THE DAILY GOAL MET");
  const streak = s?.streak ?? 0;
  pc.small("CURRENT", LX, BY + 18);
  const w = bigText(pc, String(streak), LX, BY + 25);
  pc.small(streak === 1 ? "DAY" : "DAYS", LX + w + 4, BY + 34);
  ui.tip("streak-now", LX - 1, BY + 17, w + 24, 24, `${plural(streak, "DAY")} IN A ROW. MEET TODAY'S GOAL TO ADD ONE`);
  ui.line("streak-best", LX + 60, BY + 34, "BEST", String(s?.bestStreak ?? 0), `LONGEST STREAK EVER: ${plural(s?.bestStreak ?? 0, "DAY")}`, PW - 62);

  pc.small("LONGEST STREAKS", LX, BY + 47);
  pc.rect(LX, BY + 53, PW - 2, 1);
  const todayKey = s?.todayKey ?? "";
  const runs = streakRuns(s?.goalDays ?? []);
  const top = [...runs].sort((a, b) => b.len - a.len || (a.end < b.end ? 1 : -1)).slice(0, 6);
  if (top.length === 0) ui.para("NONE YET. MEET YOUR DAILY GOAL TO START ONE.", LX, BY + 57);
  top.forEach((r, i) => {
    const running = !!todayKey && (r.end === todayKey || r.end === addDays(todayKey, -1));
    const span = r.len === 1 ? shortDate(r.start) : `${shortDate(r.start)} - ${shortDate(r.end)}`;
    ui.line(`run-${i}`, LX, BY + 57 + i * 8, span, plural(r.len, "DAY"),
      `${longDate(r.start)} TO ${longDate(r.end)}${running ? ", STILL GOING" : ""}`);
  });

  // Right page: how often the goal is met on each weekday (since the first day you wrote)
  ui.heading("GOAL BY WEEKDAY", RX, BY + 4, "HOW OFTEN YOU MEET THE GOAL ON EACH DAY OF THE WEEK");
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
    const y = BY + 15 + i * 9;
    const rate = seen[d] ? hit[d] / seen[d] : 0;
    pc.small(DOW[d], RX, y);
    pc.rect(RX + 16, y, 60, 5);
    pc.rect(RX + 17, y + 1, 58, 3, 0);
    pc.rect(RX + 17, y + 1, Math.round(58 * rate), 3);
    pc.small(seen[d] ? `${Math.round(rate * 100)}%` : "-", RX + PW - 2, y, "right");
    if (ui.hover === `wd-${d}`) pc.dither(RX, y + 6, PW - 2, 1);
    ui.tip(`wd-${d}`, RX - 1, y - 1, PW, 8, `${DOW_LONG[d]}: GOAL MET ${hit[d]} OF ${seen[d]} TIMES`);
  });
  const allSeen = seen.reduce((a, b) => a + b, 0), allHit = hit.reduce((a, b) => a + b, 0);
  ui.line("goal-days", RX, BY + 82, "GOAL DAYS", fmt(goals.size), "DAYS THE GOAL WAS MET, EVER");
  ui.line("goal-rate", RX, BY + 91, "GOAL RATE", allSeen ? pct(allHit, allSeen) : "-", "SHARE OF DAYS WITH THE GOAL MET SINCE YOU STARTED");
}

// One row per keyboard row: [x offset, [scan code, width]...]. ISO layout, main block only.
const span = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const KEY = 13, GAP = 1;
const keyRow = (codes: number[]) => codes.map((c): [number, number] => [c, KEY]);
const KEY_ROWS: [number, [number, number][]][] = [
  [0, [...keyRow([0x29, ...span(0x02, 0x0d)]), [0x0e, 27]]],
  [0, [[0x0f, 20], ...keyRow(span(0x10, 0x1b)), [0x1c, 20]]],
  [24, keyRow([...span(0x1e, 0x28), 0x2b])],
  [17, keyRow([0x56, ...span(0x2c, 0x35)])],
  [56, [[0x39, 97]]],
];
const SHORT_LABEL: Record<string, string> = { BACKSPACE: "<", TAB: "TAB", ENTER: "ENT", SPACE: "SPACE" };

function keysPage(ui: Ui, s: Stats | null): void {
  const pc = ui.pc;
  const keys = s?.keys ?? [];
  const byCode = new Map(keys.map((k) => [k.code, k]));
  const total = keys.reduce((a, k) => a + k.count, 0);
  const max = Math.max(1, ...keys.map((k) => k.count));

  pc.text("KEYS", LX, BY + 5);
  pc.rect(LX, BY + 13, 2 * PW + 8, 1);
  pc.small(`${fmt(total)} PRESSES`, LX + 2 * PW + 8, BY + 6, "right");
  ui.tip("keys-total", LX + 2 * PW - 50, BY + 4, 58, 8, "EVERY COUNTED KEY PRESS. SHORTCUTS AND HELD KEYS DON'T COUNT");

  // The keyboard crosses the spine: blank the paper behind it.
  const x0 = LX + 1, y0 = BY + 19;
  pc.rect(x0 - 2, y0 - 2, 213, 4 * (KEY + GAP) + 13, 0);
  const drawn = new Set<number>();
  KEY_ROWS.forEach(([off, row], j) => {
    let x = x0 + off;
    const y = y0 + j * (KEY + GAP);
    for (const [code, w] of row) {
      const k = byCode.get(code);
      const count = k?.count ?? 0;
      const label = k?.label ?? "";
      const h = j === 4 ? 9 : KEY;
      drawn.add(code);
      const level = count === 0 ? 0 : count >= max * 0.5 ? 3 : count >= max * 0.2 ? 2 : 1;
      pc.box(x, y, w, h);
      if (level === 3) pc.rect(x + 1, y + 1, w - 2, h - 2);
      else if (level === 2) pc.dither(x + 1, y + 1, w - 2, h - 2);
      else if (level === 1) for (let a = 2; a < w - 1; a += 3) for (let b = 2; b < h - 1; b += 3) pc.px(x + a, y + b);
      // Label on a clear patch so it stays readable over the shading
      const text = SHORT_LABEL[label] ?? ([...label].length === 1 && hasGlyph(label, "small") ? label : "");
      if (text) {
        const tw = textWidth(text, "small");
        const tx = x + Math.floor((w - tw) / 2), ty = y + Math.floor((h - 5) / 2);
        if (level > 0) pc.rect(tx - 1, ty - 1, tw + 2, 7, level === 3 ? 1 : 0);
        pc.small(text, tx, ty, "left", level === 3 ? 0 : 1);
      }
      const id = `key-${code}`;
      if (ui.hover === id) pc.invert(x, y, w, h);
      const name = label || "THIS KEY";
      ui.tip(id, x, y, w, h, count ? `${name}: ${plural(count, "PRESS", "PRESSES")}, ${pct(count, total)}` : `${name}: NOT PRESSED YET`);
      x += w + GAP;
    }
  });

  // Below: the most used key and everything not on the drawn keyboard
  const top = [...keys].sort((a, b) => b.count - a.count)[0];
  const others = keys.filter((k) => !drawn.has(k.code) && k.count > 0).sort((a, b) => b.count - a.count);
  const otherTotal = others.reduce((a, k) => a + k.count, 0);
  const y1 = BY + 92;
  if (top && top.count) {
    const shown = hasGlyph(top.label, "small") || top.label.length > 1 ? top.label : "?";
    ui.line("keys-top", LX, y1, "MOST USED", `${shown} ${pct(top.count, total)}`, `${top.label}: ${plural(top.count, "PRESS", "PRESSES")}`);
  }
  ui.line("keys-other", RX, y1, "OTHER KEYS", fmt(otherTotal),
    others.length ? `MOST USED: ${others.slice(0, 4).map((k) => `${k.label} ${fmt(k.count)}`).join(", ")}` : "ARROWS, DELETE AND OTHER KEYS NOT DRAWN ABOVE");
  pc.small("ONLY TOTALS ARE KEPT.", LX, BY + 101);
  ui.tip("keys-privacy", LX - 1, BY + 100, 90, 7, "ONLY A TOTAL PER KEY IS SAVED, NEVER WHAT YOU TYPE OR IN WHICH ORDER");
  pc.small("HOVER A KEY FOR DETAILS.", RX, BY + 101);
}

// ---------------------------------------------------------------------------------- upgrades

function upgradesPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const levels = snap.game.upgrades;
  ui.title("UPGRADES", "SPEND CROWNS ON BETTER TOOLS. EACH ONE ALSO FURNISHES THE ROOM");
  UPGRADES.forEach((u, i) => {
    ui.row(`upgrade-${u}`, LX, BY + 18 + i * 8, UPGRADE_INFO[u].short, `LV ${levels[u]}`, st.upgrade === u, false,
      () => { st.upgrade = u; act.redraw(); }, `${UPGRADE_INFO[u].name}: LEVEL ${levels[u]} OF ${UPGRADE_INFO[u].max}`);
  });
  pc.small("YOU HAVE", LX, BY + 80);
  pc.crown(LX, BY + 88);
  pc.text(fmt(snap.game.crowns), LX + 8, BY + 87);
  ui.tip("have-crowns", LX - 1, BY + 79, PW, 18, `${fmt(snap.game.crowns)} CROWNS, EARNED BY WRITING`);

  const u = st.upgrade;
  const info = UPGRADE_INFO[u];
  const level = levels[u];
  let y = ui.para(info.name, RX, BY + 5);
  pc.rect(RX, y, PW - 2, 1);
  y = ui.para(info.text, RX, y + 4);
  y += 3;
  if (u === "quill") {
    ui.line("quill-now", RX, y, "NOW", `${crownsPerWord(level).toFixed(3)} / WORD`, "CROWNS PER WORD AT THIS LEVEL");
    if (level < info.max) ui.line("quill-next", RX, y + 8, "NEXT", crownsPerWord(level + 1).toFixed(3), "CROWNS PER WORD AFTER THE NEXT LEVEL");
  } else if (u === "insight") {
    ui.line("insight-level", RX, y, "LEVEL", `${level} OF ${info.max}`, "HIGHER INSIGHT MAKES BETTER GRADES MORE LIKELY");
  } else {
    const next = TIERS.find((t) => TIER_CAPACITY[t] === level + 1);
    ui.line("capacity-level", RX, y, "LEVEL", `${level} OF ${info.max}`, "EACH LEVEL OPENS A BIGGER ASSIGNMENT");
    if (next) ui.para(`NEXT: ${TIER_NAME[next]}`, RX, y + 8);
  }

  const idx = UPGRADES.indexOf(u);
  const cost = game?.upgradeCosts[idx] ?? null;
  if (cost === null) {
    ui.button("buy", RX - 1, BY + 95, PW + 1, "MAX LEVEL", false, () => {}, `${info.name} IS FULLY UPGRADED`);
  } else {
    pc.small("COST", RX, BY + 84);
    pc.crown(RX + 20, BY + 83);
    pc.small(fmt(cost), RX + 27, BY + 84);
    const can = snap.game.crowns >= cost;
    ui.button("buy", RX - 1, BY + 95, PW + 1, can ? "BUY" : "NOT ENOUGH CROWNS", can, () => act.buyUpgrade(u),
      can ? `BUY LEVEL ${level + 1} FOR ${fmt(cost)} CROWNS` : `${fmt(cost - snap.game.crowns)} MORE CROWNS NEEDED`);
  }
}

function charactersPage(ui: Ui, st: BookState, snap: Snapshot, game: GameDetails | null, act: BookActions): void {
  const pc = ui.pc;
  const unlocked = game?.unlockedCharacters ?? ["apprentice"];
  const atDesk = snap.game.character;
  ui.title("CHARACTERS", "STUDENTS WHO CAN JOIN YOU");
  CHARACTERS.forEach((c, i) => {
    const open = unlocked.includes(c.id);
    ui.row(`char-${c.id}`, LX, BY + 18 + i * 8, c.short, c.id === atDesk ? "AT DESK" : "", st.character === i, !open,
      () => { st.character = i; act.redraw(); },
      open ? `${c.name}: UNLOCKED` : `${c.name}: ${MASTERY_FOR_CHARACTER} ESSAYS OR BIGGER IN ${SUBJECT_NAME(c.subject!)}`);
  });

  const c = CHARACTERS[st.character];
  let y = ui.para(c.name, RX, BY + 5);
  pc.rect(RX, y, PW - 2, 1);
  y += 4;
  if (c.id === atDesk) {
    ui.button("char-use", RX - 1, BY + 95, PW + 1, "AT THE DESK", false, () => {}, `${c.short} IS WRITING WITH YOU NOW`);
  } else if (unlocked.includes(c.id)) {
    ui.button("char-use", RX - 1, BY + 95, PW + 1, "SIT AT THE DESK", true, () => act.setCharacter(c.id), `LET ${c.short} WRITE WITH YOU`);
  }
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
  ui.tip("mastery", RX - 1, y + 2, 40, 9, `${plural(mastery, "ESSAY")} OR BIGGER FINISHED IN ${SUBJECT_NAME(c.subject)}`);
  pc.small(unlocked.includes(c.id) ? "UNLOCKED" : "LOCKED", RX, y + 14);
}

// ---------------------------------------------------------------------------------- settings

function settingsPage(ui: Ui, s: Settings, act: BookActions): void {
  const pc = ui.pc;
  ui.title("SETTINGS");

  pc.small("DAILY GOAL", LX, BY + 19);
  let x = LX;
  x += ui.chip("goal-down", x, BY + 27, "-", () => act.updateSettings({ dailyGoal: Math.max(50, s.dailyGoal - 100) }), "100 WORDS LESS");
  const vx = x;
  x += pc.small(fmt(s.dailyGoal), x + 1, BY + 27) + 4;
  ui.tip("goal-value", vx, BY + 25, x - vx - 2, 9, `DAILY GOAL: ${fmt(s.dailyGoal)} WORDS. PAST DAYS KEEP THEIR RESULT`);
  ui.chip("goal-up", x, BY + 27, "+", () => act.updateSettings({ dailyGoal: s.dailyGoal + 100 }), "100 WORDS MORE");

  pc.small("FULLSCREEN APPS", LX, BY + 39);
  ui.chip("fullscreen", LX, BY + 47, s.fullscreenAutoHide ? "HIDE AND PAUSE" : "KEEP SHOWING", () =>
    act.updateSettings({ fullscreenAutoHide: !s.fullscreenAutoHide }),
    s.fullscreenAutoHide ? "GAMES AND VIDEOS HIDE THE APP AND PAUSE COUNTING" : "THE APP STAYS VISIBLE OVER FULLSCREEN APPS");

  pc.small("COUNTING", LX, BY + 59);
  ui.chip("paused", LX, BY + 67, s.paused ? "PAUSED" : "ON", () => act.updateSettings({ paused: !s.paused }),
    s.paused ? "CLICK TO COUNT WORDS AGAIN" : "CLICK TO STOP COUNTING FOR NOW");

  pc.small("START WITH WINDOWS", LX, BY + 79);
  ui.chip("autostart", LX, BY + 87, s.startWithWindows ? "ON" : "OFF", () => act.updateSettings({ startWithWindows: !s.startWithWindows }),
    s.startWithWindows ? "OPENS WHEN YOU SIGN IN TO WINDOWS. CLICK TO TURN OFF" : "CLICK TO OPEN AUTOMATICALLY WHEN YOU SIGN IN");

  ui.heading("NEW DAY", RX, BY + 4);
  ui.line("rollover", RX, BY + 15, "STARTS AT", `${pad(s.dayRolloverHour)}:00`, "WRITING BEFORE THIS HOUR COUNTS FOR THE DAY BEFORE");
  ui.para("CTRL+ALT+W SWITCHES BETWEEN FULL, SMALL AND TRAY.", RX, BY + 30);
  ui.para("DOUBLE-CLICK SMALL MODE TO COME BACK HERE.", RX, BY + 52);
}

function themePage(ui: Ui, s: Settings, act: BookActions): void {
  const pc = ui.pc;
  ui.title("THEME");
  pc.small("COLOURS", LX, BY + 19);
  const themes: Settings["theme"][] = ["light", "dark", "auto"];
  const themeTip: Record<Settings["theme"], string> = {
    light: "LIGHT: INK ON PARCHMENT. CLICK TO CHANGE",
    dark: "DARK: PARCHMENT ON INK. CLICK TO CHANGE",
    auto: "AUTO: FADES BETWEEN LIGHT AND DARK BY TIME. CLICK TO CHANGE",
  };
  ui.chip("theme", LX, BY + 27, s.theme.toUpperCase(), () =>
    act.updateSettings({ theme: themes[(themes.indexOf(s.theme) + 1) % themes.length] }), themeTip[s.theme]);
  ui.para("LIGHT, DARK, OR AUTO: FADING BETWEEN THEM BY THE TIME OF DAY.", LX, BY + 40);

  pc.small("RANK AURA", LX, BY + 65);
  ui.chip("rank-aura", LX, BY + 73, s.rankAura ? "ON" : "OFF", () => act.updateSettings({ rankAura: !s.rankAura }),
    s.rankAura ? "A SIGIL UNDER THE STUDENT SHOWS YOUR RANK. CLICK TO HIDE" : "CLICK TO SHOW YOUR RANK'S SIGIL UNDER THE STUDENT");

  pc.small("AUTOMATIC THEME", RX, BY + 5);
  if (s.theme !== "auto") {
    ui.para("SET THEME TO AUTO TO FADE BETWEEN LIGHT AND DARK BY TIME.", RX, BY + 15);
    return;
  }
  const shift = (t: string, mins: number) => {
    const [h, m] = t.split(":").map(Number);
    const v = (((h * 60 + m + mins) % 1440) + 1440) % 1440;
    return `${pad(Math.floor(v / 60))}:${pad(v % 60)}`;
  };
  const timeRow = (label: string, key: "darkFrom" | "lightFrom", y: number, what: string) => {
    pc.small(label, RX, y);
    let tx = RX;
    tx += ui.chip(`${key}-down`, tx, y + 8, "-", () => act.updateSettings({ [key]: shift(s[key], -30) }), "30 MINUTES EARLIER");
    const vx = tx;
    tx += pc.small(s[key], tx + 1, y + 8) + 4;
    ui.tip(`${key}-value`, vx, y + 6, tx - vx - 2, 9, `STARTS FADING TO ${what} AT ${s[key]}`);
    ui.chip(`${key}-up`, tx, y + 8, "+", () => act.updateSettings({ [key]: shift(s[key], 30) }), "30 MINUTES LATER");
  };
  timeRow("DARK FROM", "darkFrom", BY + 15, "DARK");
  timeRow("LIGHT FROM", "lightFrom", BY + 34, "LIGHT");
}
