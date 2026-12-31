// The home page's picture: a castle over its village, fields and river, in the colours of the original's campaign map.
const { Canvas } = require("./canvas.js"), P = require("./palette.js"), F = require("./sprites.js");
const S = require("./shapes.js"), { rnd, noise } = S;
const { castle, mound, bridge } = require("./castle.js");

const W = 640, H = 232;

function sky(c) {
  for (let y = 0; y < 150; y++) for (let x = 0; x < W; x++) c.shade(x, y, y / 132 + S.haze(x, y), P.sky);
  for (const [x, y, n, r] of [[60, 40, 9, 9], [215, 22, 12, 10], [300, 58, 7, 6], [560, 34, 13, 11], [508, 74, 6, 5], [130, 78, 6, 5]]) cloud(c, x, y, n, r);
}
function cloud(c, cx, cy, n, r) {
  const puffs = Array.from({ length: n }, (_, i) => { const u = (i / (n - 1)) * 2 - 1; return [cx + u * n * r * 0.36, cy - (1 - u * u) * r * 0.5 * rnd(), r * (0.45 + (1 - u * u) * 0.55)]; });
  for (const [x, y, q] of puffs) for (let j = -q; j <= Math.min(q, cy + r * 0.35 - y); j++) for (let i = -q; i <= q; i++)
    if (i * i + j * j <= q * q) c.shade(x + i, y + j, 0.55 - j / q * 0.42 - i / q * 0.2, P.cloud);
}

function peak(c, px, py, half) {
  for (let y = py; y < 150; y++) {
    const d = y - py, rag = (noise(y / 3 + px) - 0.5) * 7, l = px - d * half / 60 + rag, r = px + d * half / 52 - rag;
    const ridge = px + (noise(y / 6 + px * 3) - 0.35) * Math.min(d, 26) * 0.9;
    for (let x = Math.round(l); x < r; x++) {
      const crag = noise((x + (x < ridge ? 1 : -1) * y * 1.1) / 4 + px) - 0.5, crest = d < 11 + crag * 14;
      c.shade(x, y, (x < ridge ? 0.72 : 0.12) + crag * 0.5 + d / 160, crest ? P.crest : P.peak);
    }
  }
}
function peaks(c) {
  for (const [x, y, h] of [[20, 74, 66], [262, 82, 60], [118, 86, 60], [330, 90, 50], [66, 96, 50], [190, 95, 56], [560, 66, 62], [632, 84, 50], [506, 94, 44], [600, 98, 40]]) peak(c, x, y, h);
}

const hill = x => 158 - 40 * Math.exp(-(((x - 434) / 118) ** 2)) - S.hills(11, 50, 9)(x);

const ROAD = [[437, 157, 7], [434, 163, 8], [416, 170, 9], [396, 178, 10], [388, 188, 11], [368, 197, 12], [326, 203, 14], [260, 206, 15], [180, 208, 16], [90, 216, 18], [-20, 226, 20]];
function road(c) {
  const on = new Map();
  for (let k = 0; k + 1 < ROAD.length; k++) for (let t = 0; t < 1; t += 0.02) {
    const at = i => { const p = [ROAD[Math.max(0, k - 1)], ROAD[k], ROAD[k + 1], ROAD[Math.min(ROAD.length - 1, k + 2)]].map(q => q[i]); return 0.5 * (2 * p[1] + (p[2] - p[0]) * t + (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3]) * t * t + (3 * p[1] - p[0] - 3 * p[2] + p[3]) * t ** 3); };
    const [x, y, w] = [0, 1, 2].map(at), h = w * 0.42;
    for (let j = -h; j <= h; j++) for (let i = -w; i <= w; i++) {
      const d = (i / w) ** 2 + (j / h) ** 2, key = Math.round(x + i) + "," + Math.round(y + j);
      if (d <= 1) on.set(key, Math.min(d, on.get(key) ?? 9));
    }
  }
  for (const [k, d] of on) { const [x, y] = k.split(",").map(Number); c.shade(x, y, (d > 0.7 ? 0.2 : Math.abs(d - 0.3) < 0.1 ? 0.45 : 0.72) + (rnd() - 0.5) * 0.4, P.road); }
}
const riverX = y => 540 + Math.sin(y / 11) * 13 + (y - 140) * 0.55, riverW = y => 3 + Math.max(0, y - 136) * 0.46;
function river(c) {
  for (let y = 140; y < H; y++) for (let x = Math.round(riverX(y) - riverW(y)); x < riverX(y) + riverW(y); x++) {
    const u = (x - riverX(y)) / riverW(y), wave = noise(x / 6 + y * 7.7);
    c.shade(x, y, Math.abs(u) > 0.93 ? 0.05 : 0.42 - u * 0.25 + (wave > 0.72 ? 0.42 : 0), P.water);
  }
}

const far = S.hills(5, 70, 26), ridge = x => 134 - far(x);
function countryside(c) {
  S.land(c, ridge, P.far, { fall: 90, base: 0.6, tuft: 0.02 });
  for (let i = 0; i < 90; i++) { const x = rnd() * W, y = ridge(x) - 4 + rnd() * 14; S.crown(c, x, y, 3, P.far, 4); }
  S.land(c, hill, P.mid, { fall: 95, base: 0.72 });
  for (const [x, y] of [[250, 166], [280, 181], [220, 181], [40, 176], [70, 191]]) S.diamond(c, x, y, 30, S.grain(c));
  for (const [x, y] of [[100, 176], [310, 166], [610, 178]]) S.diamond(c, x, y, 30, S.fallow(c));
  river(c); mound(c, hill); road(c); bridge(c);
}

function village(c) {
  S.plot(c, 494, 174, 56);
  for (const [x, y, w, h] of [[492, 164, 22, 10], [456, 176, 26, 11]]) S.cottage(c, x, y, w, h);
  S.chapel(c, 516, 180);
  S.cottage(c, 482, 192, 28, 12);
  for (const [x, y] of [[446, 184], [476, 172], [514, 194]]) c.sprite(x, y - 10, F.farmer, F.key);
}
// Four cows to a pasture.
function herd(c) {
  for (const [x, y] of [[366, 164], [452, 200], [482, 215], [422, 215]]) {
    S.diamond(c, x, y, 30, S.pasture(c));
    for (const [i, j] of [[-9, -14], [-22, -7], [4, -7], [-9, 0]]) { S.shadow(c, x + i + 6, y + j + 11, 14, 4); c.sprite(x + i, y + j, F.cow, F.key); }
  }
}

function draw() {
  const c = new Canvas(W, H);
  sky(c); peaks(c); countryside(c);
  for (const [x, y, h] of [[318, 142, 20], [327, 146, 25], [309, 147, 17], [534, 146, 18], [562, 144, 23], [571, 148, 19], [22, 154, 22], [34, 158, 27], [48, 153, 19], [620, 146, 21]]) S.pine(c, x, y, h);
  castle(c);
  for (const [x, y, r] of [[346, 134, 6], [524, 136, 7], [534, 140, 6]]) S.tree(c, x, y, r);
  herd(c); village(c);
  for (const [x, y, r] of [[236, 156, 7], [548, 160, 7], [80, 170, 8]]) S.tree(c, x, y, r);
  army(c);
  S.tree(c, 6, 222, 24); S.tree(c, 628, 222, 20);
  return c;
}
function army(c) {
  const climb = x => -Math.round(Math.max(0, x - 352) ** 1.35 * 0.115);
  const line = [[F.knight, 0, 0], [F.pikeman, 26, 3], [F.pikemanStep, 36, 1], [F.pikeman, 46, 4], [F.pikemanStep, 56, 2], [F.archer, 68, 6], [F.archer, 79, 4], [F.archer, 90, 7]];
  for (const [s, x, y] of line) { const px = 324 + x, py = 188 + y + climb(px) + (s === F.knight ? 0 : 1); S.shadow(c, px + 3, py + s.length - 1, s[0].length, 4); c.sprite(px, py, s, F.key, s !== F.knight ? 0 : 1); }
  c.rect(346, 177, 1, 24, P.ink); S.pennant(c, 346, 178);
}

// The keep's pennant, four pictures side by side.
function flag() {
  const c = new Canvas(4 * 24, 14);
  for (let f = 0; f < 4; f++) S.pennant(c, f * 24 - 1, 2, 21, 10, P.red, i => Math.round(Math.sin(i / 3.6 - f * Math.PI / 2) * Math.min(1.3, i / 6)));
  return c;
}
module.exports = { draw, flag };
