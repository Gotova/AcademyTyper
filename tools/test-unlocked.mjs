// Runs a debug build of the app on a throwaway copy of your save with every character and
// location unlocked, next to the installed app. Your real save is only read, never written.
//
//   npm run test:unlocked
//
// Each run starts from a fresh copy of the real save. Words typed while it runs are counted by
// both apps (each in its own save), so nothing is lost from your real progress.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";

const real = path.join(process.env.APPDATA, "AcademyTyper", "save.json");
const dir = path.join(os.tmpdir(), "AcademyTyper-test");
const save = fs.existsSync(real) ? JSON.parse(fs.readFileSync(real, "utf8").replace(/^﻿/, "")) : null;
if (!save?.progress && !save?.game) throw new Error(`no save found at ${real}: start the app once first`);

// Characters: five finished Essays in their subject (see MASTERY_FOR_CHARACTER in game.rs).
const SUBJECTS = ["sorcery", "conjuration", "evocation", "alchemy", "transmutation"];
const MASTERY_TIERS = ["essay", "spellTreatise", "spellbook", "grimoire", "magnumOpus"];
const today = new Date().toISOString().slice(0, 10);
const essay = (subject) => ({ tier: "essay", subject, grade: "good", crowns: 0, day: today });
const missing = (shelf) => SUBJECTS.flatMap((subject) => {
  const have = shelf.filter((f) => f.subject === subject && MASTERY_TIERS.includes(f.tier)).length;
  return Array.from({ length: Math.max(0, 5 - have) }, () => essay(subject));
});
if (save.progress) {
  // Save version 2: the shelf is keyed by assignment id, rituals are counted per device.
  const p = save.progress;
  p.shelf ??= {};
  missing(Object.values(p.shelf)).forEach((f, i) => (p.shelf[String(9_000_000_000 + i)] = f));
  p.devices ??= {};
  const mine = (p.devices[save.device] ??= {});
  // Locations: the last one needs 200 completed rituals.
  mine.rituals = Math.max(mine.rituals ?? 0, 200);
} else {
  const g = save.game;
  g.shelf ??= [];
  g.shelf.push(...missing(g.shelf));
  g.ritualsCompleted = Math.max(g.ritualsCompleted ?? 0, 200);
}

fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
fs.writeFileSync(path.join(dir, "save.json"), JSON.stringify(save, null, 2));
console.log(`Test save with everything unlocked: ${dir}`);

spawn("npm.cmd run tauri dev", {
  stdio: "inherit",
  shell: true,
  env: { ...process.env, ACADEMYTYPER_DATA_DIR: dir },
}).on("exit", (code) => process.exit(code ?? 0));
