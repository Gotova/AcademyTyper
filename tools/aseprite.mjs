// Minimal readers and writers for PNG (8-bit RGBA) and Aseprite files, with no dependencies.
// Aseprite format: https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md

import zlib from "node:zlib";

/** An RGBA image: 4 bytes per pixel, rows top to bottom. */
export const image = (w, h) => ({ w, h, data: new Uint8Array(w * h * 4) });

// ------------------------------------------------------------------------------------------ PNG

export function readPng(buf) {
  if (buf.readUInt32BE(0) !== 0x89504e47) throw new Error("not a PNG");
  let pos = 8, w = 0, h = 0, depth = 0, type = 0, interlace = 0, palette = null, trns = null;
  const idat = [];
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos), kind = buf.toString("ascii", pos + 4, pos + 8), body = buf.subarray(pos + 8, pos + 8 + len);
    if (kind === "IHDR") [w, h, depth, type, interlace] = [body.readUInt32BE(0), body.readUInt32BE(4), body[8], body[9], body[12]];
    else if (kind === "PLTE") palette = body;
    else if (kind === "tRNS") trns = body;
    else if (kind === "IDAT") idat.push(body);
    else if (kind === "IEND") break;
    pos += 12 + len;
  }
  const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[type];
  if (depth !== 8 || interlace || !channels) throw new Error(`unsupported PNG (depth ${depth}, type ${type}, interlace ${interlace})`);
  const raw = zlib.inflateSync(Buffer.concat(idat)), stride = w * channels, rows = new Uint8Array(stride * h);
  for (let y = 0; y < h; y++) {
    const filter = raw[y * (stride + 1)], src = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x++) {
      const a = x >= channels ? rows[y * stride + x - channels] : 0, b = y ? rows[(y - 1) * stride + x] : 0;
      const c = x >= channels && y ? rows[(y - 1) * stride + x - channels] : 0;
      const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const pred = [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
      rows[y * stride + x] = (src[x] + pred) & 255;
    }
  }
  const img = image(w, h);
  for (let i = 0; i < w * h; i++) {
    const s = rows.subarray(i * channels, i * channels + channels), d = i * 4;
    if (type === 6) img.data.set(s, d);
    else if (type === 2) img.data.set([s[0], s[1], s[2], 255], d);
    else if (type === 0) img.data.set([s[0], s[0], s[0], 255], d);
    else if (type === 4) img.data.set([s[0], s[0], s[0], s[1]], d);
    else img.data.set([palette[s[0] * 3], palette[s[0] * 3 + 1], palette[s[0] * 3 + 2], trns && s[0] < trns.length ? trns[s[0]] : 255], d);
  }
  return img;
}

export function writePng(img) {
  const chunk = (kind, body) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(body.length, 0);
    head.write(kind, 4, "ascii");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(zlib.crc32(Buffer.concat([head.subarray(4), body])), 0);
    return Buffer.concat([head, body, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(img.w, 0);
  ihdr.writeUInt32BE(img.h, 4);
  ihdr.set([8, 6, 0, 0, 0], 8);
  const raw = Buffer.alloc((img.w * 4 + 1) * img.h);
  for (let y = 0; y < img.h; y++) raw.set(img.data.subarray(y * img.w * 4, (y + 1) * img.w * 4), y * (img.w * 4 + 1) + 1);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** Cuts frame `i` out of a horizontal strip whose frames are `w` wide. */
export function frameOf(strip, w, i) {
  const out = image(w, strip.h);
  for (let y = 0; y < strip.h; y++) out.data.set(strip.data.subarray((y * strip.w + i * w) * 4, (y * strip.w + (i + 1) * w) * 4), y * w * 4);
  return out;
}

// -------------------------------------------------------------------------------- Aseprite out

export const LAYER_VISIBLE = 1, LAYER_EDITABLE = 2, LAYER_REFERENCE = 64;

class Bytes {
  parts = [];
  u8(v) { this.parts.push(Buffer.from([v & 255])); return this; }
  u16(v) { const b = Buffer.alloc(2); b.writeUInt16LE(v); this.parts.push(b); return this; }
  i16(v) { const b = Buffer.alloc(2); b.writeInt16LE(v); this.parts.push(b); return this; }
  u32(v) { const b = Buffer.alloc(4); b.writeUInt32LE(v); this.parts.push(b); return this; }
  zero(n) { this.parts.push(Buffer.alloc(n)); return this; }
  str(s) { const b = Buffer.from(s, "utf8"); return this.u16(b.length).raw(b); }
  raw(b) { this.parts.push(Buffer.from(b)); return this; }
  get buf() { return Buffer.concat(this.parts); }
}

const chunk = (type, body) => new Bytes().u32(body.length + 6).u16(type).raw(body).buf;

/** The box around an image's pixels that aren't fully transparent, or null if it's empty. */
function bounds(img) {
  let x0 = img.w, y0 = img.h, x1 = -1, y1 = -1;
  for (let y = 0; y < img.h; y++)
    for (let x = 0; x < img.w; x++)
      if (img.data[(y * img.w + x) * 4 + 3]) [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
  return x1 < 0 ? null : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}

/**
 * Writes an RGBA .aseprite file.
 * doc = { w, h, durations: [ms per frame], palette: [[r,g,b]], grid,
 *         layers: [{ name, flags, opacity, cels: [image | null per frame] }] }  (bottom layer first)
 */
export function writeAseprite(doc) {
  const frames = doc.durations.map((duration, f) => {
    const chunks = [];
    if (f === 0) {
      const pal = new Bytes().u32(doc.palette.length).u32(0).u32(doc.palette.length - 1).zero(8);
      for (const [r, g, b] of doc.palette) pal.u16(0).u8(r).u8(g).u8(b).u8(255);
      chunks.push(chunk(0x2019, pal.buf));
      for (const l of doc.layers)
        chunks.push(chunk(0x2004, new Bytes().u16(l.flags).u16(0).u16(0).u16(0).u16(0).u16(0).u8(l.opacity).zero(3).str(l.name).buf));
    }
    doc.layers.forEach((l, li) => {
      const img = l.cels[f];
      const box = img && bounds(img);
      if (!box) return;
      const crop = image(box.w, box.h);
      for (let y = 0; y < box.h; y++)
        crop.data.set(img.data.subarray(((box.y + y) * img.w + box.x) * 4, ((box.y + y) * img.w + box.x + box.w) * 4), y * box.w * 4);
      const cel = new Bytes().u16(li).i16(box.x).i16(box.y).u8(255).u16(2).i16(0).zero(5).u16(box.w).u16(box.h).raw(zlib.deflateSync(crop.data));
      chunks.push(chunk(0x2005, cel.buf));
    });
    const body = Buffer.concat(chunks);
    return Buffer.concat([new Bytes().u32(body.length + 16).u16(0xf1fa).u16(Math.min(chunks.length, 0xffff)).u16(duration).zero(2).u32(chunks.length).buf, body]);
  });
  const all = Buffer.concat(frames);
  const header = new Bytes()
    .u32(128 + all.length).u16(0xa5e0).u16(frames.length).u16(doc.w).u16(doc.h).u16(32)
    .u32(1) // layer opacity is valid
    .u16(100).u32(0).u32(0).u8(0).zero(3).u16(doc.palette.length).u8(1).u8(1)
    .i16(0).i16(0).u16(doc.grid ?? 16).u16(doc.grid ?? 16).zero(84).buf;
  return Buffer.concat([header, all]);
}

// --------------------------------------------------------------------------------- Aseprite in

/**
 * Reads an .aseprite file and flattens every frame the way Aseprite exports it: visible layers
 * only (a hidden group hides its children), reference layers left out.
 * Returns { w, h, frames: [image], durations: [ms], warnings: [string] }.
 */
export function readAseprite(buf) {
  if (buf.readUInt16LE(4) !== 0xa5e0) throw new Error("not an Aseprite file");
  const nFrames = buf.readUInt16LE(6), w = buf.readUInt16LE(8), h = buf.readUInt16LE(10), depth = buf.readUInt16LE(12);
  const opacityValid = buf.readUInt32LE(14) & 1, transparentIndex = buf[28];
  const warnings = new Set(), layers = [], palette = [], durations = [], celsByFrame = [];
  let pos = 128;
  for (let f = 0; f < nFrames; f++) {
    const frameEnd = pos + buf.readUInt32LE(pos);
    durations.push(buf.readUInt16LE(pos + 8));
    const old = buf.readUInt16LE(pos + 6), n = buf.readUInt32LE(pos + 12) || old;
    const cels = [];
    pos += 16;
    for (let c = 0; c < n; c++) {
      const size = buf.readUInt32LE(pos), type = buf.readUInt16LE(pos + 4), d = pos + 6;
      if (type === 0x2004) {
        const nameLen = buf.readUInt16LE(d + 16);
        layers.push({
          flags: buf.readUInt16LE(d), type: buf.readUInt16LE(d + 2), level: buf.readUInt16LE(d + 4),
          blend: buf.readUInt16LE(d + 10), opacity: opacityValid ? buf[d + 12] : 255,
          name: buf.toString("utf8", d + 18, d + 18 + nameLen),
        });
      } else if (type === 0x2019) {
        const first = buf.readUInt32LE(d + 4), last = buf.readUInt32LE(d + 8);
        let p = d + 20;
        for (let i = first; i <= last; i++) {
          const hasName = buf.readUInt16LE(p) & 1;
          palette[i] = [buf[p + 2], buf[p + 3], buf[p + 4], buf[p + 5]];
          p += 6 + (hasName ? 2 + buf.readUInt16LE(p + 6) : 0);
        }
      } else if (type === 0x0004 && !palette.length) {
        let p = d + 2, index = 0;
        for (let packets = buf.readUInt16LE(d); packets--; ) {
          index += buf[p];
          const count = buf[p + 1] || 256;
          p += 2;
          for (let i = 0; i < count; i++, p += 3) palette[index++] = [buf[p], buf[p + 1], buf[p + 2], 255];
        }
      } else if (type === 0x2005) {
        const cel = { layer: buf.readUInt16LE(d), x: buf.readInt16LE(d + 2), y: buf.readInt16LE(d + 4), opacity: buf[d + 6], kind: buf.readUInt16LE(d + 7), z: buf.readInt16LE(d + 9) };
        const p = d + 16;
        if (cel.kind === 1) cel.link = buf.readUInt16LE(p);
        else if (cel.kind === 0 || cel.kind === 2) {
          cel.w = buf.readUInt16LE(p);
          cel.h = buf.readUInt16LE(p + 2);
          cel.pixels = cel.kind === 2 ? zlib.inflateSync(buf.subarray(p + 4, pos + size)) : buf.subarray(p + 4, pos + size);
        } else warnings.add("tilemap layers are not exported");
        cels.push(cel);
      }
      pos += size;
    }
    celsByFrame.push(cels);
    pos = frameEnd;
  }

  // Which layers show up in an export.
  const shown = [], parents = [];
  layers.forEach((l, i) => {
    parents.length = l.level;
    const visible = (l.flags & LAYER_VISIBLE) && !(l.flags & LAYER_REFERENCE) && parents.every(Boolean);
    shown[i] = visible && l.type === 0;
    parents[l.level] = visible;
    if (shown[i] && l.blend !== 0) warnings.add(`layer "${l.name}" uses a blend mode; exported as Normal`);
  });

  const rgba = (px, i) => {
    if (depth === 32) return [px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]];
    if (depth === 16) return [px[i * 2], px[i * 2], px[i * 2], px[i * 2 + 1]];
    const idx = px[i];
    return idx === transparentIndex ? [0, 0, 0, 0] : palette[idx] ?? [0, 0, 0, 0];
  };
  const frames = celsByFrame.map((cels) => {
    const out = image(w, h);
    const order = cels.filter((c) => shown[c.layer]).sort((a, b) => a.layer + a.z - (b.layer + b.z) || a.z - b.z);
    for (let cel of order) {
      const opacity = (cel.opacity / 255) * (layers[cel.layer].opacity / 255);
      if (cel.kind === 1) cel = celsByFrame[cel.link].find((c) => c.layer === cel.layer); // linked cels share position and pixels
      if (!cel?.pixels) continue;
      for (let y = 0; y < cel.h; y++)
        for (let x = 0; x < cel.w; x++) {
          const tx = cel.x + x, ty = cel.y + y;
          if (tx < 0 || ty < 0 || tx >= w || ty >= h) continue;
          const [r, g, b, a0] = rgba(cel.pixels, y * cel.w + x), a = (a0 / 255) * opacity;
          if (!a) continue;
          const o = (ty * w + tx) * 4, da = out.data[o + 3] / 255, na = a + da * (1 - a);
          for (const [k, v] of [[0, r], [1, g], [2, b]]) out.data[o + k] = Math.round((v * a + out.data[o + k] * da * (1 - a)) / na);
          out.data[o + 3] = Math.round(na * 255);
        }
    }
    return out;
  });
  return { w, h, frames, durations, warnings: [...warnings] };
}
