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
const DATA = new RegExp(String.raw`^\s*${VIS}(?:const|static)\s+(?:mut\s+)?([A-Za-z_]\w*)\s*:`);
const ITEM = /^\s*(?:pub\b|fn\b|const\b|static\b|impl\b|mod\b|struct\b|enum\b|trait\b|use\b|#\[|\/\/\/)/;
const ADDRESS = /0x(?:00)?(4[0-9A-Fa-f]{5})\b/;
const GROUP = /L2\.eng`?\s+groups?\s+`?(0x[0-9A-Fa-f]+|\d+)/;
const WIDTH = String.raw`(?:WIDTH|CANVAS_W|frame_w|640|480)`;
const GEOMETRY = new RegExp(String.raw`[-+*/]\s*\(?(?:\w+::)*${WIDTH}\b|\b${WIDTH}\b(?:\s+as\s+\w+)?\)?\s*[-+*/](?!=)`);

// A line with its strings emptied, then its comments cut: what is left is code.
const code = (l) => l.replace(/r(#*)".*?"\1/g, '""').replace(/"([^"\\]|\\.)*"/g, '""').replace(/'(\\.|[^'\\])'/g, "''")
  .replace(/\/\*.*?\*\//g, '').replace(/\/\/.*$/, '');
const squash = (s) => s.replace(/\s+/g, '');
const indent = (l) => l.length - l.trimStart().length;

// The citation a definition carries: the fact the item is, not one it mentions further down.
function citation(doc) {
  const first = doc.slice(0, 2).join(' ');
  const a = first.match(ADDRESS);
  if (a) return `0x00${a[1].toLowerCase()}`;
  const g = first.match(GROUP);
  return g ? `L2.eng group ${Number(g[1])}` : null;
}

// The item starting at line `i`: its code lines, its last line, whether a `{` opened.
// A string or comment `code` cannot read stops at the next item no deeper than this one.
function extent(lines, i, braced) {
  let depth = 0, started = false, end = i;
  const body = [];
  for (let j = i; j < lines.length; j++) {
    if (j > i && lines[j].trim() && indent(lines[j]) <= indent(lines[i]) && ITEM.test(lines[j])) break;
    const cl = code(lines[j]);
    for (const ch of cl) { if ('{[('.includes(ch)) depth++; else if ('}])'.includes(ch)) depth--; if (ch === '{') started = true; }
    body.push(cl.trim()); end = j;
    if (depth <= 0 && ((braced && started) || /;\s*$/.test(cl))) break;
  }
  return { body, end, started };
}

// One file's definitions and its geometry lines. `rel` is the repo-relative path.
function parse(rel, text) {
  const lines = text.replace(/\r/g, '').split('\n');
  const test = TEST.test(rel) || !SRC.test(rel);
  const defs = [], geometry = [];
  let doc = [], docStart = 0, cfgTest = false, testTo = -1;
  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i], s = raw.trim();
    if (s.includes('#[cfg(test)]')) cfgTest = true;
    if (s.startsWith('//') && !s.startsWith('//!')) { if (!doc.length) docStart = i; doc.push(s); continue; }
    if (s.startsWith('#[') || !s) continue;
    const c = code(raw);
    // `#[cfg(test)]` covers the one item under it, a `mod tests { … }` to its brace.
    if (cfgTest) { cfgTest = false; testTo = Math.max(testTo, extent(lines, i, /\{\s*$/.test(c)).end); }
    const inTest = test || i <= testTo;
    if (!inTest && !OWNERS.includes(rel) && GEOMETRY.test(c)) geometry.push({ file: rel, line: i + 1, text: s });
    const f = c.match(FN), d = f ? null : c.match(DATA);
    if (f || d) {
      const def = { file: rel, line: i + 1, from: (doc.length ? docStart : i) + 1, test: inTest, cite: citation(doc) };
      const { body, end, started } = extent(lines, i, !!f);
      const all = body.join(' ');
      def.to = end + 1;
      if (f && started) {
        const open = all.indexOf('{'), sig = all.match(/\bfn\s+\w+/);
        Object.assign(def, { kind: 'fn', name: f[1], type: squash(all.slice(sig.index + sig[0].length, open)),
          body: squash(all.slice(open)), size: body.slice(1, -1).filter(Boolean).length });
        defs.push(def);
      } else if (d) {
        // The type runs to the `=` outside brackets: `[u8; 4]` holds a `;`.
        const from = all.indexOf(':', all.indexOf(d[1])) + 1;
        let eq = from, depth = 0;
        for (; eq < all.length; eq++) { const ch = all[eq]; if ('[(<'.includes(ch)) depth++; else if ('])>'.includes(ch)) depth--; else if (ch === '=' && depth <= 0) break; }
        Object.assign(def, { kind: 'data', name: d[1], type: squash(all.slice(from, eq)), value: squash(all.slice(eq + 1)) });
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

// Open PRs, the branch's own aside, whose diff adds a definition one of `names` already
// has, and, when the diff has geometry of its own (`geo`), their geometry lines.
function open(root, names, geo) {
  const sh = (cmd, ...a) => execFileSync(cmd, a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
  if (!names.size && !geo) return [];
  const out = [];
  let prs, branch = '';
  try { branch = sh('git', 'rev-parse', '--abbrev-ref', 'HEAD').trim(); prs = JSON.parse(sh('gh', 'pr', 'list', '--json', 'number,headRefName', '--limit', '100')); }
  catch { return ['open pull requests | not read: gh pr list failed']; }
  for (const pr of prs) {
    if (pr.headRefName === branch || branch === `pr-${pr.number}`) continue;
    let diff;
    try { diff = sh('gh', 'pr', 'diff', String(pr.number)); } catch { out.push(`#${pr.number} | not read: gh pr diff failed`); continue; }
    let file = null, n = 0;
    for (const l of diff.split('\n')) {
      let m;
      if ((m = l.match(/^\+\+\+ b\/(.+)$/))) file = m[1];
      else if ((m = l.match(/^@@ -\S+ \+(\d+)/))) n = Number(m[1]) - 1;
      else if (l.startsWith('+')) {
        n++;
        const c = code(l.slice(1)), d = c.match(FN) || c.match(DATA), name = d && d[1];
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
  const lines = added(execFileSync('git', ['diff', '-U0', '--no-color', '--no-ext-diff', '--src-prefix=a/', '--dst-prefix=b/', from, '--', 'crates'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }));
  const hit = (file, a, b) => { for (const n of lines[file] || []) if (n >= a && n <= b) return true; return false; };
  const picked = (d) => !d.test && SRC.test(d.file) && hit(d.file, d.from, d.to);
  const geo = geometry.filter((g) => hit(g.file, g.line, g.line));
  const out = report(defs, geo, picked);
  if (flags.includes('--open')) out.splice(-1, 0, ...open(root, new Set(defs.filter(picked).map((d) => d.name)), geo.length > 0));
  console.log(out.join('\n'));
}

if (require.main === module) main(process.argv.slice(2));
module.exports = { parse, groups, report, added, open };
