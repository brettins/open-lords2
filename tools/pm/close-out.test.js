// node --test tools/pm/close-out.test.js
const test = require('node:test');
const assert = require('node:assert');
const { issuesOf, noted, SKIP } = require('./close-out.js');

const pr = (body, closing = []) => ({ body, closingIssuesReferences: closing.map((number) => ({ number })) });

test('a PR names its closing issues and every Refs', () => {
  assert.deepStrictEqual(issuesOf(pr('Refs #81: three points. Also refs #121. Part of #55.', [9])), [9, 81, 121]);
  assert.deepStrictEqual(issuesOf(pr('Refs #145 (batch A, #120).')), [145]);
  assert.deepStrictEqual(issuesOf(pr('Refs #7, #8 and #10')), [7, 8, 10]);
  assert.deepStrictEqual(issuesOf(pr(null)), []);
});

test('a note is a comment that starts Close-out of this PR', () => {
  const c = [{ body: 'other' }, { body: '\n**Close-out of #202** (merge `e9028467`): reproduced' }];
  assert.ok(noted(c, 202));
  assert.ok(!noted(c, 20));
  assert.ok(!noted(c, 204));
  assert.ok(!noted([{ body: 'See the Close-out of #202 below' }], 202));
  assert.ok(SKIP.test('Close-out: skipped, a refactor'));
  assert.ok(!SKIP.test('**Close-out of #202**'));
});
