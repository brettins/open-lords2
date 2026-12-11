#!/usr/bin/env node
// Replaces one close-out note in place, by comment id (docs/agents.md "Closing out").
//   node tools/review/edit-comment.js <comment-id> <body-file> [--expect "<text>"]
// `gh issue comment --edit-last` edits the account's newest comment, which on this repository
// can be the maintainer's own. This edits one named comment, and only when both hold:
// the file's bytes carry a copy-review mark, as copy-gate.js asks of every post; and the
// comment being replaced is a close-out note, or holds the --expect text word for word.

'use strict';

const { execFileSync } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const REPO = 'brettins/open-lords2';
const OURS = /^\**(Close-out|Ready for QA|No QA needed)\b/i;

function fail(why) {
  process.stderr.write(`edit-comment.js: ${why}\n`);
  process.exit(2);
}

function main(argv) {
  const at0 = argv.indexOf('--expect');
  const expect = at0 >= 0 ? argv.splice(at0, 2)[1] : undefined;
  const [id, file] = argv;
  if (expect !== undefined && expect.length < 20) fail('--expect needs at least 20 characters of the comment being replaced.');
  if (!/^\d+$/.test(id || '') || !file || (at0 >= 0 && !expect)) fail('usage: node tools/review/edit-comment.js <comment-id> <body-file> [--expect "<text>"]');
  const bytes = fs.readFileSync(file);
  const sha = crypto.createHash('sha256').update(bytes).digest('hex');
  const common = execFileSync('git', ['rev-parse', '--git-common-dir'], { encoding: 'utf8' }).trim();
  if (!fs.existsSync(path.join(path.resolve(common), 'l2-reviews', `copy-${sha}.json`))) {
    fail(`${file} has no copy-review mark for its current text (node tools/review/mark.js copy <file>).`);
  }
  if (!expect && !OURS.test(bytes.toString('utf8').trim())) fail('the new body is not a close-out note.');
  const at = `repos/${REPO}/issues/comments/${id}`;
  const old = JSON.parse(execFileSync('gh', ['api', at], { encoding: 'utf8' }));
  if (expect ? !(old.body || '').includes(expect) : !OURS.test((old.body || '').trim())) {
    fail(`comment ${id} is not ${expect ? 'the one expected' : 'a close-out note'}; it starts "${(old.body || '').slice(0, 40)}".`);
  }
  const out = JSON.parse(execFileSync('gh', ['api', '-X', 'PATCH', at, '-F', `body=@${file}`], { encoding: 'utf8' }));
  console.log(out.html_url);
}

main(process.argv.slice(2));
