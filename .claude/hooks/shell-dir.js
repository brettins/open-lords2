'use strict';
// Issue #38: the directory a command reaches before `upTo`, read before the shell runs it.
// Shared by push-gate.js and copy-gate.js (#120, one fact, one definition).

const path = require('path');

const START = String.raw`(?:^|[;&|(\n]|(?:^|\s)\{(?=\s)|\b(?:then|do|else|elif|if|while|until)\b|(?:^|\s)!(?=\s))\s*`;
const CD = new RegExp(`${START}(?:cd|pushd)\\s+("[^"]+"|'[^']+'|[^\\s;&|)]+)`, 'g');
const unquote = (s) => s.replace(/^["']|["']$/g, '');
const home = (d) => d.replace(/^~(?=\/|$)/, process.env.HOME || '~');
const word = (t) => (t[0] === '~' ? home(t) : unquote(t)).replace(/\uE000/g, '(').replace(/\uE001/g, ')');

// cd.sh: "a closed subshell's cd does not carry", "a quoted ) in an open subshell", "a quoted path with ( )".
function closedGroupsOut(s) {
  s = s.replace(/'[^']*'|"(?:[^"\\]|\\.)*"/g, (q) => q.replace(/\(/g, '\uE000').replace(/\)/g, '\uE001'));
  for (let prev; prev !== s;) [prev, s] = [s, s.replace(/\$?\([^()]*\)/g, ' ')];
  return s;
}

function shellDir(command, upTo, fallback) {
  let dir = fallback;
  for (const m of closedGroupsOut(command.slice(0, upTo)).matchAll(CD)) dir = path.resolve(dir, word(m[1]));
  return dir;
}

// [I] the hook input's cwd follows the Bash tool's earlier `cd`s; cd.sh "no cd: the input's cwd".
const startDir = (input) => input.cwd || process.env.CLAUDE_PROJECT_DIR || process.cwd();

module.exports = { shellDir, startDir, unquote, word, START };
