#!/usr/bin/env node
// #164: refuse the commands by which one session's run reached another's on 2026-12-08:
// a kill by name, a display or synthetic input outside tools/run/agent.sh, a test or game
// run outside it, a cargo build into a target dir that is not this worktree's; and any
// change to the audio graph. Exit 2 blocks and tells the model.
// Cases: node --test tools/run/run-guard.test.js

'use strict';

const path = require('path');
const { execFileSync } = require('child_process');

const OURS = /l2[-_]game|lords2|xvfb|xdotool|cargo|rustc/i;
const BUILD_PATH = /target\/|debug\/|release\/|\$/;
const AUDIO = /pipewire|wireplumber|pulseaudio/i;
const AUDIO_VERBS = {
  pactl: /^(load-module|unload-module|set-default-[\w-]+|move-[\w-]+|suspend-[\w-]+|set-card-profile|set-[\w-]+-(port|mute|volume)|exit)$/,
  'pw-cli': /^(destroy|load-module|create-[\w-]+|set-param)$/,
  wpctl: /^(set-default|clear-default|set-profile|set-route|set-mute|set-volume)$/,
  amixer: /^(set|sset|cset)$/,
  'pw-link': /^(-d|--disconnect)$/,
  'pw-metadata': /^(default\.\S*|-d)$/,
  systemctl: /^(restart|stop|kill|reload|try-restart|disable|mask)$/,
};
const KEYWORDS = new Set(['if', 'then', 'else', 'elif', 'do', 'while', 'until', '{', '!', 'time']);
// A word that runs the command after it, and its flags that take a value.
const PREFIX = {
  env: ['-u'], sudo: ['-u', '-g'], exec: [], nohup: [], setsid: [], stdbuf: [], gdb: [],
  nice: ['-n'], ionice: ['-c', '-n', '-p'], timeout: ['-k', '-s'], watch: ['-n'], xargs: ['-n', '-I', '-P', '-L'],
};
const CARGO_VALUE = new Set(['--config', '--manifest-path', '--color', '-Z', '-C']);
const SHELLS = new Set(['bash', 'sh', 'zsh', 'fish']);
const RUNS = new Set(['test', 't', 'run', 'r', 'bench', 'nextest']);
const BUILDS = new Set(['build', 'b', 'check', 'c', 'clippy', 'doc', 'rustc', 'miri', 'install', 'clean', 'fix']);
const INPUT = new Set(['xdotool', 'ydotool', 'wtype']);
const ASKS = /^(--version|-v|version|--help|-h|help)$/;

const STOP = 'Use `bash tools/run/agent.sh stop [name]`: it kills what this worktree started and nothing else.';
const WRAP = 'Use `bash tools/run/agent.sh start` for a headless game, `agent.sh x <command>` for a command on its display, `agent.sh run <command>` for one that needs a display of its own.';
const SOUND = "Agents leave the audio graph alone: no modules, sinks, defaults, stream moves or restarts. The `l2null` sink is the maintainer's to create; tools/run/agent.sh uses it when it exists and runs silent when it does not.";
const CARGO = 'Use `bash tools/run/agent.sh cargo <args>` or `bash tools/run/agent.sh test <args>`.';

// A heredoc's body is text, unless a shell reads it.
function heredocs(text) {
  const lines = text.split('\n');
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    out.push(lines[i]);
    const m = /(?<!<)<<-?\s*(['"]?)([A-Za-z_]\w*)\1/.exec(lines[i]);
    if (!m || /(^|[\s;&|])(ba|z|fi)?sh(\s|$)/.test(lines[i])) continue;
    while (++i < lines.length && lines[i].trim() !== m[2]);
  }
  return out.join('\n');
}

// Split on ; & | newline outside quotes; each piece is a list of words, quotes removed.
// A ( … ), $( … ) or ` … ` is a piece of its own; `open` keeps the word and quote it
// interrupted, so text after it rejoins that word. NAME=( … ) is data.
function segments(text) {
  const segs = [];
  const open = [];
  let words = [], word = null, quote = null, tick = false;
  const endWord = () => { if (word !== null) words.push(word); word = null; };
  const endSeg = () => { endWord(); if (words.length) segs.push(words); words = []; };
  const enter = (q) => { open.push({ q, words, word, data: !q && /=$/.test(word || '') }); words = []; word = null; quote = null; };
  const leave = () => {
    const o = open.pop();
    if (!o) return endSeg();
    if (o.data) { words = []; word = null; } else endSeg();
    ({ words, word } = o); quote = o.q;
  };
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === quote) quote = null;
      else if (c === '\\' && quote === '"' && i + 1 < text.length) word += text[++i];
      else if (c === '$' && quote === '"' && text[i + 1] === '(') { word += '$'; i++; enter('"'); }
      else word += c;
    } else if (c === '"' || c === "'") { quote = c; word = word || ''; }
    else if (c === '\\' && i + 1 < text.length) word = (word || '') + text[++i];
    else if (c === '#' && word === null) { while (i + 1 < text.length && text[i + 1] !== '\n') i++; }
    else if (c === '(') enter(null);
    else if (c === ')') leave();
    else if (c === '`') { if (tick) leave(); else enter(null); tick = !tick; }
    else if (/\s/.test(c) && c !== '\n') endWord();
    else if (';&|\n'.includes(c)) endSeg();
    else word = (word || '') + c;
  }
  while (open.length) leave();
  endSeg();
  return segs;
}

// The command word, the words after it, the VAR=value words before it, and env -u names.
function parse(words) {
  const assigns = {}, unset = [];
  let i = 0, pre = null;
  for (; i < words.length; i++) {
    const w = words[i];
    const a = /^([A-Za-z_]\w*)=([\s\S]*)$/.exec(w);
    if (a) assigns[a[1]] = a[2];
    else if (KEYWORDS.has(w)) pre = null;
    else if (w === 'function') i++;
    else if (w === 'command' && !/^-[vV]$/.test(words[i + 1] || '')) pre = [];
    else if (Object.hasOwn(PREFIX, w)) pre = PREFIX[w];
    else if (pre && /^-/.test(w)) { if (pre.includes(w)) { if (w === '-u') unset.push(words[i + 1]); i++; } }
    else if (pre && /^[\d.]+[smhd]?$/.test(w)) continue;
    else break;
  }
  return { cmd: path.basename(words[i] || ''), args: words.slice(i + 1), assigns, unset };
}

function expand(value, env, cwd) {
  const home = env.HOME || '';
  const v = value.replace(/^~(?=\/|$)/, home).replace(/\$\{?HOME\}?/g, home).replace(/\$\{?PWD\}?/g, cwd);
  return v.includes('$') ? null : v;
}

function check(command, ctx) {
  const env = ctx.env || {};
  let exported = env.CARGO_TARGET_DIR || '';
  let finds = false, kills = false;
  const all = segments(heredocs(command)).map(parse);
  const lists = all.some((s) => s.cmd === 'ps');
  for (const { cmd, args, assigns, unset } of all) {
    const text = args.join(' ');
    const script = SHELLS.has(cmd) ? path.basename(args.find((a) => !/^-/.test(a)) || '') : cmd;
    if (script === 'agent.sh') continue;
    const dashC = SHELLS.has(cmd) ? args.findIndex((a) => /^-[a-z]*c$/.test(a)) : -1;
    const inner = cmd === 'eval' ? text : cmd === 'trap' ? args[0] || '' : dashC >= 0 ? args[dashC + 1] || '' : '';
    if (inner) {
      const why = check(inner, { ...ctx, env: { ...env, CARGO_TARGET_DIR: assigns.CARGO_TARGET_DIR || exported } });
      if (why) return why;
    }
    if (cmd === 'export') {
      const m = /^(?:-x\s+)?CARGO_TARGET_DIR=(\S*)/.exec(text);
      if (m) exported = m[1];
    }
    if (cmd === 'unset' && args.includes('CARGO_TARGET_DIR')) exported = '';

    const verbs = AUDIO_VERBS[cmd];
    if (verbs && args.some((a) => verbs.test(a)) && (cmd !== 'systemctl' || AUDIO.test(text))) {
      return `\`${cmd} ${args.find((a) => verbs.test(a))}\` changes the machine's audio while a person may be playing.\n${SOUND}`;
    }
    const byName = cmd === 'pkill' || cmd === 'killall';
    if ((byName && AUDIO.test(text)) || (cmd === 'pulseaudio' && /(^|\s)(-k|--kill)\b/.test(text))) {
      return `\`${cmd}\` would stop the machine's audio server.\n${SOUND}`;
    }
    const pattern = args.some((a) => /^-[a-zA-Z]*f/.test(a)) ? args[args.length - 1] : '';
    if (byName && (OURS.test(text) || BUILD_PATH.test(pattern))) {
      return `\`${cmd}\` by name reaches every session's processes, not only yours.\n${STOP}`;
    }
    if ((cmd === 'pgrep' || cmd === 'pidof' || (lists && (cmd === 'grep' || cmd === 'awk'))) && (OURS.test(text) || AUDIO.test(text))) finds = true;
    if (cmd === 'kill' && !args.some((a) => /^(%?\d+|-0)$/.test(a))) kills = true;

    if (cmd === 'xvfb-run' || cmd === 'Xvfb') {
      return `\`${cmd}\` outside the wrapper can share a display number with another session.\n${WRAP}`;
    }
    if (INPUT.has(cmd) && !ASKS.test(args[0] || '')) {
      return `\`${cmd}\` here types and clicks on whatever display the shell has: the desktop, or another session's game.\n${WRAP}`;
    }
    if ((script === 'l2-game' || script === 'play.sh') && !ASKS.test(args[0] || '')) {
      return `\`${script}\` started bare opens on whatever display the shell has, with the player's own saves and sound.\n${WRAP}`;
    }
    if (cmd !== 'cargo') continue;
    const sub = args.find((a, n) => !/^[-+]/.test(a) && !CARGO_VALUE.has(args[n - 1])) || '';
    if (RUNS.has(sub)) {
      return `\`cargo ${sub}\` outside the wrapper runs with the player's home folder, the shell's display and no install paths, so it can write prefs.ini there and skip install-gated tests unseen (#166).\n${CARGO}`;
    }
    if (!BUILDS.has(sub)) continue;
    const flag = args.findIndex((a) => a === '--target-dir' || a.startsWith('--target-dir='));
    const named = flag >= 0 ? (args[flag].includes('=') ? args[flag].slice(13) : args[flag + 1] || '')
      : 'CARGO_TARGET_DIR' in assigns ? assigns.CARGO_TARGET_DIR
      : unset.includes('CARGO_TARGET_DIR') ? '' : exported;
    if (!named) continue;
    const dir = expand(named, env, ctx.cwd);
    const top = ctx.top();
    const full = dir && path.resolve(ctx.cwd, dir);
    if (full && top && (full === ctx.own() || (full + path.sep).startsWith(top + path.sep))) continue;
    return `cargo would build into ${named}, which is not this worktree's target dir. A shared target dir links another branch's build into your tests (#164).\n${CARGO}`;
  }
  if (finds && kills) return `Killing what a search by name finds reaches every session's processes.\n${STOP}`;
  return null;
}

function git(cwd, ...args) {
  try { return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; }
}

function main(input) {
  if (process.platform === 'win32') return;
  let call;
  try { call = JSON.parse(input.replace(/^﻿/, '')); } catch (e) {
    process.stderr.write(`run-guard: could not read the tool call (${e.message}); allowing.\n`);
    return;
  }
  const command = String((call.tool_input || {}).command || '');
  let cwd = call.cwd || process.env.CLAUDE_PROJECT_DIR || process.cwd();
  const cd = /^\s*cd\s+("[^"$]+"|'[^']+'|[^\s;&|$]+)\s*(?:&&|;)/.exec(command);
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
    // [D] ours: a fault in the parser allows the call, since a blocked Bash stops every session.
    try { main(input); } catch (e) {
      process.stderr.write(`run-guard: fault in the guard itself (${e.stack}); allowing.\n`);
    }
  });
}
