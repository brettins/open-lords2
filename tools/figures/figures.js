// The measurements of the tree the docs used to quote: input arms, draw calls,
// functions named. Printed, never written into a file. #86: a number a script
// can calculate is not committed to a text file.
//
//   node tools/figures/figures.js

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const repo = path.resolve(__dirname, '..', '..');


// The function count of Lords2.exe itself. Not derived from anything in the
// tree because it is a property of the shipped binary, not of our work:
// DecompileAll reports "2452 decompiled, 0 failed" on every run. It moves only
// if the game does.
const BINARY_FUNCTIONS = 2452;

const group = n => n.toLocaleString('en-US');

// ---- sources of truth ------------------------------------------------------

function fromSymbols() {
  const p = path.join(repo, 'docs', 'symbols.json');
  const d = JSON.parse(fs.readFileSync(p, 'utf8'));
  return { functions: (d.functions || []).length, globals: (d.globals || []).length };
}

// The count of install-gated tests is deliberately NOT a figure here.
// crates/l2-testkit/tests/census/gated.txt records it, the census test checks
// the record against the tree and prints the sum on every run; docs/environment.md used to restate it
// and now points at the census instead. A number with one home does not need a
// generator.

// ---- the figures -----------------------------------------------------------

// **The input-arm inventory, which is the 1:1 measurement.**
//
// `docs/plan.md` revision 5 leads with this number, so it is generated rather
// than typed — the same rule the rest of this file exists for, and the same
// reason: an earlier brief quoted 61/32/10 for the quirk counts when the live
// numbers were 67/34/12, and a stale headline is worse than an absent one.
//
// The denominator is deliberately **live arms**: `dead` records are in the
// binary and cannot run, so counting them would inflate the gap with work no
// player could ever see. `invention` is not in the denominator either — it is
// ours, and it is reported separately because it is the other half of 1:1 and
// the half nobody was counting.
//
// `j` defaults to this checkout's file. `tools/pm/work.js` passes the copy it
// read from a git ref instead, because a page that says "main X" must count
// main X's inventory and not whatever working tree the script sits in.
function fromArms(j = JSON.parse(fs.readFileSync(path.join(repo, 'docs', 'arms.json'), 'utf8'))) {
  const by = k => j.arms.filter(a => a.status === k).length;
  const reproduced = by('reproduced');
  const missing = by('missing');
  const live = reproduced + missing;
  const groups = Object.values(j.groups || {});
  // **The gesture-kind dimension, which is a different unit from the arm
  // count and has to be reported beside it rather than folded into it.**
  //
  // An arm is *which* control a screen answers; a kind is *how* the original
  // decides the control was used at all. Nineteen arms were once marked
  // `reproduced` under a kind none of them had — the count was right and the
  // meaning was not — so `arms-reproduced` alone is a number whose standard
  // moved on the branch that fixed them. These two say what changed:
  // `kinds-reproduced` is the five mouse kinds our shared input layer builds,
  // and `arms-kinded` is how many live arms are filed under one of them at all
  // (the rest are keys, hovers, drags and the four things that are not
  // gestures). docs/input.md section 6 is the prose.
  const MOUSE_KINDS = [
    'left-press',
    'left-press-held',
    'left-release',
    'left-press-repeat',
    'left-press-delayed',
  ];
  const kinded = j.arms.filter(
    a => (a.status === 'reproduced' || a.status === 'missing') && MOUSE_KINDS.includes(a.gesture),
  ).length;
  return {
    reproduced,
    missing,
    kinds: MOUSE_KINDS.length,
    kinded,
    dead: by('dead'),
    inventions: by('invention'),
    live,
    pct: live ? Math.round((reproduced / live) * 100) : 0,
    groups: groups.length,
    groupsDone: groups.filter(g => g && g.complete).length,
  };
}

// How many screens are still shells — the honest measure of how much of the
// interface is a placeholder, and one a player can feel: he described seven of
// them as "placeholder everywhere" without being told which were which.
function fromShells() {
  const src = fs.readFileSync(
    path.join(repo, 'crates', 'l2-game', 'src', 'screens', 'shells.rs'),
    'utf8',
  );
  const at = src.indexOf('SHELLS');
  const body = at < 0 ? src : src.slice(at);
  return (body.match(/^\s{4}Shell \{$/gm) || []).length;
}

// **The campaign map's draw calls** -- the instrument for `docs/plan.md` §0's
// third falsification row, which read "instrument: none" from the day it was
// written until this audit gave it one.
//
// Shelled out to rather than reimplemented: `mapdraws.js` holds the listing AND
// cross-checks it against the area table in `docs/draws-map.md`, and a second
// copy of that arithmetic here would be the duplicate-rule failure this project
// has logged twice.
function fromMapDraws() {
  const out = execFileSync(process.execPath, [
    path.join(repo, 'tools', 'draws', 'mapdraws.js'), '--figures',
  ], { encoding: 'utf8' });
  const last = out.trim().split(String.fromCharCode(10)).pop().trim();
  return JSON.parse(last);
}

// The draw-call audit — `docs/draws.md`, and the instrument `docs/plan.md` §0's
// third falsification condition did not have.
//
// **Two halves, and they are measured differently on purpose.**
//
// The *original's* count cannot be recomputed here: the decompiled corpus is
// gitignored and CI has none. So it is stored in `tools/draws/screens.json` by
// `node tools/draws/screendraws.js --write`, whose `--check` recomputes it
// against the corpus for anybody who has one and skips loudly for anybody who
// does not. This file's job is only that no document quotes a number
// `screens.json` does not hold.
//
// *Our* half needs nothing but `crates/`, so it is recomputed here every run —
// including the split that the draw count cannot see: **how many of our marks
// go through the game's own artwork, and how many are our 5 x 7 debug font and
// our own rectangles.** A screen can reproduce every draw call and still be
// entirely placeholder, which is what a player meant by *"placeholder shit
// everywhere"* on screens whose counts were fine.
function fromScreenDraws() {
  const p = path.join(repo, 'tools', 'draws', 'screens.json');
  const inv = JSON.parse(fs.readFileSync(p, 'utf8'));
  const original = inv.reduce((n, r) => n + (r.original || 0), 0);
  const missing = inv.reduce((n, r) => n + (r.missing || []).length, 0);
  const invented = inv.reduce((n, r) => n + (r.invented || []).length, 0);

  const { ourSites, ourKinds } = require(path.join(repo, 'tools', 'draws', 'screendraws.js'));
  // A module can serve two screens (`0x35`/`0x36` are one painter and one
  // flag), and its marks are a property of the file. Count each file once.
  const modules = [...new Set(inv.map(r => r.module).filter(Boolean))];
  let ours = 0, real = 0, placeholder = 0, literals = 0;
  for (const m of modules) {
    ours += (ourSites(m) || []).length;
    const k = ourKinds(m);
    if (k) { real += k.real; placeholder += k.placeholder; literals += k.literals.length; }
  }
  return {
    screens: inv.length,
    original,
    ours,
    missing,
    invented,
    real,
    placeholder,
    literals,
    pct: original ? Math.round((Math.min(ours, original) / original) * 100) : 0,
    realPct: real + placeholder ? Math.round((real / (real + placeholder)) * 100) : 0,
  };
}

function figures() {
  const sym = fromSymbols();
  const arms = fromArms();
  const mapDraws = fromMapDraws();
  const draws = fromScreenDraws();
  const shells = fromShells();
  const pct = Math.round((sym.functions / BINARY_FUNCTIONS) * 100);
  return {
    functions: group(sym.functions),
    globals: group(sym.globals),
    'functions-pct': String(pct),
    'binary-functions': group(BINARY_FUNCTIONS),
    'arms-reproduced': group(arms.reproduced),
    'arms-missing': group(arms.missing),
    'arms-live': group(arms.live),
    'arms-dead': group(arms.dead),
    'arms-inventions': group(arms.inventions),
    'arms-pct': String(arms.pct),
    'arms-groups': group(arms.groups),
    'arms-groups-done': group(arms.groupsDone),
    'gesture-kinds': group(arms.kinds),
    'arms-kinded': group(arms.kinded),
    shells: group(shells),
    'map-draws': group(mapDraws.total),
    'map-draws-live': group(mapDraws.live),
    'map-draws-ours': group(mapDraws.ours),
    'map-draws-pct': String(mapDraws.pct),
    'draws-screens': group(draws.screens),
    'draws-original': group(draws.original),
    'draws-ours': group(draws.ours),
    'draws-missing': group(draws.missing),
    'draws-inventions': group(draws.invented),
    'draws-pct': String(draws.pct),
    'draws-real': group(draws.real),
    'draws-placeholder': group(draws.placeholder),
    'draws-real-pct': String(draws.realPct),
    'draws-literals': group(draws.literals),
  };
}

// ---- printing --------------------------------------------------------------

// `tools/pm/work.js` requires `fromArms`; a second copy of the counting rule
// there would be the duplicate-rule failure `docs/agents.md` records twice.
if (require.main !== module) {
  module.exports = { fromArms };
  return;
}

const values = figures();
const width = Math.max(...Object.keys(values).map(k => k.length));
for (const [name, value] of Object.entries(values)) console.log(`${name.padEnd(width)}  ${value}`);
