// node --test tools/review/file-size.test.js
// .claude/hooks/file-size.js, standard 4's two warnings. Each test names the line whose
// deletion turns it red.

'use strict';

const assert = require('node:assert');
const test = require('node:test');
const { warnings } = require('../../.claude/hooks/file-size.js');

const DEEP = 'crates/l2-kingdom/src/units_tick/tick/tick/occupied.rs';

// Ablation: the `head === null && twice` line.
test('a new file under a repeated directory is named', () => {
  assert.match(warnings(DEEP, 'fn a() {}\n', null).join('\n'), /new file under tick\/tick\//);
});

// Ablation: `head === null &&` on that line.
test('a file HEAD already has is left alone', () => {
  assert.deepStrictEqual(warnings(DEEP, 'fn a() {}\n', 'fn a() {}\n'), []);
  assert.deepStrictEqual(warnings('crates/l2-sim/src/unit/unit.rs', 'fn a() {}\n', null), []);
});

// Ablation: the `ALLOW.test(text)` line.
test('a blanket allow the edit adds is named', () => {
  const text = '#![allow(unused_imports)]\nuse super::*;\n';
  assert.match(warnings('crates/l2-sim/src/a.rs', text, null).join('\n'), /adds #!\[allow\(unused_imports\)\]/);
  assert.match(warnings('crates/l2-sim/src/a.rs', text, 'use super::*;\n').join('\n'), /adds #!\[allow/);
});

// Ablation: `!(head !== null && ALLOW.test(head))` on that line.
test('a blanket allow HEAD already has is left alone', () => {
  const text = '#![allow(unused_imports)]\nuse super::*;\n';
  assert.deepStrictEqual(warnings('crates/l2-sim/src/a.rs', text + 'fn b() {}\n', text), []);
});

// Ablation: the `lines > cap` line.
test('the cap still reports', () => {
  assert.match(warnings('crates/l2-sim/src/a.rs', 'x\n'.repeat(501), 'x\n').join('\n'), /is 502 lines \(cap 500\)/);
});
