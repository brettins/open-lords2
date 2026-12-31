// A castle after the original's royal castle: grey stone, flat battlements, a keep with a wider
// top, two round towers at the gate, and a timber bridge over a moat. Drawn here, not traced.
const P = require("./palette.js"), S = require("./shapes.js"), { rnd, noise } = S;

const CX = 437, GROUND = 124;
const flat = v => () => v;

function keep(c) {
  const y = GROUND - 80;
  S.wall(c, CX - 23, y, 46, 50, i => i < 9 ? 0.6 - i / 60 : i < 34 ? 0.5 : 0.24);
  S.wall(c, CX - 14, y + 12, 25, 16, flat(0.62));
  for (const i of [-9, -2, 5]) S.slit(c, CX + i, y + 16, 7);
  c.rect(CX - 14, y + 28, 25, 1, P.rock[6]); c.rect(CX - 14, y + 29, 25, 2, P.rock[1]);
  // The gable between the two halves of the top.
  for (let j = 0; j < 13; j++) for (let i = -j - 1; i <= j + 1; i++) c.shade(CX + i, y - 25 + j, i < 0 ? 0.62 : 0.4, P.rock);
  for (let j = 0; j < 13; j++) { c.set(CX - j - 2, y - 25 + j, P.wood[3]); c.set(CX + j + 2, y - 25 + j, P.wood[1]); }
  c.rect(CX - 1, y - 19, 2, 3, P.ink);
  for (const [x, w, v] of [[-29, 21, 0.62], [-9, 18, 0.5], [8, 21, 0.36]]) {
    S.wall(c, CX + x, y - 9, w, 12, i => v - i / 110); S.battlement(c, CX + x, y - 11, w, flat(v));
    c.rect(CX + x, y + 3, w, 1, P.rock[1]);
  }
  for (let x = -28; x < 28; x += 4) c.rect(CX + x, y + 3, 2, 3, P.rock[2]);
}

function square(c, x, y, w, h) {
  S.wall(c, x, y, w - 6, h, flat(0.5)); S.wall(c, x + w - 6, y, 6, h, flat(0.22));
  S.battlement(c, x - 1, y - 2, w - 4, flat(0.55)); S.battlement(c, x + w - 6, y - 2, 7, flat(0.26));
  S.slit(c, x + 7, y + 9);
}

function castle(c) {
  const y = GROUND;
  square(c, CX - 78, y - 68, 27, 60); square(c, CX + 53, y - 68, 27, 60);
  keep(c);
  square(c, CX - 48, y - 55, 15, 40); square(c, CX + 36, y - 55, 15, 40);
  // Curtain walls, with the shadow each tower throws to its right.
  for (const [x, w] of [[-64, 40], [24, 44]]) {
    const light = i => 0.5 - (i < 10 ? 0.34 : 0);
    S.wall(c, CX + x, y - 30, w, 32, light); S.battlement(c, CX + x, y - 33, w, light);
    S.slit(c, CX + x + 24, y - 18);
  }
  S.wall(c, CX - 10, y - 38, 20, 40, i => 0.44 - (i < 7 ? 0.3 : 0)); S.battlement(c, CX - 10, y - 41, 20, i => 0.44 - (i < 7 ? 0.3 : 0));
  for (let j = 0; j < 26; j++) { const n = j < 4 ? [3, 5, 6, 6][j] : 7; for (let i = -n; i < n; i++) c.set(CX + i, y - 24 + j, j < 4 ? P.ink : (i + 8) % 4 === 0 || j % 7 === 0 ? P.wood[0] : P.wood[i < 1 ? 3 : 2]); }
  for (const [x, w, h] of [[-86, 25, 50], [62, 25, 50], [-30, 22, 47], [9, 22, 47]]) S.tower(c, CX + x, y - h, w, h + 3, { slits: [[Math.round(w * 0.32), 11], [Math.round(w * 0.6), 28]] });
  c.rect(CX, y - 122, 1, 20, P.wood[0]); c.rect(CX, y - 123, 1, 1, P.gold);
}

// The castle's mound, ochre on the side away from the light, and the moat round its front.
function mound(c, hill) {
  for (let y = GROUND - 4; y < 160; y++) for (let x = CX - 122; x < CX + 122; x++) {
    const d = Math.hypot((x - CX) / 120, (y - 120) / 34), rag = (noise(x / 5 + y) - 0.5) * 0.05;
    if (d + rag > 1 || y < Math.max(122, hill(x) + 2)) continue;
    if (d + rag > 0.8) { const lip = d + rag > 0.97 || d + rag < 0.83; c.shade(x, y, lip ? 0 : 0.2 + (noise(x / 6 + y * 5.3) > 0.7 ? 0.35 : 0), P.moat); continue; }
    const dry = 0.4 + (x - CX) / 150 + (noise(x / 7 + Math.floor(y / 3) * 5.1) - 0.5) * 0.5 + (rnd() - 0.5) * 0.5;
    c.shade(x, y, 0.75 - (d * 0.35) + (noise((x - y * 1.6) / 3) - 0.5) * 0.25 + (rnd() - 0.5) * 0.2, dry > 0.62 ? P.dry : P.mid);
  }
}

function bridge(c) {
  const half = y => 7 + (y - GROUND) * 0.14, end = GROUND + 34;
  for (let y = GROUND + 1; y < end; y++) for (let i = -Math.round(half(y)); i <= half(y); i++)
    c.shade(CX + i, y, (y % 3 === 0 ? 0 : i > 2 ? 0.45 : 0.9) + (rnd() - 0.5) * 0.15, P.wood);
  for (let y = GROUND + 4; y <= end; y += 6) for (const s of [-1, 1]) {
    const x = Math.round(CX + s * (half(y) + 1)), h = 7 + Math.round((y - GROUND) / 8);
    c.rect(x - 1, y - h, 3, h + 1, i => P.wood[i === 0 ? 3 : i === 1 ? 2 : 0]);
    c.set(x, y - h - 1, P.road[3]); c.rect(x - 1, y - h, 2, 1, P.road[2]);
  }
}
module.exports = { castle, mound, bridge };
