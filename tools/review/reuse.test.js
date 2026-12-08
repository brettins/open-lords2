// node --test tools/review/reuse.test.js
// Each test names the line of reuse.js whose deletion turns it red (docs/agents.md
// *Ablate the line*).

'use strict';

const assert = require('node:assert');
const test = require('node:test');
const { parse, report, added } = require('./reuse.js');

const A = 'crates/l2-kingdom/src/math.rs', B = 'crates/l2-sim/src/unit/helpers.rs';

function run(files, picked) {
  const defs = [], geometry = [];
  for (const [rel, text] of Object.entries(files)) { const r = parse(rel, text); defs.push(...r.defs); geometry.push(...r.geometry); }
  return report(defs, geometry, picked);
}

// Ablation: `put(`cite|…` in groups().
test('two definitions citing one address are a pair', () => {
  const out = run({
    [A]: '/// `PctOf` (`0x00404DC1`): `value * pct / 100`.\npub fn pct_of(v: i64, p: i64) -> i64 {\n    v * p / 100\n}\n',
    [B]: '/// `PctOf` (`0x00404DC1`), in `i32`.\nfn percent(v: i32, p: i32) -> i32 {\n    v * p / 100\n}\n',
  });
  assert.deepStrictEqual(out, [
    `${A}:2 pct_of | ${B}:2 percent | cites 0x00404dc1`,
    'reuse: 1 pairs (1 cite one address or group, 0 same name and type, 0 same body), 0 geometry',
  ]);
});

// Two addresses are two facts even when the numbers are equal: no line.
test('equal values under two addresses are not a pair', () => {
  const out = run({
    [A]: '/// `g_tileW` (`0x004D0010`).\nconst TILE_W: i32 = 32;\n',
    [B]: '/// `g_iconW` (`0x004D0020`).\nconst ICON_W: i32 = 32;\n',
  });
  assert.strictEqual(out.length, 1);
});

// Ablation: `const g = first.match(GROUP);` in citation().
test('two definitions citing one L2.eng group are a pair', () => {
  const out = run({
    'crates/l2-game/src/screens/battle/mod.rs': '/// County names: `L2.eng` group 100 at `slot * 20`.\nconst GROUP_COUNTY: usize = 100;\n',
    'crates/l2-game/src/screens/message/mod.rs': '/// `L2.eng` group 0x64, one name per county.\nconst COUNTY_NAMES: u16 = 0x64;\n',
  });
  assert.match(out[0], /battle\/mod\.rs:2 GROUP_COUNTY \| .*message\/mod\.rs:2 COUNTY_NAMES \| cites L2\.eng group 100$/);
});

// Ablation: `put(`name|…` in groups().
test('same name and type is a pair, another type is not', () => {
  const out = run({
    'crates/l2-game/src/screens/army/mod.rs': 'const NOUN_BASE: usize = 0x34;\n',
    'crates/l2-game/src/screens/divide/constants.rs': 'pub(super) const NOUN_BASE: usize = 0x34;\n',
    'crates/l2-game/src/screens/armoury/mod.rs': 'const NOUN_BASE: i32 = 0x34;\n',
  });
  assert.strictEqual(out.length, 2);
  assert.match(out[0], /army\/mod\.rs:1 NOUN_BASE \| .*divide\/constants\.rs:1 NOUN_BASE \| same name and type$/);
});

const body = (name, note) => `fn ${name}(a: (i32, i32), b: (i32, i32)) -> i32 {\n    // ${note}\n    let dx = (a.0 - b.0).abs();\n\n    let dy = (a.1 - b.1).abs();\n    if dx > dy {\n        dx\n    } else { dy }\n}\n`;

// Ablation: `put(`body|…` in groups().
test('one body under two names is a pair, comments and spacing aside', () => {
  const out = run({ [A]: body('chebyshev', 'king moves'), [B]: body('reach', 'the larger axis').replace(/    /g, '\t') });
  assert.deepStrictEqual(out[0], `${A}:1 chebyshev | ${B}:1 reach | same body`);
});

// Ablation: `g.defs.some((d) => !d.test)` in groups().
test('a pair that lives only in tests is not listed', () => {
  const out = run({ 'crates/l2-game/tests/a/main.rs': body('army_at', 'x'), 'crates/l2-game/tests/b/main.rs': body('army_at', 'y') });
  assert.strictEqual(out.length, 1);
});

// Ablation: `geometry.push(` in parse(); and `!OWNERS.includes(rel)` for the second half.
test('width arithmetic outside the owner is listed, inside it is not', () => {
  const line = 'fn side(fw: i32) -> i32 {\n    (fw - l2_view::canvas::WIDTH as i32) / 2\n}\n';
  const out = run({ 'crates/l2-game/src/screens/map/wide.rs': line, 'crates/l2-game/src/input.rs': line.replace('side', 'origin') });
  assert.deepStrictEqual(out.slice(0, -1), ['crates/l2-game/src/screens/map/wide.rs:2 | geometry | (fw - l2_view::canvas::WIDTH as i32) / 2']);
  assert.strictEqual(run({ 'crates/l2-game/src/screens/map/wide.rs': 'const BOX: Rect = Rect::new(0, 0, 640, 480);\n' }).length, 1);
});

// Ablation: `members.filter((d) => picked(d))` in report().
test('with a diff, only pairs of a touched definition print', () => {
  const files = {
    [A]: '/// `PctOf` (`0x00404DC1`).\nfn pct_of(v: i64) -> i64 {\n    v\n}\n\nconst DIM: usize = 80;\n',
    [B]: '/// `PctOf` (`0x00404DC1`).\nfn percent(v: i32) -> i32 {\n    v\n}\n\nconst DIM: usize = 80;\n',
  };
  const lines = added(`--- a/${A}\n+++ b/${A}\n@@ -3 +3 @@\n-    w\n+    v\n`);
  assert.deepStrictEqual([...lines[A]], [3]);
  const picked = (d) => [...(lines[d.file] || [])].some((n) => n >= d.from && n <= d.to);
  const out = run(files, picked);
  assert.deepStrictEqual(out.slice(0, -1), [`${A}:2 pct_of | ${B}:2 percent | cites 0x00404dc1`]);
});

// Ablation: `testTo = Math.max(` in parse(): without it nothing under a `#[cfg(test)]` is test.
test('#[cfg(test)] covers the item under it and nothing after', () => {
  const { defs } = parse(A, '#[cfg(test)]\nmod tests {\n    const DIM: usize = 1;\n}\n#[cfg(test)]\nmod more;\n// `PctOf` (`0x404DC1`).\npub(crate) fn rate(v: i32) -> i32 {\n    v\n}\nconst T: [u8; 4] = [0; 4];\n');
  assert.deepStrictEqual(defs.map((d) => [d.name, d.test, d.type, d.cite]), [
    ['DIM', true, 'usize', null], ['rate', false, '(v:i32)->i32', '0x00404dc1'], ['T', false, '[u8;4]', null]]);
});
