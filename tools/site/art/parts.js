// The bug list's picture, the stone frame, the ground, the county map and the small marks.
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
    c.rect(x, y + s.length - 1, s[0].length + 1, 1, P.near[1]); c.sprite(x, y, s, F.key);
  }
  c.sprite(530, 72, F.farmer, F.key, true); c.sprite(546, 78, F.farmer, F.key, true);
  S.verge(c);
  return c;
}

// Cut into nine by CSS: 12 pixels of edge round a clear middle.
function frame() {
  const N = 56, E = 12, c = new Canvas(N, N);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const d = Math.min(x, y, N - 1 - x, N - 1 - y), lit = x + y < N - 1 ? 1 : 0;
    if (d >= E) continue;
    if (d === 0 || d === E - 1) { c.set(x, y, P.stone[0]); continue; }
    if (d === 1 || d === E - 2) { c.set(x, y, P.stone[(d === 1) === !!lit ? 5 : 1]); continue; }
    const along = Math.min(x, N - 1 - x) < Math.min(y, N - 1 - y) ? y : x, joint = (along - E) % 16;
    c.shade(x, y, 0.5 + (noise(x * 1.7 + y * 9.1) - 0.5) * 0.3 - (joint === 15 ? 0.3 : joint === 0 ? -0.15 : 0), P.stone);
  }
  for (const x of [0, N - E]) for (const y of [0, N - E]) {
    c.rect(x, y, 12, 12, (i, j) => { const e = Math.min(i, j, 11 - i, 11 - j); return e === 0 ? P.slate[0] : e === 1 ? P.slate[i + j < 11 ? 4 : 1] : P.slate[2]; });
    c.sprite(x + 4, y + 4, [".yy.", "yccy", "yccy", ".yy."], F.key);
  }
  return c;
}

function ground() {
  const N = 96, c = new Canvas(N, N);
  c.rect(0, 0, N, N, P.near[1]);
  for (let i = 0; i < 150; i++) {
    const x = Math.floor(rnd() * N), y = Math.floor(rnd() * N), t = rnd();
    const put = (a, b, col) => c.set((x + a) % N, (y + b) % N, col);
    if (t < 0.55) { put(0, 0, P.near[2]); put(1, 0, P.near[0]); }
    else if (t < 0.95) { put(0, 1, P.near[2]); put(1, 0, P.near[2]); put(1, 1, P.near[0]); put(3, 0, P.near[2]); put(2, 1, P.near[2]); }
    else { put(0, 0, P.wheat[2]); put(1, 0, P.wheat[1]); put(0, 1, P.near[3]); }
  }
  return c;
}

// Counties of an island that is on no map: nearest capital, with the coast cut by noise.
function county() {
  const W = 120, H = 104, c = new Canvas(W, H);
  const seats = [[32, 26, 1], [60, 20, 1], [88, 30, 0], [26, 54, 1], [54, 48, 0], [84, 56, 2], [38, 80, 3], [66, 76, 2], [93, 80, 2]];
  const ramps = [P.mid, [P.slate[1], ...P.slate.slice(2)], P.wheat, P.leaf.slice(1)];
  const owner = (x, y) => {
    const edge = ((x - 60) / 50) ** 2 + ((y - 52) / 43) ** 2 + (noise(Math.atan2(y - 52, x - 60) * 3.2 + 40) - 0.5) * 0.9;
    if (edge > 0.98) return -1;
    let best = 0, near = 1e9;
    seats.forEach(([a, b], i) => { const d = (x + noise(y / 5) * 8 - 4 - a) ** 2 + (y + noise(x / 5 + 90) * 8 - 4 - b) ** 2; if (d < near) { near = d; best = i; } });
    return best;
  };
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const o = owner(x, y);
    if (o < 0) { const shore = owner(x, y - 2) >= 0 || owner(x - 1, y) >= 0 || owner(x + 1, y) >= 0; c.shade(x, y, shore ? 0.75 : 0.22 + (noise(x / 5 + y * 5.3) > 0.8 ? 0.3 : 0), P.water); continue; }
    const line = [owner(x + 1, y), owner(x, y + 1)].some(n => n >= 0 && n !== o), coast = owner(x, y + 1) < 0;
    c.shade(x, y, line || coast ? 0 : 0.62 + (noise(x / 4 + y * 3.3) - 0.5) * 0.35, ramps[seats[o][2]]);
  }
  for (const [x, y, who] of seats) {
    if (owner(x, y) < 0) continue;
    if (who < 3) c.sprite(x - 4, y - 4, ["k.kk.kk.k", "kckcckckk", "kcccccgsk", "kcckkcgsk", "kcckkcgsk", "kkkkkkkkk"], F.key);
    else c.sprite(x - 3, y - 3, ["..kk...", ".kttk..", "kttttk.", "kcckck.", "kkkkkk."], F.key);
  }
  return c;
}

// The bug list's marks: a ticked shield (fixed), a beetle (the bug is there), a line (never
// copied), an empty shield (somebody picks).
function marks() {
  const c = new Canvas(48, 12);
  c.sprite(0, 0, ["kkkkkkkkkkk", "kSbbbbbbbbk", "kbbbbbbbSbk", "kbbbbbbSSbk", "kbSbbbSSbbk", "kbSSbSSbbbk", "kbbSSSbbbBk", ".kbbSbbbBk.", ".kbbbbbBBk.", "..kbbbBBk..", "...kkBkk...", ".....k....."], F.key);
  c.sprite(12, 0, ["..k.....k..", "...k...k...", "...kkkkk...", "k.kwwkwwk.k", ".kwwwkwwnk.", "..kwwkwnk..", "kkkwwkwnkkk", "..kwwkwnk..", ".kknwknnkk.", "k.knnknnk.k", "...kkkkk...", "..........."], F.key);
  c.rect(26, 5, 7, 2, P.stone[2]);
  c.sprite(36, 0, ["kkkkkkkkkkk", ...Array(6).fill("kccccccccck"), ".kccccccck.", ".kccccccck.", "..kccccck..", "...kkckk...", ".....k....."], F.key);
  return c;
}

function icon() {
  const c = new Canvas(32, 32), B = 31;
  c.rect(0, 0, 32, 32, (i, j) => (Math.min(i, j, B - i, B - j) === 0 && (i === 0 || i === B) && (j === 0 || j === B) ? null : P.slate[1]));
  c.rect(1, 25, 30, 6, P.mid[1]); c.rect(1, 25, 30, 1, P.mid[3]);
  const part = (x, y, w, h) => { c.rect(x, y, w, h, i => P.stone[i < w / 3 ? 6 : i < w * 0.7 ? 5 : 3]); for (let i = 0; i < w; i += 3) c.rect(x + i, y - 2, 2, 2, P.stone[i < w / 2 ? 6 : 3]); };
  part(10, 12, 12, 15); part(4, 15, 7, 13); part(21, 15, 7, 13);
  c.rect(14, 20, 4, 7, P.ink); c.rect(15, 19, 2, 1, P.ink); c.rect(6, 19, 2, 3, P.ink); c.rect(24, 19, 2, 3, P.ink);
  c.rect(15, 2, 1, 8, P.ink); c.sprite(16, 2, ["yyyyyy", "yyyyyyy", "yyyyyy", "yyyy"], F.key);
  return c;
}
module.exports = { field, frame, ground, county, marks, icon };
