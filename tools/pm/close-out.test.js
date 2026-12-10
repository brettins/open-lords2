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

test('a note starts Ready for QA and names the PR that fixed it', () => {
  const c = [{ body: 'other' }, { body: '\n**Ready for QA: a fresh castle is clean**\n\n**Fix is in:** nightly build. Fixed by PR #202.' }];
  assert.ok(noted(c, 202));
  assert.ok(!noted(c, 20));
  assert.ok(!noted(c, 204));
  assert.ok(!noted([{ body: 'See the note: Ready for QA. Fixed by PR #202.' }], 202));
  assert.ok(noted([{ body: '**Ready for QA: x**\n\nFixed by PRs #95 and #98.' }], 98));
  assert.ok(noted([{ body: 'No QA needed: one frame. Fixed by PR #142.' }], 142));
  assert.ok(noted([{ body: '**Close-out of #83** (merge): partly' }], 83));
  assert.ok(SKIP.test('No QA needed: a refactor'));
  assert.ok(SKIP.test('No QA needed for the gift checks: never tripped'));
  assert.ok(!SKIP.test('No QA needed? This changes the load screen'));
  assert.ok(!SKIP.test('**Ready for QA: x**'));
});
