// node --test tools/pm/issue-status.test.js
// tools/pm/issue-status.js and status.js: the PR body parser, the status plan, status.js's arguments. Each test names the line
// whose deletion turns it red.
'use strict';

const assert = require('node:assert');
const test = require('node:test');
const { parse, plan, byWhom } = require('./issue-status.js');
const { parseArgs, reviewLabel } = require('./status.js');

const R = 'brettins/open-lords2';
const nums = (s) => [...s].sort((a, b) => a - b);

// Ablation: the `^ref` test that picks `into`.
test('Fixes and Closes are fixes, Refs is refs', () => {
  const p = parse('Fixes #12\nCloses #13.\nRefs #14\nresolved #15', R);
  assert.deepStrictEqual(nums(p.fixes), [12, 13, 15]);
  assert.deepStrictEqual(nums(p.refs), [14]);
});

// Ablation: the `(?:[ \t]*(?:,|\band\b)[ \t]*)?)+` repeat in KEY.
test('a list after one keyword counts each number', () => {
  assert.deepStrictEqual(nums(parse('Refs #1, #2 and #3', R).refs), [1, 2, 3]);
});

// Ablation: the `for (const n of fixes) refs.delete(n)` line.
test('an issue both fixed and referenced is fixed', () => {
  const p = parse('Refs #7\n\nFixes #7', R);
  assert.deepStrictEqual(nums(p.fixes), [7]);
  assert.deepStrictEqual(nums(p.refs), []);
});

// Ablation: the `other.toLowerCase() === repo` comparison.
test('another repository\'s issue is ignored, this one\'s is kept', () => {
  const p = parse('Fixes other/repo#5\nRefs Brettins/Open-Lords2#6', R);
  assert.deepStrictEqual(nums(p.fixes), []);
  assert.deepStrictEqual(nums(p.refs), [6]);
});

// Ablation: each of the three `.replace` lines in parse.
test('comments and code are not read', () => {
  const p = parse('<!-- Fixes #1 -->\n```\nFixes #2\n```\n`Fixes #3`\nmentions #4\nprefixes #5', R);
  assert.deepStrictEqual(nums(p.fixes), []);
  assert.deepStrictEqual(nums(p.refs), []);
});

const P = { fixes: new Set([1]), refs: new Set([2]) };

// Ablation: the `['opened', 'reopened', 'edited']` line.
test('an opened PR sets every issue it names In progress', () => {
  for (const action of ['opened', 'reopened', 'edited']) {
    assert.deepStrictEqual(plan(action, false, P, new Set()), [{ issue: 1, op: 'progress' }, { issue: 2, op: 'progress' }]);
  }
});

// Ablation: the `if (landed)` line.
test('a landed PR keeps only its Refs issues open, for close-out', () => {
  assert.deepStrictEqual(plan('closed', true, P, new Set([2])), [{ issue: 2, op: 'land' }]);
});

// Ablation: the `!others.has(n)` filter.
test('an unmerged close reverts only issues no other open PR names', () => {
  assert.deepStrictEqual(plan('closed', false, P, new Set([2])), [{ issue: 1, op: 'revert' }]);
});

// Ablation: the `if (action !== 'closed') return []` line.
test('other actions change nothing', () => {
  assert.deepStrictEqual(plan('synchronize', false, P, new Set()), []);
});

// Ablation: each `bad(...)` line in parseArgs, in this order.
test('status.js refuses what it cannot do', () => {
  assert.throws(() => parseArgs(['x', 'todo']), /issue number comes first/);
  assert.throws(() => parseArgs(['5', 'todo', 'review']), /one status only/);
  assert.throws(() => parseArgs(['5', 'doing']), /unknown status/);
  assert.throws(() => parseArgs(['5']), /give a status/);
  assert.throws(() => parseArgs(['5', 'duplicate']), /--of/);
  assert.throws(() => parseArgs(['5', 'done', '--of', '6']), /--of/);
  assert.throws(() => parseArgs(['5', 'duplicate', '--of', 'x']), /--of takes/);
  assert.throws(() => parseArgs(['5', 'todo', '--needs-decision']), /never Todo/);
  assert.throws(() => parseArgs(['5', 'todo', '--no-play-check']), /goes with review/);
});

// Ablation: the `--of`, `--needs-decision` and `--no-play-check` arms of parseArgs.
test('status.js reads a status, its kept issue, the decision flags and the play-check flag', () => {
  assert.deepStrictEqual(parseArgs(['5', 'review', '--no-play-check']), { issue: '5', status: 'review', of: null, decide: null, noPlay: true });
  assert.deepStrictEqual(parseArgs(['5', 'duplicate', '--of', '6']), { issue: '5', status: 'duplicate', of: '6', decide: null, noPlay: false });
  assert.deepStrictEqual(parseArgs(['5', '--needs-decision']), { issue: '5', status: null, of: null, decide: true, noPlay: false });
  assert.deepStrictEqual(parseArgs(['5', 'backlog', '--decided']), { issue: '5', status: 'backlog', of: null, decide: false, noPlay: false });
});

// Ablation: each arm of reviewLabel.
test('review adds the play-check label; --no-play-check leaves it off or takes it off', () => {
  assert.strictEqual(reviewLabel([], false), 'add');
  assert.strictEqual(reviewLabel(['needs play check'], false), 'add');
  assert.strictEqual(reviewLabel([], true), null);
  assert.strictEqual(reviewLabel(['needs play check'], true), 'remove');
});

test('a close by a commit, or by the agents account as completed, is undone; the maintainer\'s and a duplicate stand', () => {
  assert.strictEqual(byWhom({ closer: { __typename: 'Commit' }, actor: { login: 'brettins-ai' } }), 'Commit');
  assert.strictEqual(byWhom({ closer: null, actor: { login: 'brettins-ai' }, stateReason: 'COMPLETED' }), 'brettins-ai');
  assert.strictEqual(byWhom({ closer: null, actor: { login: 'brettins-ai' }, stateReason: 'DUPLICATE' }), null);
  assert.strictEqual(byWhom({ closer: null, actor: { login: 'brettins-ai' }, stateReason: 'NOT_PLANNED' }), null);
  assert.strictEqual(byWhom({ closer: null, actor: { login: 'brettins' }, stateReason: 'COMPLETED' }), null);
  assert.strictEqual(byWhom(undefined), null);
});
