// The things the pictures are built from. The light comes from the left.
const { random } = require("./canvas.js");
const P = require("./palette.js");

const rnd = random(1996);
const noise = (() => { const r = random(7), t = Array.from({ length: 512 }, r); return x => { const i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return t[i & 511] * (1 - s) + t[(i + 1) & 511] * s; }; })();
const hills = (seed, size, high) => x => (noise(x / size + seed) * 0.7 + noise(x / size * 2.7 + seed * 3) * 0.3) * high;

// Two-way noise on an `n` by `n` grid that repeats every `size` pixels.
function lattice(n, size) {
  const t = Array.from({ length: n * n }, rnd), at = (i, j) => t[(j % n + n) % n * n + (i % n + n) % n], ease = f => f * f * (3 - 2 * f);
  return (x, y) => {
    const u = x * n / size, v = y * n / size, i = Math.floor(u), j = Math.floor(v), f = ease(u - i), g = ease(v - j);
    return (at(i, j) * (1 - f) + at(i + 1, j) * f) * (1 - g) + (at(i, j + 1) * (1 - f) + at(i + 1, j + 1) * f) * g;
  };
}
// Heavy broken cloud over a pale gap at `low`, as behind the castle in the original's county panel
// [V: site/shots/campaign.png].
function clouds(c, h, low) {
  const [a, b, d, e] = [10, 23, 48, 96].map(n => lattice(n, 640));
  const thick = (x, y) => { const u = x + (b(y * 3, x) - 0.5) * 40, v = y * 2.3; return a(u, v) * 0.42 + b(u, v) * 0.3 + d(u, v) * 0.18 + e(u, v) * 0.1; };
  for (let y = -c.top; y < h; y++) for (let x = 0; x < c.w; x++) {
    const t = Math.max(0, Math.min(1, y / low)), lit = (thick(x, y + 3) - thick(x, y - 3)) * 1.1;
    c.shade(x, y, 0.22 + t ** 1.5 * 0.66 + (thick(x, y) - 0.5) * (1.5 - t * 0.5) + lit + (rnd() - 0.5) * 0.05, P.sky);
  }
}
// A hard black shadow to the right, as the original's figures have [V: site/shots/campaign.png].
function shadow(c, x, y, w, h) { for (let j = 0; j < h; j++) c.rect(x + j * 2, y - j, w, 1, P.shade); }
// The original's pennant: one colour, darker at the pole [V: site/shots/campaign.png]. The caller draws the pole.
function pennant(c, x, y, w = 14, h = 9, ramp = P.red, wave = () => 0) {
  for (let i = 0; i < w; i++) { const u = i / (w - 1), top = u * u * h * 0.72 + wave(i), low = h - 1 - Math.sin(u * 3.1) * 0.8 + wave(i); for (let j = Math.round(top); j <= low; j++) c.shade(x + 1 + i, y + j, 0.3 + u * 0.75, ramp); }
}

// Fills below `top(x)`, lighter on slopes that face the light and darker with depth.
function land(c, top, ramp, { fall = 60, base = 0.75, tuft = 0.03 } = {}) {
  for (let x = 0; x < c.w; x++) {
    const y0 = Math.round(top(x)), slope = (top(x - 3) - top(x + 3)) / 6;
    for (let y = y0; y < c.h; y++) {
      const v = base + slope * 0.5 - (y - y0) / fall + (noise(x / 3.2 + y * 37.7) - 0.5) * 0.62 + (rnd() - 0.5) * 0.3;
      c.shade(x, y, y === y0 ? v + 0.25 : v, ramp);
      if (rnd() < tuft) { c.shade(x, y, v + 0.35, ramp); c.shade(x + 1, y, v - 0.3, ramp); }
    }
  }
}

const mottle = Array.from({ length: 97 }, rnd);
const course = (i, j) => {
  const r = Math.floor(j / 4), brick = Math.floor((i + (r & 1) * 4) / 8);
  return (j % 4 === 3 ? -0.13 : 0) + ((i + (r & 1) * 4) % 8 === 7 ? -0.11 : 0) + (mottle[(r * 13 + brick * 7) % mottle.length] - 0.5) * 0.16;
};
const round = u => 0.98 - Math.abs(u - 0.27) * (u < 0.27 ? 0.9 : 1.12);

function wall(c, x, y, w, h, light = () => 0.66) {
  c.rect(x, y, w, h, (i, j) => { c.shade(x + i, y + j, light(i, j) + course(i, j), P.rock); return null; });
}
function battlement(c, x, y, w, light) {
  wall(c, x, y, w, 5, light);
  for (let i = 0; i < w; i++) { c.shade(x + i, y + 5, light(i, 0) - 0.45, P.rock); c.shade(x + i, y, light(i, 0) + 0.2, P.rock); }
  for (let i = 0; i + 4 <= w; i += 7) wall(c, x + i, y - 5, 4, 5, (a, b) => light(i + a, 0) + (b === 0 ? 0.25 : a === 3 ? -0.2 : 0));
}
function slit(c, x, y, h = 6) { c.rect(x, y, 2, h, P.rock[0]); c.rect(x + 2, y, 1, h, P.rock[5]); c.rect(x - 1, y + h, 4, 1, P.rock[5]); }

function tower(c, x, y, w, h, { slits = [] } = {}) {
  wall(c, x, y, w, h, i => round((i + 0.5) / w));
  for (const [i, j] of slits) slit(c, x + i, y + j);
  const bx = x - 2, bw = w + 4;
  battlement(c, bx, y - 4, bw, i => round((i + 0.5) / bw));
}

// A crown of overlapping leaf balls, back to front.
function crown(c, cx, cy, r, ramp = P.leaf, balls = 14) {
  const list = Array.from({ length: balls }, () => { const a = rnd() * 6.283, d = Math.sqrt(rnd()) * r * 0.68; return [cx + Math.cos(a) * d * 1.15, cy + Math.sin(a) * d * 0.8, r * (0.32 + rnd() * 0.2)]; });
  list.sort((a, b) => a[1] - b[1]);
  for (const [bx, by, br] of list) for (let y = -br; y <= br; y++) for (let x = -br; x <= br; x++) {
    const d = (x * x + y * y) / (br * br);
    if (d > 1 || (d > 0.72 && rnd() < 0.35)) continue;
    const whole = ((bx + x - cx) * -0.5 + (by + y - cy) * -0.8) / r, own = (x * -0.55 + y * -0.8) / br;
    c.shade(bx + x, by + y, 0.42 + whole * 0.3 + own * 0.34, ramp);
  }
}
function tree(c, x, y, r, ramp) {
  for (let i = -r; i < r * 1.7; i++) for (let j = -1; j < 2; j++) if (Math.abs(j) < 1 || rnd() < 0.5) c.set(x + i, y + j, P.near[1]);
  const w = Math.max(2, Math.round(r / 4));
  c.rect(x - w / 2, y - r, w, r, i => P.wood[i === 0 ? 3 : 1]);
  crown(c, x, y - r * 1.5, r, ramp);
}
function pine(c, x, y, h) {
  c.rect(x, y - 3, 2, 3, P.wood[1]);
  for (let j = 0; j < h; j++) {
    const half = (j / h) * h * 0.26 * (0.7 + (j % 6) / 10);
    for (let i = -half; i <= half; i++) c.shade(x + i, y - 3 - h + j, 0.62 - i / (half + 1) * 0.4 - (j % 6 === 0 ? 0.35 : 0) + (rnd() - 0.5) * 0.3, P.pine);
  }
}

// A long cottage under a round thatch, its dark stone end toward the viewer. It climbs to the right.
function cottage(c, x, y, len, h) {
  shadow(c, x + 6, y, len, 5);
  for (let i = 0; i < len; i++) for (let j = 0; j < h; j++) {
    const u = j / (h - 1), py = y - h + j - Math.round(i * 0.4);
    c.shade(x + 4 + i, py, j > h - 3 ? 0.05 : 0.98 - Math.abs(u - 0.3) * 1.15 - (i % 7 === 6 ? 0.2 : 0) + (rnd() - 0.5) * 0.25, P.thatch);
  }
  for (let j = 0; j < h + 1; j++) { const w = Math.sin((j + 1) / (h + 1) * 2.4) * 4.6; for (let i = -w; i < w; i++) c.set(x + 4 + i, y - h + j, Math.abs(i) > w - 1.2 ? P.thatch[1] : P.rock[j < h * 0.45 ? 2 : 0]); }
}
function chapel(c, x, y) {
  shadow(c, x + 8, y, 16, 7);
  for (let j = 0; j < 13; j++) c.rect(x + 7 + j * 0.45, y - 22 + j, 12, 1, i => i > 10 ? P.ink : P.rock[j % 3 === 2 ? 1 : 2]);
  for (let j = 0; j < 12; j++) for (let i = -j * 0.62; i <= j * 0.62; i++) c.set(x + 7 + i, y - 22 + j, Math.abs(i) > j * 0.62 - 1 ? P.rock[6] : P.rock[4]);
  c.rect(x, y - 10, 15, 10, i => P.rock[i % 3 === 2 ? 3 : 5]); c.rect(x + 15, y - 10, 9, 9, P.rock[1]);
  c.rect(x + 6, y - 6, 3, 6, P.ink); c.rect(x + 7, y - 28, 1, 6, P.rock[6]); c.rect(x + 6, y - 26, 3, 1, P.rock[6]);
}

// A field of the original's map: a diamond in a dark hedge.
function diamond(c, cx, cy, hw, paint) {
  for (let y = -hw / 2; y <= hw / 2; y++) for (let x = -hw; x <= hw; x++) {
    const d = Math.abs(x) / hw + Math.abs(y) * 2 / hw;
    if (d <= 1) d > 0.93 ? c.set(cx + x, cy + y, P.pasture[0]) : paint(cx + x, cy + y);
  }
}
const pasture = c => (x, y) => c.shade(x, y, 0.55 + (rnd() - 0.5) * 0.5, P.pasture);
const grain = c => (x, y) => c.shade(x, y, ((x + y * 2) % 6 + 6) % 6 < 3 ? 0.75 + (rnd() - 0.5) * 0.4 : 0.25, P.wheat);
const fallow = c => (x, y) => { const t = rnd(); c.set(x, y, t < 0.02 ? P.red[3] : t < 0.05 ? P.bone : t < 0.45 ? P.mid[2] : t < 0.75 ? P.mid[3] : P.soil[2]); };
// Bare trodden earth under a village, inside a fence of stakes.
function plot(c, cx, cy, hw) {
  for (let y = -hw * 0.45; y <= hw * 0.45; y++) for (let x = -hw; x <= hw; x++) {
    const d = Math.abs(x) / hw + Math.abs(y) / (hw * 0.45);
    if (d < 1 + (rnd() - 0.5) * 0.08) c.shade(cx + x, cy + y, 0.55 + (noise(x / 5 + y * 9.3) - 0.5) * 0.5 - (rnd() < 0.08 ? 0.3 : 0), P.road);
  }
  for (let i = 0; i <= hw; i += 4) for (const s of [-1, 1]) c.rect(cx + s * i, cy - hw * 0.45 + i * 0.45 - 3, 1, 4, P.road[0]);
}

module.exports = { lattice, clouds, shadow, pennant, rnd, noise, hills, land, wall, battlement, slit, tower, crown, tree, pine, cottage, chapel, diamond, pasture, grain, fallow, plot };
