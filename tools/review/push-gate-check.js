#!/usr/bin/env node
// Scripted check of .claude/hooks/push-gate.js against a throwaway repo:
// merging origin/main into a pushed PR branch flags only the branch's own
// commits. Also `cd <repo>; …` in push-gate and copy-gate.
// `node tools/review/push-gate-check.js [hook]`; exit 1 on a mismatch.

'use strict';

const { execFileSync, spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const hook = path.resolve(process.argv[2] || path.join(__dirname, '../../.claude/hooks/push-gate.js'));
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'push-gate-'));
const env = { ...process.env, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t', GIT_CONFIG_GLOBAL: '/dev/null' };
const repo = path.join(tmp, 'work');
const git = (...a) => execFileSync('git', a, { cwd: repo, env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
const write = (f, s) => { fs.mkdirSync(path.dirname(path.join(repo, f)), { recursive: true }); fs.writeFileSync(path.join(repo, f), s); };
const commit = (f, s, msg) => { write(f, s); git('add', '-A'); git('commit', '-qm', msg); };

function flagged(args, viaCd) {
  const command = viaCd ? `cd ${repo}; git push ${args}` : `git -C "${repo}" push ${args}`;
  const input = JSON.stringify({ tool_input: { command } });
  const r = spawnSync('node', [hook], { input, env, encoding: 'utf8' });
  if (/^push-gate:/m.test(r.stderr) || ![0, 2].includes(r.status)) throw new Error(`hook failed: ${r.stderr}`);
  if (/^Blocked: no issue/m.test(r.stderr)) throw new Error(`blocked before the review gates: ${r.stderr}`);
  return [...new Set([...r.stderr.matchAll(/^ {2}[0-9a-f]{9} (.+?) {2}\(needs/gm)].map((m) => m[1]))].sort();
}

function asksTestkit(args) {
  const r = spawnSync('node', [hook], { env, encoding: 'utf8',
    input: JSON.stringify({ tool_input: { command: `git -C "${repo}" push ${args}` } }) });
  if (/^push-gate:/m.test(r.stderr) || ![0, 2].includes(r.status)) throw new Error(`hook failed: ${r.stderr}`);
  if (/^Blocked: no issue/m.test(r.stderr)) throw new Error(`blocked before the review gates: ${r.stderr}`);
  if (r.status !== 2) throw new Error(`the push checked nothing: ${args}`);
  return /\(needs an l2-testkit run\)/.test(r.stderr);
}

let failed = 0;
function expect(name, got, want) {
  const ok = JSON.stringify(got) === JSON.stringify([...want].sort());
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : `\n     got  ${JSON.stringify(got)}\n     want ${JSON.stringify(want)}`}`);
}

try {
  execFileSync('git', ['init', '-q', '--bare', '-b', 'main', path.join(tmp, 'origin.git')], { env });
  execFileSync('git', ['clone', '-q', path.join(tmp, 'origin.git'), repo], { env, stdio: 'ignore' });
  commit('crates/a/src/lib.rs', 'fn a() {}\n', 'init');
  git('push', '-q', 'origin', 'main');

  git('checkout', '-qb', '1-pr');
  commit('crates/a/src/pr.rs', 'fn pr() {}\n', 'pr: own work');
  expect('new branch flags its own commit', flagged('-u origin 1-pr'), ['pr: own work']);
  expect('`cd <repo>;` finds the repo', flagged('-u origin 1-pr', true), ['pr: own work']);

  const copyGate = path.join(path.dirname(hook), 'copy-gate.js');
  const posted = () => spawnSync('node', [copyGate], { env, encoding: 'utf8',
    input: JSON.stringify({ tool_input: { command: `cd ${repo}; gh pr create --title t --body-file body.md` } }) }).status;
  write('body.md', 'body\n');
  expect('copy-gate: unmarked body is blocked', [posted()], [2]);
  const sha = require('crypto').createHash('sha256').update('body\n').digest('hex');
  fs.mkdirSync(path.join(repo, '.git/l2-reviews'), { recursive: true });
  fs.writeFileSync(path.join(repo, `.git/l2-reviews/copy-${sha}.json`), '{}');
  expect('copy-gate: `cd <repo>;` finds the mark', [posted()], [0]);
  fs.rmSync(path.join(repo, 'body.md'));
  git('push', '-qu', 'origin', '1-pr');

  commit('crates/l2-testkit/Cargo.toml', '[package]\n', 'pr: adds l2-testkit');
  expect('a tree with l2-testkit asks for its run', [asksTestkit('origin 1-pr')], [true]);
  fs.writeFileSync(path.join(repo, `.git/l2-reviews/testkit-${git('rev-parse', 'HEAD')}.json`), '{}');
  expect('a testkit mark at the tip answers it', [asksTestkit('origin 1-pr')], [false]);
  commit('docs/bugs.md', 'prose\n', 'pr: prose only');
  expect('a prose-only commit on top asks again', [asksTestkit('origin 1-pr')], [true]);
  git('reset', '-q', '--hard', 'HEAD~2');

  git('checkout', '-q', 'main');
  commit('crates/a/src/main.rs', 'fn m() {}\n', 'main: direct');
  git('checkout', '-qb', 'other');
  commit('crates/a/src/other.rs', 'fn o() {}\n', 'other: work');
  git('checkout', '-q', 'main');
  git('merge', '-q', '--no-ff', 'other', '-m', 'Merge pull request #65');
  commit('crates/a/src/lib.rs', 'fn a() { 1 }\n', 'main: edits lib');
  git('push', '-q', 'origin', 'main');

  git('checkout', '-q', '1-pr');
  git('merge', '-q', '--no-edit', 'origin/main');
  expect('clean merge of main flags nothing', flagged('origin 1-pr'), []);

  commit('crates/a/src/pr.rs', 'fn pr() { 2 }\n', 'pr: after merge');
  expect('own commit after the merge is flagged, main is not', flagged('origin 1-pr'), ['pr: after merge']);
  git('push', '-q', 'origin', '1-pr');

  git('checkout', '-q', 'main');
  commit('crates/a/src/lib.rs', 'fn a() { 3 }\n', 'main: conflicts');
  git('push', '-q', 'origin', 'main');
  git('checkout', '-q', '1-pr');
  commit('crates/a/src/lib.rs', 'fn a() { 4 }\n', 'pr: conflicts');
  git('push', '-q', 'origin', '1-pr');
  try { git('merge', '-q', '--no-edit', 'origin/main'); } catch { /* conflict expected */ }
  write('crates/a/src/lib.rs', 'fn a() { 34 }\n');
  git('add', '-A');
  git('commit', '-qm', 'pr: resolve main');
  expect('merge with a conflict resolution is flagged', flagged('origin 1-pr'), ['pr: resolve main']);

  // C419. Ablation: the releaseBranch block in pushCheck, each of its three conditions, and
  // `--remotes=origin/release/v*` in span and in citesIssue.
  const release = (args) => {
    const r = spawnSync('node', [hook], { env, encoding: 'utf8', input: JSON.stringify({ tool_input: { command: `git -C "${repo}" push ${args}` } }) });
    return r.status === 0 ? 'allowed' : /^Blocked: a release branch/.test(r.stderr) ? 'blocked' : /^Blocked: no issue/.test(r.stderr) ? 'uncited' : r.stderr;
  };
  expect('a release branch is cut from main', [release('origin origin/main:refs/heads/release/v1.0.0')], ['allowed']);
  expect('a cut that carries unmerged work is blocked', [release('origin 1-pr:refs/heads/release/v1.0.0')], ['blocked']);
  git('push', '-q', 'origin', 'origin/main:refs/heads/release/v1.0.0');
  expect('cutting it again is blocked', [release('-f origin origin/main:refs/heads/release/v1.0.0')], ['blocked']);
  expect('deleting it is blocked', [release('origin :release/v1.0.0'), release('origin --delete release/v1.0.0')], ['blocked', 'blocked']);
  git('checkout', '-qb', 'landed', 'origin/release/v1.0.0');
  commit('crates/a/src/fix.rs', 'fn f() {}\n', 'release: fix (#2)');
  expect('a direct push to a release branch is blocked', [release('origin HEAD:release/v1.0.0')], ['blocked']);
  git('push', '-q', 'origin', 'HEAD:release/v1.0.0');
  git('checkout', '-qb', 'uncited');
  commit('crates/a/src/un.rs', 'fn u() {}\n', 'names no issue');
  expect('an issue cited on the release branch does not count for the next fix', [release('origin uncited')], ['uncited']);
  git('checkout', '-qb', '3-next', 'origin/release/v1.0.0');
  commit('crates/a/src/next.rs', 'fn n() {}\n', 'next: own work');
  expect('a branch from a release branch flags its own commit', flagged('-u origin 3-next'), ['next: own work']);
} finally {
  if (!process.env.KEEP) fs.rmSync(tmp, { recursive: true, force: true }); else console.log(tmp);
}
process.exit(failed ? 1 : 0);
