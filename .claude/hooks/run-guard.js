#!/usr/bin/env node
// #164: refuse the commands by which one session's run reached another's on 2026-12-08:
// a kill by name, a display or synthetic input outside tools/run/agent.sh, a test or game
// run outside it, a cargo build or a built binary outside it (load 98 on 32 cores at
// nice -8 over a game at -4, 2026-12-10); a busy loop or load generator outside it (64 loops
// in app.slice froze the desktop, 2026-12-23, #418); and any change to the audio graph.
// Exit 2 blocks and tells the model.
// Cases: node --test tools/run/run-guard.test.js

'use strict';

const path = require('path');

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
  taskset: ['-c'], strace: ['-o', '-e'], chrt: [],
  nice: ['-n'], ionice: ['-c', '-n', '-p'], timeout: ['-k', '-s'], watch: ['-n'], xargs: ['-n', '-I', '-P', '-L'],
};
const CARGO_VALUE = new Set(['--config', '--manifest-path', '--color', '-Z', '-C']);
const SHELLS = new Set(['bash', 'sh', 'zsh', 'fish']);
const RUNS = new Set(['test', 't', 'run', 'r', 'bench', 'nextest']);
const BUILDS = new Set(['build', 'b', 'check', 'c', 'clippy', 'doc', 'rustc', 'miri', 'install', 'clean', 'fix', 'd', 'rustdoc', 'package', 'llvm-cov']);
const INPUT = new Set(['xdotool', 'ydotool', 'wtype']);
const BUILT = /target[^\/\s]*\/([\w-]+\/)?(debug|release)\/(deps\/|examples\/)?[\w.-]+$/;
const ASKS = /^(--version|-v|version|--help|-h|help)$/;

const SCRIPTS = new Set(['python', 'python3', 'perl', 'ruby', 'node', 'bun', 'deno', 'php', 'lua']);
const FOREVER = [
  /^\s*while\s+(True|1)\s*:\s*pass\s*;?\s*$/,
  /^\s*(while\s*\(\s*(1|true)\s*\)|for\s*\(\s*;\s*;\s*\))\s*(\{\s*\}|;)\s*$/,
  /^\s*1\s+while\s+1\s*;?\s*$/,
  /^\s*loop\s*(\{\s*\}|do\s+end)\s*;?\s*$/,
];
const EVAL_FLAG = /^(-[a-zA-Z]*[ceEp]|--eval)$/;
const programs = (args) => args.flatMap((a, i) => (EVAL_FLAG.test(a) ? [args[i + 1] || ''] : /^--eval=/.test(a) ? [a.slice(7)] : []));
const BURNERS = new Set(['stress', 'stress-ng', 'sysbench', 'cpuburn', 'burnP6', 'mprime', 'cpuburn-a7']);
const ENDLESS = /^\/dev\/(zero|urandom|random)$/;
const IDLE = new Set(['', ':', 'true', 'continue']);

const STOP = 'Use `bash tools/run/agent.sh stop [name]`: it kills what this worktree started and nothing else.';
const WRAP = 'Use `bash tools/run/agent.sh start` for a headless game, `agent.sh x <command>` for a command on its display, `agent.sh run <command>` for one that needs a display of its own.';
const SOUND = "Agents leave the audio graph alone: no modules, sinks, defaults, stream moves or restarts. The `l2null` sink is the maintainer's to create; tools/run/agent.sh uses it when it exists and runs silent when it does not.";
const BURN = "Outside the wrapper this runs in the desktop's slice, not `l2agents.slice`. Use `bash tools/run/agent.sh exec <command>`.";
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

// The command word, as written and by base name, and the words after it.
function parse(words) {
  let i = 0, pre = null;
  for (; i < words.length; i++) {
    const w = words[i];
    const a = /^([A-Za-z_]\w*)=([\s\S]*)$/.exec(w);
    if (a) continue;
    else if (KEYWORDS.has(w)) pre = null;
    else if (w === 'function') i++;
    else if (w === 'command' && !/^-[vV]$/.test(words[i + 1] || '')) pre = [];
    else if (Object.hasOwn(PREFIX, w)) pre = PREFIX[w];
    else if (pre && /^-/.test(w)) { if (pre.includes(w)) i++; }
    else if (pre && /^[\d.]+[smhd]?$/.test(w)) continue;
    else break;
  }
  return { word: words[i] || '', cmd: path.basename(words[i] || ''), args: words.slice(i + 1) };
}

function flatten(text) {
  let t = text;
  for (let n = 0; n < 4; n++) {
    t = t.replace(/\$\(\([^()]*\)\)/g, '0').replace(/\$\([^()]*\)/g, 'x')
      .replace(/\b(while|until)\s+\(\(\s*1\s*\)\)/g, '$1 :')
      .replace(/(^|[;&|\n]|\bdo)\s*\(\([^()]*\)\)/g, '$1 :');
  }
  return t;
}

function toNull(args) {
  return args.some((a, i) => /^1?>>?\/dev\/null$/.test(a) || (/^1?>>?$/.test(a) && args[i + 1] === '/dev/null'));
}

function busyLoop(raw) {
  for (let i = 0; i < raw.length; i++) {
    const skip = (w) => w !== '{' && w !== '!';
    const head = raw[i].find(skip), cond = parse(raw[i]);
    const forever = (head === 'while' && (cond.cmd === ':' || cond.cmd === 'true' || (cond.cmd === 'test' && cond.args.join(' ') === '1') || (cond.cmd === '[[' && cond.args.join(' ') === '1 ]]') || (cond.cmd === '[' && cond.args.join(' ') === '1 ]')))
      || (head === 'until' && cond.cmd === 'false');
    if (!forever || raw[i + 1]?.find(skip) !== 'do') continue;
    let j = i + 1;
    while (j < raw.length && raw[j][0] !== 'done' && IDLE.has(parse(raw[j]).cmd)) j++;
    if (raw[j]?.[0] === 'done') return true;
  }
  return false;
}

function check(command) {
  let finds = false, kills = false;
  const raw = segments(heredocs(command));
  if (busyLoop(raw) || busyLoop(segments(flatten(heredocs(command))))) return `A loop that never waits pins a core for as long as it runs.\n${BURN}`;
  const all = raw.map(parse);
  const lists = all.some((s) => s.cmd === 'ps');
  for (const { word, cmd, args } of all) {
    const text = args.join(' ');
    const script = SHELLS.has(cmd) ? path.basename(args.find((a) => !/^-/.test(a)) || '') : cmd;
    if (script === 'agent.sh') continue;
    const dashC = SHELLS.has(cmd) ? args.findIndex((a) => /^-[a-z]*c$/.test(a)) : -1;
    const inner = cmd === 'eval' ? text : cmd === 'trap' ? args[0] || '' : dashC >= 0 ? args[dashC + 1] || '' : '';
    if (inner) {
      const why = check(inner);
      if (why) return why;
    }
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

    const endless = args.some((a) => ENDLESS.test(a.replace(/^if=/, '')));
    if (BURNERS.has(cmd) || (cmd === 'openssl' && args[0] === 'speed')
      || (cmd === 'yes' && toNull(args))
      || (cmd === 'dd' && endless && args.includes('of=/dev/null') && !args.some((a) => /^count=/.test(a)))
      || (cmd === 'cat' && endless && toNull(args))
      || (/^(sha\d*|md5|b2)sum$/.test(cmd) && endless)
      || (SCRIPTS.has(cmd.replace(/[\d.]+$/, '')) && programs(args).some((p) => FOREVER.some((f) => f.test(p))))) {
      return `\`${cmd}\` here is a load generator.\n${BURN}`;
    }
    if (cmd === 'xvfb-run' || cmd === 'Xvfb') {
      return `\`${cmd}\` outside the wrapper can share a display number with another session.\n${WRAP}`;
    }
    if (INPUT.has(cmd) && !ASKS.test(args[0] || '')) {
      return `\`${cmd}\` here types and clicks on whatever display the shell has: the desktop, or another session's game.\n${WRAP}`;
    }
    if ((script === 'l2-game' || script === 'play.sh' || script === 'play-latest.sh') && !ASKS.test(args[0] || '')) {
      return `\`${script}\` started bare opens on whatever display the shell has, with the player's own saves and sound.\n${WRAP}`;
    }
    if (BUILT.test(word) && !ASKS.test(args[0] || '')) {
      return `\`${word}\` is a built binary; run bare it takes the session's priority and the player's home folder.\nUse \`bash tools/run/agent.sh exec <command>\`, or \`agent.sh run <command>\` when it needs a display.`;
    }
    if (cmd !== 'cargo') continue;
    const sub = args.find((a, n) => !/^[-+]/.test(a) && !CARGO_VALUE.has(args[n - 1])) || '';
    if (RUNS.has(sub)) {
      return `\`cargo ${sub}\` outside the wrapper runs with the player's home folder, the shell's display and no install paths, so it can write prefs.ini there and skip install-gated tests unseen (#166).\n${CARGO}`;
    }
    if (BUILDS.has(sub)) {
      return `\`cargo ${sub}\` outside the wrapper runs at the session's priority, above a game being played, into a target dir other worktrees may share (#164).\n${CARGO}`;
    }
  }
  if (finds && kills) return `Killing what a search by name finds reaches every session's processes.\n${STOP}`;
  return null;
}

function main(input) {
  if (process.platform === 'win32') return;
  let call;
  try { call = JSON.parse(input.replace(/^﻿/, '')); } catch (e) {
    process.stderr.write(`run-guard: could not read the tool call (${e.message}); allowing.\n`);
    return;
  }
  const command = String((call.tool_input || {}).command || '');
  const why = check(command);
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
