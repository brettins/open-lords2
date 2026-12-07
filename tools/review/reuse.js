#!/usr/bin/env node
// Does it already exist here? docs/agents.md *One fact, one definition* (#120).
//
//   node tools/review/reuse.js <base>          the const/static/fn the diff against <base> touches
//   node tools/review/reuse.js --tree          the whole workspace: the backlog and its counts
//   node tools/review/reuse.js <base> --open   also open PRs that define the same names, and their
//                                              geometry lines when the diff has one (needs gh)
//
// One line per pair, `file:line name | file:line name | reason`, then one count line.
// Reasons: `cites <address or group>` (the doc comment's first two lines), `same name and
// type`, `same body` (comments and whitespace stripped, four lines or more). A `geometry`
// line is arithmetic on the canvas or frame width outside OWNERS. The script lists; the
// `reuse-check` agent rules each pair duplicate, wrapper or two facts.

'use strict';

const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const OWNERS = ['crates/l2-view/src/canvas.rs', 'crates/l2-game/src/input.rs'];
const TEST = /(^|\/)(tests?|examples|benches)(\/|\.rs$)|_tests?\.rs$|tests_part|test_support/;
const SRC = /^crates\/[^/]+\/src\/.+\.rs$/;
const VIS = String.raw`(?:pub(?:\([^)]*\))?\s+)?`;
const FN = new RegExp(String.raw`^\s*${VIS}(?:(?:const|unsafe|async)\s+)*fn\s+(\w+)`);
const DATA = new RegExp(String.raw`^\s*${VIS}(const|static)\s+(?:mut\s+)?([A-Za-z_]\w*)\s*:\s*([^=;]*)(?:=\s*(.*))?`);
const ADDRESS = /0x00[0-9A-Fa-f]{6}/;
const GROUP = /L2\.eng`?\s+groups?\s+`?(0x[0-9A-Fa-f]+|\d+)/;
const WIDTH = String.raw`(?:WIDTH|CANVAS_W|frame_w|640|480)`;
const GEOMETRY = new RegExp(String.raw`[-+*/]\s*\(?(?:\w+::)*${WIDTH}\b|\b${WIDTH}\b(?:\s+as\s+\w+)?\)?\s*[-+*/](?!=)`);

const code = (l) => l.replace(/\/\/.*$/, '').replace(/'(\\.|[^'\\])'/g, "''").replace(/"([^"\\]|\\.)*"/g, '""');
const squash = (s) => s.replace(/\s+/g, '');

// The citation a definition carries: the fact the item is, not one it mentions further down.
function citation(doc) {
  const first = doc.slice(0, 2).join(' ');
  const a = first.match(ADDRESS);
  if (a) return a[0].toLowerCase();
  const g = first.match(GROUP);
  return g ? `L2.eng group ${Number(g[1])}` : null;
}

// One file's definitions and its geometry lines. `rel` is the repo-relative path.
function parse(rel, text) {
  const lines = text.replace(/\r/g, '').split('\n');
  const test = TEST.test(rel) || !SRC.test(rel);
  const defs = [], geometry = [];
  let doc = [], docStart = 0, inTest = test;
  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i], s = raw.trim();
    if (s.includes('#[cfg(test)]')) inTest = true;
    if (s.startsWith('///')) { if (!doc.length) docStart = i; doc.push(s); continue; }
    if (s.startsWith('#[')) continue;
    const c = code(raw);
    if (!inTest && !OWNERS.includes(rel) && !s.startsWith('//') && GEOMETRY.test(c)) geometry.push({ file: rel, line: i + 1, text: s });
    const f = c.match(FN), d = f ? null : c.match(DATA);
    if (f || d) {
      const def = { file: rel, line: i + 1, from: (doc.length ? docStart : i) + 1, test: inTest, cite: citation(doc) };
      let depth = 0, started = false, end = i;
      const body = [];
      for (let j = i; j < lines.length; j++) {
        const cl = code(lines[j]);
        for (const ch of cl) { if ('{[('.includes(ch)) depth++; else if ('}])'.includes(ch)) depth--; if (ch === '{') started = true; }
        body.push(cl.trim()); end = j;
        if (f ? (started && depth <= 0) || (!started && depth <= 0 && /;\s*$/.test(cl)) : depth <= 0 && /;\s*$/.test(cl)) break;
      }
      def.to = end + 1;
      if (f && started) {
        const all = body.join(' '), open = all.indexOf('{');
        Object.assign(def, { kind: 'fn', name: f[1], type: squash(all.slice(all.indexOf(f[1]) + f[1].length, open)),
          body: squash(all.slice(open)), size: body.slice(1, -1).filter(Boolean).length });
        defs.push(def);
      } else if (d) {
        const all = body.join(' ');
        Object.assign(def, { kind: 'data', name: d[2], type: squash(d[3]), value: squash(all.slice(all.indexOf('=') + 1)) });
        defs.push(def);
      }
    }
    doc = [];
  }
  return { defs, geometry };
}

// Groups of definitions that may be one fact, each with its reason.
function groups(defs) {
  const by = new Map();
  const put = (key, reason, d) => { if (!by.has(key)) by.set(key, { reason, defs: [] }); by.get(key).defs.push(d); };
  for (const d of defs) {
    if (!d.test && d.cite) put(`cite|${d.kind}|${d.cite}`, `cites ${d.cite}`, d);
    if (!d.test && !/\bself\b|\bSelf\b/.test(d.type.replace(/\W/g, ' '))) put(`name|${d.kind}|${d.name}|${d.type}`, 'same name and type', d);
    if (d.kind === 'fn' && d.size >= 4) put(`body|${d.body}`, 'same body', d);
  }
  return [...by.values()].filter((g) => g.defs.length > 1 && g.defs.some((d) => !d.test));
}

const at = (d) => `${d.file}:${d.line} ${d.name}`;
const order = (a, b) => (a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line);

// Pairs as lines. With `picked`, each picked definition against every other member of its
// groups; without, each member against the group's first, so a group of n prints n - 1 lines.
function report(defs, geometry, picked) {
  const pairs = new Map(), counts = { cites: 0, 'same name and type': 0, 'same body': 0 };
  for (const g of groups(defs)) {
    const members = g.defs.slice().sort(order);
    const left = picked ? members.filter((d) => picked(d)) : [members[0]];
    for (const a of left) for (const b of members) {
      if (a === b) continue;
      const [x, y] = [a, b].sort(order), key = `${at(x)} | ${at(y)}`;
      if (!pairs.has(key)) pairs.set(key, new Set());
      pairs.get(key).add(g.reason);
    }
  }
  const out = [...pairs.keys()].sort().map((k) => `${k} | ${[...pairs.get(k)].sort().join('; ')}`);
  for (const reasons of pairs.values()) for (const r of reasons) counts[r.startsWith('cites') ? 'cites' : r]++;
  const geo = geometry.slice().sort(order);
  for (const g of geo) out.push(`${g.file}:${g.line} | geometry | ${g.text.slice(0, 100)}`);
  out.push(`reuse: ${pairs.size} pairs (${counts.cites} cite one address or group, ${counts['same name and type']} same name and type, ${counts['same body']} same body), ${geo.length} geometry`);
  return out;
}

function walk(dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name === 'target' || e.name.startsWith('.')) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out); else if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
}

// Added line numbers per file, from `git diff -U0`.
function added(diff) {
  const by = {};
  let file = null;
  for (const l of diff.split('\n')) {
    let m;
    if ((m = l.match(/^\+\+\+ (?:b\/)?(.+)$/))) file = m[1] === '/dev/null' ? null : m[1];
    else if (file && (m = l.match(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/))) {
      const n = m[2] === undefined ? 1 : Number(m[2]);
      for (let i = 0; i < n; i++) (by[file] ||= new Set()).add(Number(m[1]) + i);
    }
  }
  return by;
}

// Open PRs whose diff adds a definition one of `names` already has, and, when the diff
// has geometry of its own (`geo`), their geometry lines.
function open(root, names, geo) {
  const gh = (...a) => execFileSync('gh', a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  const out = [];
  for (const pr of names.size || geo ? JSON.parse(gh('pr', 'list', '--json', 'number', '--limit', '100')) : []) {
    let file = null, n = 0;
    for (const l of gh('pr', 'diff', String(pr.number)).split('\n')) {
      let m;
      if ((m = l.match(/^\+\+\+ b\/(.+)$/))) file = m[1];
      else if ((m = l.match(/^@@ -\S+ \+(\d+)/))) n = Number(m[1]) - 1;
      else if (l.startsWith('+')) {
        n++;
        const c = code(l.slice(1)), d = c.match(FN) || c.match(DATA), name = d && (d[2] || d[1]);
        if (!file || !SRC.test(file) || TEST.test(file)) continue;
        if (name && names.has(name)) out.push(`#${pr.number} ${file}:${n} ${name} | open pull request defines the same name`);
        if (geo && !OWNERS.includes(file) && GEOMETRY.test(c)) out.push(`#${pr.number} ${file}:${n} | geometry in an open pull request | ${c.trim().slice(0, 100)}`);
      } else if (!l.startsWith('-')) n++;
    }
  }
  return out.sort();
}

function main(argv) {
  const flags = argv.filter((a) => a.startsWith('--')), base = argv.find((a) => !a.startsWith('--'));
  const tree = flags.includes('--tree');
  if (!tree && !base) { console.error('usage: node tools/review/reuse.js <base> [--open] | --tree'); process.exit(2); }
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const defs = [], geometry = [];
  for (const p of walk(path.join(root, 'crates'))) {
    const r = parse(path.relative(root, p).split(path.sep).join('/'), fs.readFileSync(p, 'utf8'));
    defs.push(...r.defs); geometry.push(...r.geometry);
  }
  if (tree) return console.log(report(defs, geometry).join('\n'));
  const from = execFileSync('git', ['merge-base', base, 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
  const lines = added(execFileSync('git', ['diff', '-U0', from, '--', 'crates'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }));
  const hit = (file, a, b) => { for (const n of lines[file] || []) if (n >= a && n <= b) return true; return false; };
  const picked = (d) => !d.test && SRC.test(d.file) && hit(d.file, d.from, d.to);
  const geo = geometry.filter((g) => hit(g.file, g.line, g.line));
  const out = report(defs, geo, picked);
  if (flags.includes('--open')) out.splice(-1, 0, ...open(root, new Set(defs.filter(picked).map((d) => d.name)), geo.length > 0));
  console.log(out.join('\n'));
}

if (require.main === module) main(process.argv.slice(2));
module.exports = { parse, groups, report, added, open };
