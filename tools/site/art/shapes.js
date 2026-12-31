// The things the pictures are built from. The light comes from the left.
const { random } = require("./canvas.js");
const P = require("./palette.js");

const rnd = random(1996);
const noise = (() => { const r = random(7), t = Array.from({ length: 512 }, r); return x => { const i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return t[i & 511] * (1 - s) + t[(i + 1) & 511] * s; }; })();
const hills = (seed, size, high) => x => (noise(x / size + seed) * 0.7 + noise(x / size * 2.7 + seed * 3) * 0.3) * high;

const haze = (x, y) => (noise(x / 80 + y / 9) - 0.5) * 0.07;
// A picture ends in the page's own ground colour, `ground` in parts.js.
function verge(c) {
  for (let x = 0; x < c.w; x++) for (let y = c.h - 6; y < c.h; y++) if (y - c.h + 7 > rnd() * 6) c.set(x, y, P.near[1]);
}

// Fills below `top(x)`, lighter on slopes that face the light and darker with depth.
function land(c, top, ramp, { fall = 60, base = 0.75, tuft = 0.03 } = {}) {
  for (let x = 0; x < c.w; x++) {
    const y0 = Math.round(top(x)), slope = (top(x - 3) - top(x + 3)) / 6;
    for (let y = y0; y < c.h; y++) {
      const v = base + slope * 0.5 - (y - y0) / fall + (noise(x / 7 + y * 37.7) - 0.5) * 0.24;
      c.shade(x, y, y === y0 ? v + 0.25 : v, ramp);
      if (rnd() < tuft) { c.shade(x, y, v + 0.35, ramp); c.shade(x + 1, y, v - 0.3, ramp); }
    }
  }
}

const grain = Array.from({ length: 97 }, rnd);
const course = (i, j) => {
  const r = Math.floor(j / 4), brick = Math.floor((i + (r & 1) * 4) / 8);
  return (j % 4 === 3 ? -0.13 : 0) + ((i + (r & 1) * 4) % 8 === 7 ? -0.11 : 0) + (grain[(r * 13 + brick * 7) % grain.length] - 0.5) * 0.16;
};
const round = u => 0.98 - Math.abs(u - 0.27) * (u < 0.27 ? 0.9 : 1.12);

function wall(c, x, y, w, h, light = () => 0.66) {
  c.rect(x, y, w, h, (i, j) => { c.shade(x + i, y + j, light(i, j) + course(i, j), P.stone); return null; });
}
function battlement(c, x, y, w, light) {
  wall(c, x, y, w, 5, light);
  for (let i = 0; i < w; i++) { c.shade(x + i, y + 5, light(i, 0) - 0.45, P.stone); c.shade(x + i, y, light(i, 0) + 0.2, P.stone); }
  for (let i = 0; i + 4 <= w; i += 7) wall(c, x + i, y - 5, 4, 5, (a, b) => light(i + a, 0) + (b === 0 ? 0.25 : a === 3 ? -0.2 : 0));
}
function slit(c, x, y, h = 6) { c.rect(x, y, 2, h, P.stone[0]); c.rect(x + 2, y, 1, h, P.stone[5]); c.rect(x - 1, y + h, 4, 1, P.stone[5]); }

function tower(c, x, y, w, h, { roof = 0, slits = [] } = {}) {
  wall(c, x, y, w, h, i => round((i + 0.5) / w));
  for (const [i, j] of slits) slit(c, x + i, y + j);
  const bx = x - 2, bw = w + 4;
  battlement(c, bx, y - 4, bw, i => round((i + 0.5) / bw));
  if (!roof) return;
  const rw = w + 2;
  for (let j = 0; j < roof; j++) {
    const half = Math.pow((j + 1) / roof, 1.15) * rw / 2, cx = x + w / 2, ry = y - 8 - roof + j;
    for (let i = Math.floor(cx - half); i < cx + half; i++) {
      const u = (i - cx + half) / (2 * half);
      c.shade(i, ry, round(u) - (j % 4 === 3 ? 0.2 : 0) - ((i + (j >> 2) * 2) % 4 === 0 ? 0.08 : 0), P.slate);
    }
  }
  c.rect(x + w / 2, y - 12 - roof, 1, 5, P.gold);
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

function house(c, x, y, w, h, roof, ramp) {
  c.rect(x + 2, y, w + 6, 2, P.near[1]);
  c.rect(x, y - h, w, h, i => P.plaster[i > w - 5 ? 0 : i % 9 === 0 ? 1 : 2]);
  for (const i of [0, Math.floor(w / 2), w - 1]) c.rect(x + i, y - h, 1, h, P.wood[1]);
  c.rect(x, y - Math.ceil(h / 2), w, 1, P.wood[1]);
  c.rect(x + 3, y - h + 2, 3, 3, P.ink); c.rect(x + w - 7, y - 6, 4, 6, P.wood[0]);
  for (let j = 0; j < roof; j++) for (let i = -2 + Math.floor((roof - j) * 0.6); i < w + 2 - Math.floor((roof - j) * 0.6); i++)
    c.shade(x + i, y - h - roof + j + 1, 0.85 - i / w * 0.5 - (j % 3 === 2 ? 0.25 : 0) + (rnd() - 0.5) * 0.2, ramp);
  c.rect(x - 2, y - h + 1, w + 4, 1, P.wood[0]);
}

function field(c, points, ramp, lean, step) {
  c.poly(points, (x, y) => {
    const f = ((x + y * lean) % step + step) % step / step;
    c.shade(x, y, 0.95 - f * 0.9 + (rnd() - 0.5) * 0.25, ramp);
  });
}

module.exports = { haze, verge, rnd, noise, hills, land, wall, battlement, slit, tower, crown, tree, pine, house, field };
