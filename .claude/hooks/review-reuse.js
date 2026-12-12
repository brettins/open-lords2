#!/usr/bin/env node
// A second review goes to the first reviewer, with the diff since its last pass
// (docs/agents.md *Before a push*). Keyed on session, reviewer type and worktree:
// the prompt's `Worktree: <path>` line, else the one repo its paths fall in. A prompt
// naming no repo, or several without that line, is not tracked.
//   PreToolUse Agent       refuses the second spawn and names the first reviewer
//   PostToolUse Agent      records the reviewer's id and the HEAD it saw
//   PostToolUse SendMessage sets the recorded HEAD to the current one
// `[fresh review]` in the prompt skips the refusal. State: <git-common-dir>/l2-reviews/
// agents.json. Errors never block a spawn.

'use strict';

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const REVIEWERS = new Set(['standards-reviewer', 'copy-reviewer', 'oracle-check']);
const ID = /(?:agentId|agent_id)\W+([A-Za-z0-9_@.-]+)/;

function git(cwd, ...args) {
  try {
    return execFileSync('git', ['-C', cwd, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return '';
  }
}

function toplevel(p) {
  let dir = p.replace(/[.:,;)]+$/, '');
  while (dir && dir !== '/' && !fs.existsSync(dir)) dir = path.dirname(dir);
  return dir && dir !== '/' ? git(dir, 'rev-parse', '--show-toplevel') : '';
}

function worktree(prompt) {
  const named = /^\s*Worktree:\s*[`'"]?(\/[^\s`'"]+)/im.exec(prompt);
  if (named) return toplevel(named[1]);
  const tops = new Set((prompt.match(/\/(?:mnt|home|tmp)\/[^\s'"`),;]+/g) || []).map(toplevel).filter(Boolean));
  return tops.size === 1 ? [...tops][0] : '';
}

function store() {
  const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();
  const common = git(root, 'rev-parse', '--git-common-dir');
  return common ? path.join(path.resolve(root, common), 'l2-reviews', 'agents.json') : null;
}

function load(file) {
  try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return {}; }
}

function save(file, state) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = `${file}.${process.pid}`;
  fs.writeFileSync(tmp, JSON.stringify(state, null, 1) + '\n');
  fs.renameSync(tmp, file);
}

function main(data) {
  const file = store();
  if (!file) return;
  const { hook_event_name: event, tool_name: tool, session_id: session = '' } = data;
  const input = data.tool_input || {};
  const state = load(file);

  if (tool === 'Agent' && REVIEWERS.has(input.subagent_type)) {
    const prompt = input.prompt || '';
    const wt = worktree(prompt);
    if (!wt) return;
    const key = `${session}|${input.subagent_type}|${wt}`;
    if (event === 'PreToolUse') {
      const prev = state[key];
      if (!prev || prompt.includes('[fresh review]')) return;
      const reason = `A ${input.subagent_type} already reviewed ${wt} in this session (agent ${prev.id}, ` +
        `at ${prev.sha.slice(0, 9)}). SendMessage to '${prev.id}', telling it to run ` +
        `\`git -C ${wt} diff ${prev.sha.slice(0, 9)}..HEAD\` and \`git -C ${wt} diff HEAD\`, and to say for each ` +
        'earlier finding whether it is fixed and whether anything regressed. For work it has not seen ' +
        '(another branch or another text in this worktree), put [fresh review] in the prompt.';
      process.stdout.write(JSON.stringify({ hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: reason } }));
    } else if (event === 'PostToolUse') {
      const m = ID.exec(JSON.stringify(data.tool_response || ''));
      if (!m) {
        process.stdout.write(JSON.stringify({ systemMessage: "review-reuse: could not read the reviewer's agent id, so a second spawn will not be refused." }));
        return;
      }
      state[key] = { id: m[1], sha: git(wt, 'rev-parse', 'HEAD'), type: input.subagent_type, worktree: wt };
      save(file, state);
    }
  } else if (tool === 'SendMessage' && event === 'PostToolUse') {
    let moved = false;
    for (const [key, rec] of Object.entries(state)) {
      if (key.startsWith(`${session}|`) && rec.id === input.to) {
        rec.sha = (rec.worktree && git(rec.worktree, 'rev-parse', 'HEAD')) || rec.sha;
        moved = true;
      }
    }
    if (moved) save(file, state);
  }
}

let raw = '';
process.stdin.on('data', (c) => (raw += c));
process.stdin.on('end', () => {
  try {
    main(JSON.parse(raw.replace(/^﻿/, '')));
  } catch (e) {
    process.stdout.write(JSON.stringify({ systemMessage: `review-reuse hook error: ${e.message}` }));
  }
});
