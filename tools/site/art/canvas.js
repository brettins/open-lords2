// An indexed-colour picture and its PNG. The site's art is drawn by the scripts in this folder
// at build time.
const zlib = require("zlib");

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map(v => (v + 0.5) / 16);
const crcTable = Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
const crc = b => { let c = 0xffffffff; for (const v of b) c = crcTable[(c ^ v) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
const chunk = (type, data) => {
  const body = Buffer.concat([Buffer.from(type), data]), out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length); body.copy(out, 4); out.writeUInt32BE(crc(body), body.length + 4);
  return out;
};

// The same numbers on every machine, so two builds of one commit draw the same picture.
function random(seed) {
  return () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
}

class Canvas {
  // `top` rows lie above y = 0.
  constructor(w, h, top = 0) { this.w = w; this.h = h; this.top = top; this.px = new Array(w * h).fill(null); }
  set(x, y, c) { x = Math.round(x); y = Math.round(y) + this.top; if (c && x >= 0 && y >= 0 && x < this.w && y < this.h) this.px[y * this.w + x] = c; }
  rect(x, y, w, h, c) { for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) this.set(x + i, y + j, typeof c === "function" ? c(i, j) : c); }
  // `v` from 0 (first colour) to 1 (last), mixed between neighbours by ordered dither.
  shade(x, y, v, ramp) {
    const f = Math.max(0, Math.min(0.9999, v)) * (ramp.length - 1), i = Math.floor(f);
    this.set(x, y, ramp[f - i > BAYER[(Math.round(y) & 3) * 4 + (Math.round(x) & 3)] ? i + 1 : i]);
  }
  poly(points, paint) {
    const ys = points.map(p => p[1]);
    for (let y = Math.floor(Math.min(...ys)); y <= Math.max(...ys); y++) {
      const cuts = [];
      points.forEach(([x1, y1], i) => { const [x2, y2] = points[(i + 1) % points.length]; if ((y1 <= y) !== (y2 <= y)) cuts.push(x1 + (y - y1) / (y2 - y1) * (x2 - x1)); });
      cuts.sort((a, b) => a - b);
      for (let k = 0; k + 1 < cuts.length; k += 2) for (let x = Math.ceil(cuts[k]); x < cuts[k + 1]; x++) paint(x, y);
    }
  }
  // Rows of letters; `key` gives each letter its colour, and any other letter is clear.
  sprite(x, y, rows, key, flip) {
    rows.forEach((r, j) => [...r].forEach((ch, i) => this.set(x + (flip ? r.length - 1 - i : i), y + j, key[ch])));
  }
  png() {
    const colours = [null, ...new Set(this.px.filter(Boolean))], index = new Map(colours.map((c, i) => [c, i]));
    if (colours.length > 256) throw new Error(`${colours.length} colours do not fit one palette`);
    const raw = Buffer.alloc((this.w + 1) * this.h);
    this.px.forEach((c, i) => { raw[Math.floor(i / this.w) * (this.w + 1) + 1 + i % this.w] = index.get(c); });
    const head = Buffer.alloc(13); head.writeUInt32BE(this.w); head.writeUInt32BE(this.h, 4); head[8] = 8; head[9] = 3;
    return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", head),
      chunk("PLTE", Buffer.from(colours.map(c => (c || "#000000").slice(1)).join(""), "hex")), chunk("tRNS", Buffer.from([0])),
      chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
  }
}
module.exports = { Canvas, random };
