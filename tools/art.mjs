// Hand-drawn art workflow (see ART_CHECKLIST.md).
//
//   npm run art:templates   makes an Aseprite file for every game sprite in art/hand/, with the
//                           current placeholder as a faint reference layer. Never overwrites a
//                           file that's already there.
//   npm run art:export      flattens every art/hand/<category>/<name>.aseprite into the game's
//                           public/sprites/<category>/<name>.png (frames side by side). Files with
//                           nothing drawn yet are skipped, so the placeholder stays.
//   npm run art:export -- inkwell globe    exports only those.

import fs from "node:fs";
import path from "node:path";
import { LAYER_EDITABLE, LAYER_REFERENCE, LAYER_VISIBLE, frameOf, image, readAseprite, readPng, writeAseprite, writePng } from "./aseprite.mjs";

const HAND = "art/hand";
const SPRITES = "public/sprites";
const INK = [0x33, 0x28, 0x5a];
const PARCHMENT = [0xee, 0xe0, 0xc2];
/** How strongly the placeholder shows through (0-255). Change per file in Aseprite: Layer > Properties. */
const GHOST_OPACITY = 80;

/** Every sprite the game loads. size = frame size; null = any size (furniture). ms = frame duration. */
const ASSETS = [];
const add = (category, name, size, frames = 1, ms = 100) => ASSETS.push({ category, name, size, frames, ms });

for (const n of ["inkwell", "parchment", "plant", "hourglass", "candelabra", "lantern", "shelf_short", "owl", "shelf_tall", "starchart", "portrait", "rug", "globe", "lectern", "cauldron", "crystalball"])
  add("furniture", n, null);
for (const c of ["apprentice", "aster", "lilian", "oliv", "bela", "aman"]) {
  add("characters", `${c}_idle`, [96, 64]);
  add("characters", `${c}_typing`, [96, 64], 8, 125);
  add("characters", `${c}_sleeping`, [96, 64], 1, 700);
}
add("characters", "principal_read", [56, 56], 9, 260);
add("characters", "principal_glare", [56, 56]);
add("characters", "principal_stand", [56, 56]);
add("characters", "principal_walk", [56, 56], 8, 125);
add("characters", "principal_tap", [56, 56], 4, 260);
for (const r of ["dorm", "library", "alchemy", "greenhouse", "tower", "hall", "office"]) add("locations", r, [256, 144]);

const handPath = (a) => path.join(HAND, a.category, `${a.name}.aseprite`);
const spritePath = (category, name) => path.join(SPRITES, category, `${name}.png`);

function templates() {
  let made = 0, kept = 0;
  for (const a of ASSETS) {
    const out = handPath(a);
    if (fs.existsSync(out)) { kept++; continue; }
    const src = spritePath(a.category, a.name);
    const strip = fs.existsSync(src) ? readPng(fs.readFileSync(src)) : null;
    const [w, h] = a.size ?? (strip ? [strip.w, strip.h] : [16, 16]);
    const frames = strip ? Math.max(1, Math.floor(strip.w / w)) : a.frames;
    const ghost = Array.from({ length: frames }, (_, i) => (strip ? frameOf(strip, w, i) : null));
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, writeAseprite({
      w, h, durations: Array(frames).fill(a.ms), palette: [INK, PARCHMENT], grid: 16,
      layers: [
        { name: "placeholder", flags: LAYER_VISIBLE | LAYER_EDITABLE | LAYER_REFERENCE, opacity: GHOST_OPACITY, cels: ghost },
        { name: "art", flags: LAYER_VISIBLE | LAYER_EDITABLE, opacity: 255, cels: [] },
      ],
    }));
    made++;
  }
  console.log(`Made ${made} template(s) in ${HAND}/` + (kept ? `, left ${kept} existing file(s) alone.` : "."));
}

function exportArt(only) {
  const files = fs.existsSync(HAND)
    ? fs.readdirSync(HAND, { recursive: true }).filter((f) => f.endsWith(".aseprite") || f.endsWith(".ase"))
    : [];
  let done = 0;
  for (const rel of files) {
    const category = path.dirname(rel), name = path.basename(rel).replace(/\.ase(prite)?$/, "");
    if (only.length && !only.includes(name)) continue;
    const doc = readAseprite(fs.readFileSync(path.join(HAND, rel)));
    const label = `${category}/${name}`;
    if (doc.frames.every((f) => !f.data.some((v, i) => i % 4 === 3 && v))) {
      if (only.length) console.log(`  ${label}: nothing drawn yet, skipped`);
      continue;
    }
    const known = ASSETS.find((a) => a.category === category && a.name === name);
    if (known?.size && (known.size[0] !== doc.w || known.size[1] !== doc.h))
      console.log(`  ! ${label}: canvas is ${doc.w}x${doc.h}, the game expects ${known.size.join("x")}`);
    if (!known) console.log(`  ! ${label}: the game doesn't load this file yet`);
    for (const warning of doc.warnings) console.log(`  ! ${label}: ${warning}`);
    if (category === "locations") {
      const clear = doc.frames[0].data.filter((v, i) => i % 4 === 3 && v < 128).length;
      if (clear > doc.w * doc.h * 0.2)
        console.log(`  ! ${label}: ${Math.round((clear / (doc.w * doc.h)) * 100)}% of the room is transparent. The game shows the sky through every` +
          ` transparent pixel, so fill walls, floor and ceiling with parchment and leave only the window glass clear.`);
    }
    const strip = image(doc.w * doc.frames.length, doc.h);
    doc.frames.forEach((f, i) => {
      for (let y = 0; y < doc.h; y++) strip.data.set(f.data.subarray(y * doc.w * 4, (y + 1) * doc.w * 4), (y * strip.w + i * doc.w) * 4);
    });
    fs.mkdirSync(path.join(SPRITES, category), { recursive: true });
    fs.writeFileSync(spritePath(category, name), writePng(strip));
    console.log(`  ${label}: ${doc.frames.length} frame(s) -> ${spritePath(category, name)}`);
    done++;
  }
  console.log(done ? `Exported ${done} sprite(s).` : "Nothing to export yet: draw on the \"art\" layer first.");
}

const [cmd, ...rest] = process.argv.slice(2);
if (cmd === "templates") templates();
else if (cmd === "export") exportArt(rest);
else console.log("usage: node tools/art.mjs templates | export [names...]");
