// node --test tools/pm/issue-status.test.js
// tools/pm/issue-status.js, the PR body parser and the label plan. Each test names the line
// whose deletion turns it red.
'use strict';

const assert = require('node:assert');
const test = require('node:test');
const { parse, plan, WORKING } = require('./issue-status.js');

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

// Ablation: the `['opened', 'reopened', 'edited']` branch.
test('an opened PR marks every referenced issue in progress', () => {
  for (const action of ['opened', 'reopened', 'edited']) {
    assert.deepStrictEqual(plan(action, false, P, new Set()), [
      { issue: 1, op: 'add', label: WORKING },
      { issue: 2, op: 'add', label: WORKING },
    ]);
  }
});

// Ablation: the `if (merged)` line.
test('a merged PR clears in progress and sends only Refs issues to a play check', () => {
  assert.deepStrictEqual(plan('closed', true, P, new Set()), [
    { issue: 1, op: 'remove', label: WORKING },
    { issue: 2, op: 'remove', label: WORKING },
    { issue: 2, op: 'play' },
  ]);
});

// Ablation: the `!others.has(n)` filter.
test('a closed PR leaves in progress on an issue another open PR references', () => {
  assert.deepStrictEqual(plan('closed', false, P, new Set([2])), [{ issue: 1, op: 'remove', label: WORKING, bot: true }]);
});

// Ablation: the `merged ? {} : { bot: true }` spread.
test('an unmerged close takes back only the workflow\'s own label', () => {
  assert.ok(plan('closed', false, P, new Set()).every((s) => s.bot));
  assert.ok(plan('closed', true, P, new Set()).every((s) => !s.bot));
});

// Ablation: the `if (action !== 'closed') return []` line.
test('other actions change nothing', () => {
  assert.deepStrictEqual(plan('synchronize', false, P, new Set()), []);
});
