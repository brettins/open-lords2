// The titles: worn stone letters with a dark edge, lit from the upper left.
const { Canvas } = require("./canvas.js"), P = require("./palette.js"), S = require("./shapes.js");
const LETTERING = require("./lettering.js");

function title(text) {
  const rows = LETTERING[text], on = (x, y) => (rows[y] || "")[x] === "#", worn = S.lattice(64, 200);
  const c = new Canvas(Math.max(...rows.map(r => r.length)) + 4, rows.length + 3), each = f => rows.forEach((r, y) => [...r].forEach((dot, x) => { if (dot === "#") f(x, y); }));
  each((x, y) => { for (let j = -1; j <= 2; j++) for (let i = -1; i <= 2; i++) c.set(x + 1 + i, y + 1 + j, P.rock[0]); });
  each((x, y) => c.shade(x + 1, y + 1, 0.95 - y / 44 + (worn(x, y) - 0.5) * 0.45 + (on(x - 1, y) && on(x, y - 1) ? 0 : 0.25) - (on(x + 1, y) && on(x, y + 1) ? 0 : 0.3), P.stone.slice(2)));
  return c;
}
module.exports = { title };
