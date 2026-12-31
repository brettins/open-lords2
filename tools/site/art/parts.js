// The bug list's picture, the two stones and the small marks.
const { Canvas } = require("./canvas.js"), P = require("./palette.js"), F = require("./sprites.js");
const S = require("./shapes.js"), { rnd, noise } = S;

// A beetle in the wheat, and the men sent to deal with it.
function field() {
  const W = 640, H = 104, c = new Canvas(W, H), top = x => 48 - S.hills(31, 60, 14)(x);
  for (let y = 0; y < 56; y++) for (let x = 0; x < W; x++) c.shade(x, y, 0.3 + y / 70 + S.haze(x, y), P.sky);
  S.land(c, x => 40 - S.hills(41, 80, 20)(x), P.far, { fall: 60, base: 0.6, tuft: 0.02 });
  S.land(c, top, P.mid, { fall: 90, base: 0.7 });
  for (const [x, h] of [[30, 18], [42, 23], [54, 17], [596, 22], [608, 17]]) S.pine(c, x, Math.round(top(x)) + 4, h);
  for (const [x, r] of [[96, 7], [560, 8], [332, 6]]) S.tree(c, x, Math.round(top(x)) + 5, r);
  for (let y = 62; y < H; y += 3) for (let x = 330 - (y - 62) * 1.1; x < W; x++) {
    const eaten = ((x - 452) / 58) ** 2 + ((y - 84) / 17) ** 2 < 1 + noise(x / 4) * 0.3;
    if (eaten) { c.set(x, y, P.soil[(x + y) & 1 ? 2 : 1]); if (rnd() < 0.18) c.rect(x, y - 1, 1, 2, P.wheat[1]); c.rect(x, y + 1, 1, 2, P.soil[1]); continue; }
    const tall = 5 + rnd() * 4;
    for (let j = 0; j < tall; j++) c.shade(x, y + 2 - j, 0.15 + j / tall * 0.8 + (rnd() - 0.5) * 0.25, P.wheat);
  }
  c.rect(431, 88, 38, 2, P.soil[0]);
  c.sprite(434, 73, F.beetle, F.key, true);
  for (const [s, x, y] of [[F.pikeman, 372, 72], [F.pikemanStep, 358, 78], [F.pikeman, 346, 70], [F.archer, 326, 76], [F.archer, 312, 82], [F.knight, 280, 74]]) {
    S.shadow(c, x + 3, y + s.length - 1, s[0].length, 4); c.sprite(x, y, s, F.key);
  }
  c.sprite(530, 72, F.farmer, F.key, true); c.sprite(546, 78, F.farmer, F.key, true);
  return c;
}

// A square of cut stone that repeats without a seam, rough and lit from the upper left as the original's panels are.
function cut(ramp, depth) {
  const N = 128, c = new Canvas(N, N);
  const lattice = (w, h) => { const t = Array.from({ length: w * h }, rnd), at = (i, j) => t[((j % h) + h) % h * w + ((i % w) + w) % w], ease = f => f * f * (3 - 2 * f);
    return (u, v) => { const i = Math.floor(u), j = Math.floor(v), f = ease(u - i), g = ease(v - j); return (at(i, j) * (1 - f) + at(i + 1, j) * f) * (1 - g) + (at(i, j + 1) * (1 - f) + at(i + 1, j + 1) * f) * g; }; };
  const rough = lattice(40, 24), fine = lattice(64, 64), cloud = lattice(5, 5);
  const high = (x, y) => rough((x + y) * 40 / N, y * 24 / N) + 0.45 * fine(x / 2, y / 2);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    c.shade(x, y, 0.5 + (high(x + 1, y + 1) - high(x - 1, y - 1)) * depth + (cloud(x * 5 / N, y * 5 / N) - 0.5) * 0.45 + (rnd() - 0.5) * 0.16, ramp);
  }
  return c;
}
const slab = () => cut(P.stone.slice(2, 5), 0.9), plate = () => cut(P.plate, 0.8);

// The bug list's marks: a ticked shield (fixed), a beetle (the bug is there), a line (never
// copied), an empty shield (somebody picks).
function marks() {
  const c = new Canvas(48, 12);
  c.sprite(0, 0, ["kkkkkkkkkkk", "kSbbbbbbbbk", "kbbbbbbbSbk", "kbbbbbbSSbk", "kbSbbbSSbbk", "kbSSbSSbbbk", "kbbSSSbbbBk", ".kbbSbbbBk.", ".kbbbbbBBk.", "..kbbbBBk..", "...kkBkk...", ".....k....."], F.key);
  c.sprite(12, 0, ["..k.....k..", "...k...k...", "...kkkkk...", "k.kwwkwwk.k", ".kwwwkwwnk.", "..kwwkwnk..", "kkkwwkwnkkk", "..kwwkwnk..", ".kknwknnkk.", "k.knnknnk.k", "...kkkkk...", "..........."], F.key);
  c.rect(26, 5, 7, 2, P.stone[1]);
  c.sprite(36, 0, ["kkkkkkkkkkk", ...Array(6).fill("kccccccccck"), ".kccccccck.", ".kccccccck.", "..kccccck..", "...kkckk...", ".....k....."], F.key);
  return c;
}

function icon() {
  const c = new Canvas(32, 32), B = 31;
  c.rect(0, 0, 32, 32, (i, j) => (Math.min(i, j, B - i, B - j) === 0 && (i === 0 || i === B) && (j === 0 || j === B) ? null : P.slate[1]));
  c.rect(1, 25, 30, 6, P.mid[1]); c.rect(1, 25, 30, 1, P.mid[3]);
  const part = (x, y, w, h) => { c.rect(x, y, w, h, i => P.rock[i < w / 3 ? 6 : i < w * 0.7 ? 5 : 3]); for (let i = 0; i < w; i += 3) c.rect(x + i, y - 2, 2, 2, P.rock[i < w / 2 ? 6 : 3]); };
  part(10, 12, 12, 15); part(4, 15, 7, 13); part(21, 15, 7, 13);
  c.rect(14, 20, 4, 7, P.ink); c.rect(15, 19, 2, 1, P.ink); c.rect(6, 19, 2, 3, P.ink); c.rect(24, 19, 2, 3, P.ink);
  c.rect(15, 1, 1, 9, P.ink); S.pennant(c, 15, 1, 12, 7);
  return c;
}
module.exports = { field, slab, plate, marks, icon };
