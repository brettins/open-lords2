// The home page's picture: a castle over its village, fields and river, late in the day.
const { Canvas } = require("./canvas.js"), P = require("./palette.js"), F = require("./sprites.js");
const S = require("./shapes.js"), { rnd, noise } = S;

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
      const crag = noise((x + (x < ridge ? 1 : -1) * y * 1.1) / 4 + px) - 0.5, snow = d < 11 + crag * 14;
      c.shade(x, y, (x < ridge ? 0.72 : 0.12) + crag * 0.5 + d / 160, snow ? P.snow : P.peak);
    }
  }
}
function peaks(c) {
  for (const [x, y, h] of [[20, 74, 66], [262, 82, 60], [118, 86, 60], [330, 90, 50], [66, 96, 50], [190, 95, 56], [560, 66, 62], [632, 84, 50], [506, 94, 44], [600, 98, 40]]) peak(c, x, y, h);
}

const hill = x => 158 - 40 * Math.exp(-(((x - 424) / 118) ** 2)) - S.hills(11, 50, 9)(x);

// The castle stands on `y`, the ground at its gate.
function castle(c, x, y) {
  const flat = i => 0.7 - i / 400, shadow = (from, n) => i => flat(i) - (i >= from && i < from + n ? 0.3 : 0);
  S.tower(c, x + 24, y - 82, 20, 60, { roof: 26, slits: [[9, 14]] });
  S.tower(c, x + 118, y - 74, 18, 60, { roof: 24, slits: [[8, 12]] });
  S.wall(c, x + 52, y - 92, 40, 80, i => 0.86 - i / 200); S.wall(c, x + 92, y - 92, 14, 80, () => 0.34);
  S.battlement(c, x + 50, y - 96, 44, i => 0.86 - i / 200); S.battlement(c, x + 94, y - 96, 14, () => 0.32);
  for (const [i, j] of [[60, 82], [70, 82], [80, 82], [70, 64]]) { S.slit(c, x + i, y - j, 7); c.rect(x + i, y - j + 1, 2, 3, P.wheat[3]); }
  c.rect(x + 71, y - 122, 1, 22, P.wood[0]); c.rect(x + 71, y - 123, 1, 1, P.gold);
  // The curtain wall, with the towers' shadows on it.
  S.wall(c, x + 14, y - 40, 52, 42, shadow(4, 9)); S.battlement(c, x + 14, y - 43, 52, shadow(4, 9));
  S.wall(c, x + 100, y - 40, 44, 42, i => shadow(0, 8)(i) - 0.06); S.battlement(c, x + 100, y - 43, 44, i => shadow(0, 8)(i) - 0.06);
  for (const i of [30, 44, 116, 130]) S.slit(c, x + i, y - 26);
  S.tower(c, x, y - 58, 22, 62, { slits: [[10, 12], [10, 34]] });
  S.tower(c, x + 138, y - 56, 22, 62, { slits: [[10, 12], [10, 34]] });
  S.tower(c, x + 58, y - 52, 15, 56, { roof: 16, slits: [[7, 12]] });
  S.tower(c, x + 93, y - 52, 15, 56, { roof: 16, slits: [[7, 12]] });
  S.wall(c, x + 73, y - 42, 20, 45, i => 0.74 - (i < 6 ? 0.28 : 0)); S.battlement(c, x + 73, y - 45, 20, i => 0.74 - (i < 6 ? 0.28 : 0));
  for (let j = 0; j < 24; j++) { const n = j < 5 ? [3, 5, 6, 7, 7][j] : 7; for (let i = -n; i < n; i++) c.set(x + 83 + i, y - 21 + j, (i & 3) === 1 || j % 5 === 2 ? P.wood[2] : P.ink); }
  c.sprite(x + 79, y - 36, ["bbbbbbbb", "byybbyyb", "byybbyyb", "bbbyybbb", "bbbyybbb", ".bbbbbb.", "..bbbb.."], F.key);
  for (const [bx, by] of [[x + 10, y - 62], [x + 148, y - 60]]) { c.rect(bx, by - 18, 1, 14, P.wood[0]); c.sprite(bx + 1, by - 18, ["yyyyyy..", "yyyyyyyy", "yyyyyy..", "yyyy...."], F.key); }
}

const ROAD = [[426, 126, 5], [408, 138, 6], [388, 150, 7], [376, 162, 8], [382, 174, 9], [390, 184, 10], [376, 195, 12], [330, 202, 14], [260, 205, 15], [180, 208, 16], [90, 216, 18], [-20, 226, 20]];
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
  S.field(c, [[250, 158], [304, 147], [336, 160], [276, 174]], P.wheat, 1.7, 5);
  S.field(c, [[200, 170], [246, 160], [272, 176], [214, 190]], P.soil, -1.2, 6);
  S.field(c, [[150, 162], [192, 154], [212, 165], [166, 176]], P.wheat, 1.2, 5);
  S.field(c, [[586, 158], [640, 150], [640, 172], [600, 176]], P.wheat, -1.7, 5);
  S.field(c, [[92, 176], [146, 166], [162, 180], [100, 194]], P.soil, 1.4, 6);
  river(c); road(c);
}

function village(c) {
  for (const [x, y, w, h, r, m] of [[472, 160, 24, 9, 11, P.wheat], [500, 155, 20, 8, 9, P.tile], [458, 176, 27, 11, 13, P.tile], [492, 180, 30, 11, 14, P.wheat]]) S.house(c, x, y, w, h, r, m);
  for (const [x, y] of [[484, 140], [470, 151]]) for (let j = 0; j < 20; j++) if ((j & 3) !== 3) for (let i = 0; i < 1 + j / 7; i++) c.set(x + Math.sin(j / 4) * 3 + j / 3 + i, y - j, P.cloud[(i + j) & 1 ? 1 : 2]);
  for (const [x, y] of [[446, 178], [532, 184], [526, 164]]) c.sprite(x, y - 10, F.farmer, F.key);
}

function draw() {
  const c = new Canvas(W, H);
  sky(c); peaks(c); countryside(c);
  for (const [x, y, h] of [[318, 142, 20], [327, 146, 25], [309, 147, 17], [534, 146, 18], [562, 144, 23], [571, 148, 19], [22, 154, 22], [34, 158, 27], [48, 153, 19], [620, 146, 21]]) S.pine(c, x, y, h);
  castle(c, 344, 124);
  for (const [x, y, r] of [[338, 134, 6], [512, 136, 7], [522, 140, 6]]) S.tree(c, x, y, r);
  village(c);
  for (const [x, y, r] of [[236, 156, 7], [286, 181, 9], [548, 160, 7], [178, 188, 10], [80, 170, 8], [604, 192, 12], [448, 196, 8]]) S.tree(c, x, y, r);
  for (const [x, y, f] of [[318, 176], [334, 172, 1], [342, 181], [306, 181, 1]]) c.sprite(x, y, F.sheep, F.key, f);
  for (const [x, y, f] of [[222, 186], [246, 190, 1]]) c.sprite(x, y, F.cow, F.key, f);
  army(c);
  S.land(c, x => 224 - S.hills(21, 40, 9)(x), P.near, { fall: 20, base: 0.72, tuft: 0.06 });
  S.tree(c, 40, 214, 24); S.tree(c, 6, 222, 28); S.tree(c, 612, 220, 22); S.tree(c, 640, 226, 26);
  S.verge(c);
  return c;
}
function army(c) {
  const line = [[F.knight, 0, 0], [F.pikeman, 26, 3], [F.pikemanStep, 36, 1], [F.pikeman, 46, 4], [F.pikemanStep, 56, 2], [F.archer, 68, 6], [F.archer, 79, 4], [F.archer, 90, 7]];
  for (const [s, x, y] of line) { const px = 262 + x, py = 188 + y + (s === F.knight ? 0 : 1); c.rect(px, py + s.length - 1, s[0].length + 2, 1, P.road[0]); c.sprite(px, py, s, F.key, s !== F.knight ? 0 : 1); }
  c.rect(294, 172, 1, 26, P.wood[0]); c.sprite(295, 172, ["bbbbbbbbb..", "bbbyybbbbbb", "bbyyyybbbb.", "bbbyybbbb..", "bbbbbbbbbb.", "bbbbbbbbbbb"], F.key);
}

// The keep's flag, four pictures side by side.
function flag() {
  const c = new Canvas(4 * 24, 14);
  for (let f = 0; f < 4; f++) for (let x = 0; x < 20 - (f & 1); x++) {
    const lift = Math.round(Math.sin(x / 3.2 - f * Math.PI / 2) * Math.min(1.6, x / 5));
    for (let y = 0; y < 10 - (x > 14 ? (x - 14) / 2 : 0); y++) {
      const cross = (y >= 4 && y <= 5) || (x >= 6 && x <= 7), turn = Math.cos(x / 3.2 - f * Math.PI / 2);
      c.set(f * 24 + x, y + 2 + lift, cross ? (turn > -0.3 ? P.gold : P.wheat[1]) : turn > 0.2 ? P.blue : P.slate[1]);
    }
  }
  return c;
}
module.exports = { draw, flag };
