#!/usr/bin/env node
// Block `git push` per docs/agents.md *Before a push*:
//
//   main or master        never pushed to, deleted, or reached by --all/--mirror
//   release/v*            made from a commit on main, then changed by pull request only (C419)
//   the branch            cites an issue: `area/<N>-what` in its name, `Refs #N`,
//                         `Fixes #N`, `for #N` or `(#N)` in a commit since origin/main, or
//                         `Issue: none <reason>`
//   crates/*/src, non-test .rs   an oracle-check record in docs/oracle-checks/*.json
//   any source file              a code-review marker from tools/review/mark.js code
//   every push with commits      a green `cargo test -p l2-testkit` at the pushed tip,
//                                recorded by tools/review/mark.js testkit (#231)
//
// Commits already in origin/main or an origin/release/v* are never asked for, and a merge only for
// what it resolved. A record or marker at commit R covers every commit up to
// R, and after a rebase every commit whose patch-id matches one of them. A
// commit may instead carry the trailer
// `Oracle-check: skip <reason>` or `Code-review: skip <reason>`, which stays in
// the public history. Exit 2 blocks the call and sends stderr to the model.

'use strict';

const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const BEHAVIOUR = (f) =>
  /^crates\/[^/]+\/src\/.+\.rs$/.test(f) &&
  !/(^|\/)tests?(\/|\.rs$)|_tests?\.rs$|tests_part|test_support/.test(f);
const CODE = (f) =>
  /\.(rs|js|mjs|cjs|ts|ps1|py|sh|toml|ya?ml)$/.test(f) && !f.startsWith('docs/');

function git(cwd, ...args) {
  return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
}
function tryGit(cwd, ...args) {
  try { return git(cwd, ...args); } catch { return null; }
}
const lines = (s) => (s ? s.split('\n').filter(Boolean) : []);

const { shellDir, startDir, unquote, word, START } = require('./shell-dir');

const VALUED = /^(-o|--push-option|--receive-pack|--exec)$/;
const DYNAMIC = /[$`]/;
const short = (ref) => (ref || '').replace(/^refs\/heads\//, '');

// `git push [remote] [refspec…]`: per refspec, the tip sent, the remote ref it
// lands on, and that ref's branch name. A bare push asks git for @{push}.
function pushWords(args) {
  const words = [];
  let repo = null;
  const toks = args.trim().split(/\s+/).filter(Boolean).map((t) => t.replace(/['"\\]/g, ''));
  for (let i = 0; i < toks.length; i++) {
    const rep = /^--repo=(.+)$/.exec(toks[i]);
    if (rep) repo = rep[1];
    else if (toks[i] === '--repo') repo = toks[++i];
    else if (VALUED.test(toks[i])) i++;
    else if (/^\d*[<>]/.test(toks[i])) i += /^\d*[<>]+&?$/.test(toks[i]) ? 1 : 0;
    else if (!toks[i].startsWith('-')) words.push(toks[i]);
  }
  return { words: repo ? [repo, ...words] : words };
}

function targets(repo, args) {
  const [remote, ...specs] = pushWords(args).words;
  const current = tryGit(repo, 'symbolic-ref', '--short', '-q', 'HEAD');
  if (specs.length === 0 && /\s--tags\b/.test(' ' + args)) return [];
  if (!remote || specs.length === 0) {
    const pushRef = tryGit(repo, 'rev-parse', '--abbrev-ref', '--symbolic-full-name', '@{push}');
    const merge = current && tryGit(repo, 'config', `branch.${current}.merge`);
    const dest = pushRef ? pushRef.replace(/^[^/]+\//, '') : merge ? short(merge) : current;
    const up = tryGit(repo, 'rev-parse', '--verify', '-q', '@{push}') || tryGit(repo, 'rev-parse', '--verify', '-q', '@{u}');
    return [{ tip: 'HEAD', up, dest, deletion: false }];
  }
  if (/\s(--delete|-d)\b/.test(' ' + args)) {
    return specs.map((spec) => ({ tip: 'HEAD', up: null, dest: short(spec), deletion: true }));
  }
  return specs.map((spec) => {
    const [src, dst] = spec.replace(/^\+/, '').split(':');
    const dest = short(dst || (src === 'HEAD' ? current : src));
    const up = tryGit(repo, 'rev-parse', '--verify', '-q', `refs/remotes/${remote}/${dest}`);
    return { tip: src || 'HEAD', up, dest, deletion: spec.includes(':') && !src };
  });
}

function span(repo, t) {
  const up = t.up || tryGit(repo, 'rev-parse', '--verify', '-q', 'origin/main');
  const tip = tryGit(repo, 'rev-parse', '--verify', '-q', `${t.tip}^{commit}`);
  if (!up || !tip) return null;
  const base = tryGit(repo, 'merge-base', tip, up);
  const main = tryGit(repo, 'rev-parse', '--verify', '-q', 'refs/remotes/origin/main');
  const commits = lines(base
    ? git(repo, 'rev-list', '--reverse', `${base}..${tip}`, '--not', ...(main ? [main] : []), '--remotes=origin/release/v*')
    : git(repo, 'rev-list', '--reverse', tip, '--not', '--remotes'));
  return { base, tip, commits, dest: t.dest, exists: !!t.up };
}

// A merge touches only what it resolved: `--cc` drops every hunk taken whole
// from one parent, so merging main in shows nothing unless a conflict was edited.
function touched(repo, c) {
  if (!tryGit(repo, 'rev-parse', '-q', '--verify', `${c}^2`)) {
    return lines(git(repo, 'diff-tree', '--root', '--no-commit-id', '--name-only', '-r', c));
  }
  const cc = execFileSync('git', ['-c', 'core.quotepath=false', 'diff-tree', '--cc', '--no-commit-id', '-r', c], { cwd: repo, encoding: 'utf8', maxBuffer: 1 << 28 });
  return [...cc.matchAll(/^diff --(?:cc|combined) (.+)$/gm)].map((m) => unquote(m[1]));
}

function patchId(repo, c) {
  const diff = execFileSync('git', ['show', '--format=', c], { cwd: repo, encoding: 'utf8', maxBuffer: 1 << 28 });
  const out = execFileSync('git', ['patch-id', '--stable'], { cwd: repo, input: diff, encoding: 'utf8' });
  return out.split(' ')[0] || null;
}
const trailer = (repo, c, key) =>
  new RegExp(`^${key}:[ \\t]*skip[ \\t]+\\S`, 'mi').test(git(repo, 'log', '-1', '--format=%B', c));
const isAncestor = (repo, a, b) => tryGit(repo, 'merge-base', '--is-ancestor', a, b) !== null;

// A review at R counts if R was pushed with these commits (ancestry), or if R
// was rebased away and its own commits' patch-ids survive.
function uncovered(repo, r, reviews, needing) {
  const live = reviews.filter(Boolean);
  const pushed = live.filter((x) => isAncestor(repo, x, r.tip) && !(r.base && isAncestor(repo, x, r.base)));
  const left = needing.filter((c) => !pushed.some((x) => isAncestor(repo, c, x)));
  if (left.length === 0) return left;
  const patches = new Set();
  for (const x of live.filter((y) => !isAncestor(repo, y, r.tip))) {
    const mb = tryGit(repo, 'merge-base', x, r.tip);
    for (const c of lines(tryGit(repo, 'rev-list', mb ? `${mb}..${x}` : x) || '').slice(0, 200)) patches.add(patchId(repo, c));
  }
  return patches.size ? left.filter((c) => !patches.has(patchId(repo, c))) : left;
}

// Committed records only: a record the push does not carry does not count.
function oracleRecords(repo, tip) {
  return lines(tryGit(repo, 'ls-tree', '--name-only', tip, 'docs/oracle-checks/') || '')
    .filter((f) => f.endsWith('.json'))
    .map((f) => {
      try { return tryGit(repo, 'rev-parse', '--verify', '-q', JSON.parse(git(repo, 'show', `${tip}:${f}`)).reviewed + '^{commit}'); }
      catch { return null; }
    });
}

function codeMarkers(repo) {
  const dir = path.join(path.resolve(repo, git(repo, 'rev-parse', '--git-common-dir')), 'l2-reviews');
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).map((f) => /^code-([0-9a-f]{40})\.json$/.exec(f)).filter(Boolean).map((m) => m[1]);
}

// #231: all 8 red CI runs of 80 failed on tests that read the tree, 9 of 10 failures in l2-testkit.
function testkit(repo, r) {
  if (!r.commits.length || tryGit(repo, 'cat-file', '-e', `${r.tip}:crates/l2-testkit/Cargo.toml`) === null) return [];
  const dir = path.join(path.resolve(repo, git(repo, 'rev-parse', '--git-common-dir')), 'l2-reviews');
  if (fs.existsSync(path.join(dir, `testkit-${r.tip}.json`))) return [];
  return [`  ${r.tip.slice(0, 9)} ${git(repo, 'log', '-1', '--format=%s', r.tip)}  (needs an l2-testkit run)`];
}

const CITES = /\b(?:fix(?:e[sd])?|close[sd]?|resolve[sd]?|refs?|issue|see|for|part of)[ \t]*:?[ \t]*#\d+\b|\(#\d+\)|\bGH-\d+\b|github\.com\/\S+\/issues\/\d+|^Issue:[ \t]*none[ \t]+\S/im;
const BRANCH = /(^|\/)(?!(?:19|20)\d\d-\d\d-)\d{1,5}-|#\d+\b|\bGH-\d+\b/;
function citesIssue(repo, r) {
  if (BRANCH.test(r.dest || '')) return true;
  const main = tryGit(repo, 'rev-parse', '--verify', '-q', 'origin/main');
  const base = main && tryGit(repo, 'merge-base', r.tip, main);
  const all = base ? lines(git(repo, 'rev-list', `${base}..${r.tip}`, '--not', '--remotes=origin/release/v*')) : r.commits;
  return all.some((c) => CITES.test(git(repo, 'log', '-1', '--format=%B', c)));
}

function gate(repo, r, kind, needs, reviews, key) {
  const needing = r.commits.filter((c) => touched(repo, c).some(needs) && !trailer(repo, c, key));
  if (needing.length === 0) return [];
  return uncovered(repo, r, reviews, needing).map((c) => `  ${c.slice(0, 9)} ${git(repo, 'log', '-1', '--format=%s', c)}  (needs ${kind})`);
}

const DIR = String.raw`"[^"]+"|'[^']+'|[^\s;&|)]+`;
const GIT_OPT = String.raw`(?:-C\s+(?:${DIR})|-c\s+\S+|--(?:git-dir|work-tree|namespace|exec-path)(?:=\S*|\s+\S+)|-{1,2}(?![cC](?![\w-])|(?:git-dir|work-tree|namespace|exec-path)(?![\w-]))[A-Za-z][\w-]*(?:=\S*)?)`;
const WRAP = String.raw`(?:(?:command|exec|builtin|time|env|sudo|nohup|nice|timeout|stdbuf)\s+(?:(?:-\S+|\d+[smhd]?)\s+)*)*`;
const ASSIGN = String.raw`(?:\w+=(?:"[^"]*"|'[^']*'|(?!['"])\S*)[ \t]+)*`;
const PUSH = new RegExp(`${START}${ASSIGN}${WRAP}${ASSIGN}(?:\\S*/)?git\\s+((?:${GIT_OPT}\\s+)*?)push\\b([^;&|)\\n]*)`, 'g');
const C_DIR = new RegExp(`-C\\s+(${DIR})`, 'g');
// Issue #141. Ablation: this pattern; the two bash -c cd.sh cases want 2.
const GIT_PUSH = String.raw`\bgit\s+(?:(?:-[Cc]|--git-dir|--work-tree)\s+\S+\s+|-\S+\s+)*push\b`;
const SHELL_C = new RegExp(String.raw`\b(?:ba|z|da|k|c)?sh\s+(?:-\w+\s+)*-\w*c\s+(?:'[^']*${GIT_PUSH}|"[^"]*${GIT_PUSH})`);

function main(raw, from) {
  const command = raw.replace(/\\\n/g, ' ');
  if (SHELL_C.test(command)) {
    process.stderr.write(
      'Blocked: a push inside `bash -c` or `sh -c` cannot read its directory or branch, so it cannot be checked (docs/agents.md *Before a push*).\n' +
        'Run it directly:   cd /abs/path/to/repository && git push\n'
    );
    return 2;
  }
  return Math.max(0, ...[...command.matchAll(PUSH)].map((m) => pushCheck(command, from, m)));
}

function pushCheck(command, from, m) {
  const [whole, opts, args] = m;
  if (/--dry-run|(^|\s)-n(\s|$)/.test(args)) return 0;
  const dir = [...opts.matchAll(C_DIR)].reduce((d, c) => path.resolve(d, word(c[1])), shellDir(command, m.index, from));
  const repo = tryGit(dir, 'rev-parse', '--show-toplevel');
  // Issue #39. Ablation: this block; four cd.sh cases want 2.
  if (!repo) {
    process.stderr.write(
      `Blocked: no git repository at ${dir}, so this push cannot be checked (docs/agents.md *Before a push*).\n` +
        "The hook reads the command before the shell runs it: $VARs stay unexpanded. Give the repository's absolute path:\n" +
        '    cd /abs/path/to/repository && git push\n' +
        '    git -C /abs/path/to/repository push\n'
    );
    return 2;
  }
  const ts = targets(repo, args);
  // Issue #259. Ablation: this block; the cd.sh cases with a $ or backtick word want 2.
  if (pushWords(args).words.some((w) => DYNAMIC.test(w))) {
    process.stderr.write(
      'Blocked: a refspec built from a shell variable or a command cannot be checked, because the hook reads the command before the shell expands it (docs/agents.md *Before a push*).\n' +
        'Write the branch name out:   git push origin HEAD:<branch>\n'
    );
    return 2;
  }
  const protectedBranch = (d) => /^(main|master)$/.test(d || '');
  const spans = ts.filter((t) => !t.deletion).map((t) => span(repo, t)).filter(Boolean);
  if (/\s--(all|mirror)\b/.test(whole) || ts.some((t) => t.deletion && protectedBranch(t.dest)) ||
      spans.some((r) => r.commits.length && protectedBranch(r.dest))) {
    process.stderr.write(
      'Blocked: our own work does not go to main directly (docs/agents.md *Before a push*).\n\n' +
        'Push a branch from a worktree of your own and open a pull request:\n' +
        '    git worktree add -b <topic> <path> origin/main    (other agents share this checkout)\n' +
        '    git push -u origin <topic>\n' +
        '    gh pr create --title "..." --body-file <reviewed file>\n' +
        'Commits already made on main: cherry-pick them in the worktree.\n'
    );
    return 2;
  }
  const releaseBranch = (d) => /^release\//.test(d || '');
  if (ts.some((t) => t.deletion && releaseBranch(t.dest)) || spans.some((x) => releaseBranch(x.dest) && (x.exists || x.commits.length))) {
    process.stderr.write(
      'Blocked: a release branch is cut from main once, then changes only by pull request, and is never deleted (docs/releases/README.md).\n' +
        '    git push origin origin/main:refs/heads/release/v<x.y.z>     (the cut)\n' +
        '    git worktree add -b <topic> <path> origin/release/v<x.y.z>  (a fix; its pull request has that branch as its base)\n'
    );
    return 2;
  }
  const r = spans.find((x) => x.commits.length);
  if (!r) return 0;
  const uncited = spans.filter((x) => x.commits.length && !citesIssue(repo, x));
  if (uncited.length) {
    process.stderr.write(
      `Blocked: no issue cited by ${uncited.map((x) => x.dest || 'this branch').join(', ')} ` +
        '(docs/agents.md *Before a push*). File the issue first, then either\n' +
        '    name the branch with it:          git branch -m <area>/<N>-<what>\n' +
        '    or cite it in any commit since origin/main, a new one included:   Refs #<N>  /  Fixes #<N>\n' +
        'For work with no issue, put this line in a commit message:   Issue: none <reason>\n'
    );
    return 2;
  }
  const missing = spans.flatMap((x) => [
    ...gate(repo, x, 'an oracle check', BEHAVIOUR, oracleRecords(repo, x.tip), 'Oracle-check'),
    ...gate(repo, x, 'a code review', CODE, codeMarkers(repo), 'Code-review'),
    ...testkit(repo, x),
  ]);
  if (missing.length === 0) return 0;
  process.stderr.write(
    'Blocked: this push sends commits nobody has reviewed or tested (docs/agents.md *Before a push*).\n\n' +
      missing.join('\n') + '\n\n' +
      'A rebase keeps reviews whose patch is unchanged; a commit that changed needs reviewing again.\n' +
      'Oracle check (game behaviour): run the oracle-check agent on a branch at the tip with base ' +
      `${r.base ? r.base.slice(0, 9) : "none (new history)"}; it writes docs/oracle-checks/<branch>.json. Fix or file each mismatch, commit the record.\n` +
      'Code review: run the standards-reviewer agent over the same range, fix or file what it finds, then\n' +
      '    node tools/review/mark.js code --findings <n> --summary "<what you fixed or filed>"\n' +
      'l2-testkit run: at the tip you push, in its own call (it runs the tests and records a pass):\n' +
      '    node tools/review/mark.js testkit\n' +
      'A commit that needs neither review (a pure move, a rename, a revert) says so in its message:\n' +
      '    Oracle-check: skip <reason>      Code-review: skip <reason>\n'
  );
  return 2;
}

let input = '';
process.stdin.on('data', (c) => (input += c));
process.stdin.on('end', () => {
  let command = '';
  let from;
  try {
    const parsed = JSON.parse(input.replace(/^﻿/, ''));
    command = (parsed.tool_input || {}).command || '';
    from = startDir(parsed);
  } catch (e) {
    process.stderr.write(`push-gate: could not read the tool call (${e.message}); allowing.\n`);
    process.exit(0);
  }
  try {
    process.exit(main(command, from));
  } catch (e) {
    process.stderr.write(`push-gate: ${e.message}; allowing.\n`);
    process.exit(0);
  }
});
