#!/usr/bin/env node
// #164: refuse the commands by which one session's run reached another's on 2026-12-08:
// a kill by name, a display or synthetic input outside tools/run/agent.sh, and a cargo
// run into a target dir that is not this worktree's. Exit 2 blocks and tells the model.
// Cases: node --test tools/run/run-guard.test.js

'use strict';

const path = require('path');
const { execFileSync } = require('child_process');

const OURS = /l2[-_]game|lords2|xvfb|xdotool|cargo|rustc/i;
const PREFIX = new Set(['env', 'sudo', 'exec', 'nohup', 'setsid', 'time', 'command']);
const STOP = 'Use `bash tools/run/agent.sh stop [name]`: it kills what this worktree started and nothing else.';
const WRAP = 'Use `bash tools/run/agent.sh start` for a headless game, `agent.sh x <command>` for a command on its display, `agent.sh run <command>` for one that needs a display of its own.';

function heredocs(text) {
  const lines = text.split('\n');
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    out.push(lines[i]);
    const m = /<<-?\s*(['"]?)([A-Za-z_]\w*)\1/.exec(lines[i]);
    if (!m) continue;
    while (++i < lines.length && lines[i].trim() !== m[2]);
  }
  return out.join('\n');
}

// Split on ; & | newline ( ) ` outside quotes; each piece is a list of words, quotes removed.
function segments(text) {
  const segs = [];
  let words = [], word = null, quote = null;
  const endWord = () => { if (word !== null) words.push(word); word = null; };
  const endSeg = () => { endWord(); if (words.length) segs.push(words); words = []; };
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === quote) quote = null;
      else if (c === '\\' && quote === '"' && i + 1 < text.length) word += text[++i];
      else if (c === '$' && quote === '"' && text[i + 1] === '(') { endSeg(); i++; quote = null; }
      else word += c;
    } else if (c === '"' || c === "'") { quote = c; word = word || ''; }
    else if (c === '\\' && i + 1 < text.length) word = (word || '') + text[++i];
    else if (/\s/.test(c) && c !== '\n') endWord();
    else if (';&|\n()`'.includes(c)) endSeg();
    else word = (word || '') + c;
  }
  endSeg();
  return segs;
}

// The command word, the words after it, and the VAR=value words before it.
function parse(words) {
  const assigns = {};
  let i = 0;
  for (; i < words.length; i++) {
    const w = words[i];
    const a = /^([A-Za-z_]\w*)=(.*)$/.exec(w);
    if (a) assigns[a[1]] = a[2];
    else if (PREFIX.has(w) || /^-/.test(w) || (words[i - 1] === 'timeout' && /^[\d.]+[smhd]?$/.test(w)) || w === 'timeout') continue;
    else if (words[i - 1] === '-u' ) continue;
    else break;
  }
  return { cmd: path.basename(words[i] || ''), args: words.slice(i + 1), assigns };
}

function expand(value, env) {
  const home = env.HOME || '';
  const v = value.replace(/^~(?=\/|$)/, home).replace(/\$\{?HOME\}?/g, home);
  return v.includes('$') ? null : v;
}

function check(command, ctx) {
  const env = ctx.env || {};
  let exported = env.CARGO_TARGET_DIR || '';
  let finds = false, kills = false;
  const all = segments(heredocs(command));
  for (let n = 0; n < all.length; n++) {
    const { cmd, args, assigns } = parse(all[n]);
    const text = args.join(' ');
    if ((cmd === 'bash' || cmd === 'sh' || cmd === 'zsh') && args.includes('-c')) {
      const inner = check(args[args.indexOf('-c') + 1] || '', { ...ctx, env: { ...env, CARGO_TARGET_DIR: assigns.CARGO_TARGET_DIR || exported } });
      if (inner) return inner;
    }
    if (cmd === 'export' || cmd === 'set') {
      const m = /^(?:-x\s+)?CARGO_TARGET_DIR[= ](\S*)/.exec(text);
      if (m) exported = m[1];
    }
    if ((cmd === 'pkill' || cmd === 'killall') && OURS.test(text)) {
      return `\`${cmd}\` by name reaches every session's processes, not only yours.\n${STOP}`;
    }
    if ((cmd === 'pgrep' || cmd === 'pidof') && OURS.test(text)) finds = true;
    if (cmd === 'kill' || (cmd === 'xargs' && args.includes('kill'))) kills = true;
    if (cmd === 'xvfb-run' || cmd === 'Xvfb') {
      return `\`${cmd}\` outside the wrapper can share a display number with another session.\n${WRAP}`;
    }
    if (cmd === 'xdotool' || cmd === 'ydotool' || cmd === 'wtype') {
      return `\`${cmd}\` here types and clicks on whatever display the shell has: the desktop, or another session's game.\n${WRAP}`;
    }
    if (cmd === 'cargo') {
      const flag = args.findIndex((a) => a === '--target-dir' || a.startsWith('--target-dir='));
      const named = flag < 0 ? assigns.CARGO_TARGET_DIR || exported
        : args[flag].includes('=') ? args[flag].slice(13) : args[flag + 1] || '';
      if (!named) continue;
      const dir = expand(named, env);
      const top = ctx.top();
      const full = dir && path.resolve(ctx.cwd, dir);
      if (full && top && (full === ctx.own() || (full + path.sep).startsWith(top + path.sep))) continue;
      return `cargo would build into ${named}, which is not this worktree's target dir. A shared target dir links another branch's build into your tests (#164).\n` +
        'Use `bash tools/run/agent.sh cargo <args>` or `bash tools/run/agent.sh test <args>`.';
    }
  }
  if (finds && kills) return `Killing what \`pgrep\` finds by name reaches every session's processes.\n${STOP}`;
  return null;
}

function git(cwd, ...args) {
  try { return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; }
}

function main(input) {
  if (process.platform === 'win32') return;
  const call = JSON.parse(input.replace(/^﻿/, ''));
  const command = (call.tool_input || {}).command || '';
  let cwd = call.cwd || process.env.CLAUDE_PROJECT_DIR || process.cwd();
  const cd = /^\s*cd\s+("[^"]+"|'[^']+'|[^\s;&|]+)\s*(?:&&|;)/.exec(command);
  if (cd) cwd = path.resolve(cwd, cd[1].replace(/^["']|["']$/g, ''));
  let top, own;
  const why = check(command, {
    env: process.env,
    cwd,
    top: () => (top === undefined ? (top = git(cwd, 'rev-parse', '--show-toplevel')) : top),
    own: () => {
      if (own !== undefined) return own;
      try { own = execFileSync('bash', [path.join(top, 'tools/run/agent.sh'), 'target'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { own = ''; }
      return own;
    },
  });
  if (why) {
    process.stderr.write(`Blocked: ${why}\ndocs/environment.md "On Linux: agent.sh".\n`);
    process.exit(2);
  }
}

module.exports = { check, segments };

if (require.main === module) {
  let input = '';
  process.stdin.on('data', (chunk) => (input += chunk));
  process.stdin.on('end', () => {
    try { main(input); } catch (e) {
      process.stderr.write(`run-guard: could not read the tool call (${e.message}); allowing.\n`);
    }
  });
}
