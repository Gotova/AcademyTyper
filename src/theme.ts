import type { Settings } from "./api";

/** Minutes the automatic theme takes to fade between light and dark. */
const FADE_MINUTES = 20;

function minutes(hhmm: string): number {
  const [h, m] = hhmm.split(":").map(Number);
  return ((h || 0) * 60 + (m || 0)) % 1440;
}

/** 0 = light, 1 = dark. In automatic mode it ramps over FADE_MINUTES after each switch time. */
export function darkness(s: Settings, now = new Date()): number {
  if (s.theme === "light") return 0;
  if (s.theme === "dark") return 1;
  const t = now.getHours() * 60 + now.getMinutes() + now.getSeconds() / 60;
  const sinceDark = (t - minutes(s.darkFrom) + 1440) % 1440;
  const sinceLight = (t - minutes(s.lightFrom) + 1440) % 1440;
  return sinceDark < sinceLight
    ? Math.min(1, sinceDark / FADE_MINUTES)
    : 1 - Math.min(1, sinceLight / FADE_MINUTES);
}

/** True while the automatic theme is mid-fade (worth redrawing every few seconds). */
export function themeChanging(s: Settings, now = new Date()): boolean {
  const d = darkness(s, now);
  return d > 0 && d < 1;
}
