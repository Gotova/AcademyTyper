// The principal: an NPC who only lives in the principal's office. She reads in the
// high-backed chair beside her desk (part of the office background), now and then gets up
// and paces the room, and sometimes glares at the student when they
// type. All her sprites are drawn facing right and mirrored when she faces left (the
// student's desk is on the left).

import type { Sprite } from "./sprites";

export interface PrincipalArt {
  /** Seated (no chair: she sits in the office's own), reading; frame 0 still, the rest a page-turn loop. */
  read?: Sprite;
  /** Seated, book lowered, glaring. */
  glare?: Sprite;
  stand?: Sprite;
  walk?: Sprite;
  /** Standing, arms crossed, tapping a foot. */
  tap?: Sprite;
}

type Act = "read" | "glareSeated" | "rise" | "stand" | "walk" | "tap" | "sit";

export interface Principal {
  act: Act;
  /** Left edge of her sprite (scene pixels). */
  x: number;
  target: number;
  /** Faces left (towards the student). */
  left: boolean;
  /** When the current act ends (performance.now() ms). */
  until: number;
  /** What to do after a glare or a short stop. */
  resume: Act;
  /** Next chance to notice typing, and when the current page-turn started. */
  nextRoll: number;
  pageAt: number;
  /** Reading time left when a glare interrupted it. */
  readLeft: number;
}

/**
 * Left edge of her 56 px sprite when she sits in the office chair (right of the big desk),
 * how far she paces, and where she stands when she gets up (in front of the desk's end).
 */
const CHAIR_X = 212;
const WALK_MIN = 92;
const WALK_MAX = 178;
const BESIDE_CHAIR = 186;
const SPEED = 14; // px per second
const PAGE_FRAME_MS = 260;

const rand = (a: number, b: number) => a + Math.random() * (b - a);

export function newPrincipal(now: number): Principal {
  return {
    act: "read", x: CHAIR_X, target: CHAIR_X, left: true, until: now + rand(15_000, 40_000),
    resume: "read", nextRoll: now + 4_000, pageAt: now + rand(4_000, 9_000), readLeft: 0,
  };
}

/** Advances her behaviour to `now`. `typing` is true while the student is writing. */
export function updatePrincipal(p: Principal, now: number, typing: boolean): void {
  // Typing she can hear: now and then she looks up and glares.
  const calm = p.act === "read" || p.act === "stand" || p.act === "walk";
  if (typing && calm && now >= p.nextRoll) {
    p.nextRoll = now + rand(12_000, 25_000);
    if (Math.random() < 0.4) {
      p.resume = p.act;
      if (p.act === "read") {
        p.readLeft = Math.max(0, p.until - now);
        p.act = "glareSeated";
        p.until = now + 3_500;
      } else {
        p.act = "tap";
        p.left = true;
        p.until = now + 3_200;
      }
      return;
    }
  }

  if (p.act === "walk") {
    const step = (SPEED * Math.min(now - p.pageAt, 1000)) / 1000;
    p.pageAt = now; // reused as "last walk update"
    if (Math.abs(p.target - p.x) <= step) {
      p.x = p.target;
      if (p.target === BESIDE_CHAIR) {
        p.act = "sit";
        p.until = now + 600;
      } else {
        p.act = "stand";
        p.until = now + rand(2_000, 5_000);
      }
    } else {
      p.x += Math.sign(p.target - p.x) * step;
    }
    return;
  }

  if (now < p.until) return;
  switch (p.act) {
    case "read":
      p.act = "rise";
      p.until = now + 900;
      break;
    case "glareSeated":
      p.act = "read";
      p.until = now + Math.max(4_000, p.readLeft);
      p.pageAt = now + rand(3_000, 8_000);
      break;
    case "rise":
      p.act = "stand";
      p.x = BESIDE_CHAIR;
      p.left = false;
      p.until = now + 1_200;
      break;
    case "stand":
      walkTo(p, now, Math.random() < 0.55 ? Math.round(rand(WALK_MIN, WALK_MAX)) : BESIDE_CHAIR);
      break;
    case "tap":
      if (p.resume === "walk") walkTo(p, now, p.target);
      else {
        p.act = "stand";
        p.until = now + 1_500;
      }
      break;
    case "sit":
      p.act = "read";
      p.x = CHAIR_X;
      p.left = true;
      p.until = now + rand(25_000, 70_000);
      p.pageAt = now + rand(4_000, 9_000);
      break;
  }
}

function walkTo(p: Principal, now: number, target: number): void {
  if (Math.abs(target - p.x) < 4) target = p.x < (WALK_MIN + WALK_MAX) / 2 ? WALK_MAX : WALK_MIN;
  p.act = "walk";
  p.target = target;
  p.left = target < p.x;
  p.pageAt = now;
}

const readFrame = (p: Principal, art: PrincipalArt, now: number): number => {
  const frames = art.read?.frames ?? 1;
  if (frames < 2 || now < p.pageAt) return 0;
  const f = Math.floor((now - p.pageAt) / PAGE_FRAME_MS);
  if (f < frames) return f;
  p.pageAt = now + rand(6_000, 14_000);
  return 0;
};

/** Draws her (and her chair) standing on `floorY`. */
export function drawPrincipal(
  p: Principal, art: PrincipalArt, now: number, ox: number, floorY: number,
  halo: (s: Sprite, frame: number, x: number, y: number, flip: boolean) => void,
): void {
  const at = (s: Sprite, frame: number, x: number, flip: boolean) => halo(s, frame, ox + Math.round(x), floorY - s.h + 1, flip);
  const seated = p.act === "read" || p.act === "glareSeated" || p.act === "rise" || p.act === "sit";
  if (seated) {
    const s = p.act === "glareSeated" ? art.glare ?? art.read : art.read;
    if (s) at(s, p.act === "read" ? readFrame(p, art, now) : 0, CHAIR_X, true);
    return;
  }
  const s = p.act === "walk" ? art.walk : p.act === "tap" ? art.tap ?? art.stand : art.stand;
  if (!s) return;
  const frame = p.act === "walk" ? Math.floor(now / 125) : p.act === "tap" ? Math.floor(now / 260) : 0;
  at(s, frame, p.x, p.left);
}

/** Sitting in her chair (behind the desk, which then hides her legs). */
export const principalSeated = (p: Principal) =>
  p.act === "read" || p.act === "glareSeated" || p.act === "rise" || p.act === "sit";

/** How soon she looks different again (ms), so the window only redraws when needed. */
export function principalDelay(p: Principal, now: number): number {
  if (p.act === "walk") return 125;
  if (p.act === "tap") return 130;
  if (p.act === "read" && now >= p.pageAt) return PAGE_FRAME_MS;
  const nextPage = p.act === "read" ? p.pageAt - now : Infinity;
  return Math.max(16, Math.min(p.until - now, nextPage));
}

export function principalTip(p: Principal): string {
  switch (p.act) {
    case "glareSeated":
    case "tap": return "THE PRINCIPAL. SHE HEARD YOUR TYPING";
    case "walk": return "THE PRINCIPAL, PACING THE OFFICE";
    case "read": return "THE PRINCIPAL, READING. DON'T DISTURB HER";
    default: return "THE PRINCIPAL";
  }
}

/** Her hover box for the current pose (scene pixels, relative to the scene). */
export function principalBounds(p: Principal, art: PrincipalArt, floorY: number): { x: number; y: number; w: number; h: number } | null {
  const seated = p.act === "read" || p.act === "glareSeated" || p.act === "rise" || p.act === "sit";
  const s = seated ? art.read : art.stand;
  if (!s) return null;
  return { x: Math.round(seated ? CHAIR_X : p.x) + 8, y: floorY - s.h + 4, w: s.w - 16, h: s.h - 4 };
}
