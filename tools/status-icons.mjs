// Writes the status screens' pictures (crates/desk-render/src/status_icons.rs) from PNGs: dark pixels
// become ink, everything else stays see-through. The sources are PixelLab drafts chosen on
// 2026-12-08 (art/status-icons) and the rune circle of the update window.
//
//   node tools/status-icons.mjs

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const root = path.join(import.meta.dirname, "..");
const ICONS = [
  ["LAPTOP", "art/status-icons/laptop.png", "A laptop with a USB cable: plug the display into a PC."],
  ["USB_STICK", "art/status-icons/usb-stick.png", "A USB stick: open the display's drive and run Setup."],
  ["OWL", "art/status-icons/owl.png", "An owl carrying a letter: joining the Wi-Fi."],
  ["RUNE", "public/sprites/ui/rune.png", "The rune circle (as in the app's update window): updating."],
];

/** Decodes an 8-bit PNG (greyscale, RGB, palette or RGBA, not interlaced) to RGBA rows. */
function decode(file) {
  const buf = fs.readFileSync(file);
  let pos = 8, width = 0, height = 0, type = 0, depth = 0, palette = null, trns = null;
  const idat = [];
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos), kind = buf.toString("ascii", pos + 4, pos + 8), data = buf.subarray(pos + 8, pos + 8 + len);
    if (kind === "IHDR") [width, height, depth, type] = [data.readUInt32BE(0), data.readUInt32BE(4), data[8], data[9]];
    else if (kind === "PLTE") palette = data;
    else if (kind === "tRNS") trns = data;
    else if (kind === "IDAT") idat.push(data);
    pos += 12 + len;
  }
  if (depth !== 8) throw new Error(`${file}: only 8-bit PNGs`);
  const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[type];
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const out = [];
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const a = i >= channels ? line[i - channels] : 0, b = prev[i], c = i >= channels ? prev[i - channels] : 0;
      const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const pred = [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
      line[i] = (line[i] + pred) & 255;
    }
    const row = [];
    for (let x = 0; x < width; x++) {
      const o = x * channels;
      if (type === 6) row.push([line[o], line[o + 1], line[o + 2], line[o + 3]]);
      else if (type === 2) row.push([line[o], line[o + 1], line[o + 2], 255]);
      else if (type === 4) row.push([line[o], line[o], line[o], line[o + 1]]);
      else if (type === 0) row.push([line[o], line[o], line[o], 255]);
      else row.push([palette[line[o] * 3], palette[line[o] * 3 + 1], palette[line[o] * 3 + 2], trns && line[o] < trns.length ? trns[line[o]] : 255]);
    }
    out.push(row);
    prev = line;
  }
  return out;
}

/** Rows of "#" (dark) and "." (anything else), cropped to the drawn part. */
function pattern(rows) {
  const ink = rows.map((r) => r.map(([R, G, B, A]) => A >= 128 && R * 0.3 + G * 0.59 + B * 0.11 < 100));
  const ys = ink.map((r, y) => (r.some(Boolean) ? y : -1)).filter((y) => y >= 0);
  const xs = ink.flatMap((r) => r.map((v, x) => (v ? x : -1))).filter((x) => x >= 0);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  return ink.slice(y0, y1 + 1).map((r) => r.slice(x0, x1 + 1).map((v) => (v ? "#" : ".")).join(""));
}

let rs = `//! The status screens' pictures, written by tools/status-icons.mjs from PNGs (do not edit by hand).

use crate::icons::Icon;
`;
for (const [name, file, about] of ICONS) {
  const rows = pattern(decode(path.join(root, file)));
  rs += `\n/// ${about} ${rows[0].length} x ${rows.length}.\npub const ${name}: Icon = &[\n${rows.map((r) => `    "${r}",`).join("\n")}\n];\n`;
}
const target = path.join(root, "crates/desk-render/src/status_icons.rs");
fs.writeFileSync(target, rs);
console.log(`wrote ${target}`);
