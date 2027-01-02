// What the source says about the original's bugs, read from one version of the tree:
// `read(path)` returns a file's text, from the checkout or from `git show <tag>:<path>`.
const FILES = {
  rules: "crates/l2-net/src/quirks/impls.rs",
  details: "crates/l2-net/src/quirks/detail.rs",
  screen: "crates/l2-game/src/game/quirk_set.rs",
  presets: "crates/l2-game/src/game/experience.rs",
  doc: "docs/bugs.md",
};

function cut(text, from, to, what) {
  const a = text.indexOf(from), b = a < 0 ? -1 : text.indexOf(to, a + from.length);
  if (b < 0) throw new Error(`${what}: "${from}" to "${to}" not found; tools/site/facts.js reads the old shape of this file`);
  return text.slice(a + from.length, b);
}

const all = (text, re) => [...text.matchAll(re)].map(m => m.slice(1));
const unquote = s => JSON.parse(`"${s}"`);
const STR = '"((?:[^"\\\\]|\\\\.)*)"';

/// The B entries of docs/bugs.md section 2 and the N rows of section 3.
function catalogue(doc) {
  const two = cut(doc, "\n# 2.", "\n# 3.", FILES.doc), three = cut(doc, "\n# 3.", "\n# 4.", FILES.doc);
  return [...new Set([
    ...all(two, /^### (B\d+[a-z]?)\b/gm), ...all(two, /^\| (?:~~)?\*\*(B\d+[a-z]?)\*\*/gm),
    ...all(three, /^\| \*\*(N\d+[a-z]?)\*\*/gm),
    // Entries filed after section 6 keep the same heading shape.
    ...all(doc.slice(doc.indexOf("\n# 7.")), /^### (B\d+[a-z]?)\b/gm),
  ].map(m => m[0]))];
}

// `Machine::update_screens` (screen/machine/turns.rs) reads no Game Speed in a network game.
const UNUSED_ONLINE = ["even_game_speed"];

function facts(read) {
  const rules = read(FILES.rules), details = read(FILES.details), screen = read(FILES.screen), presets = read(FILES.presets);
  const arm = new RegExp(`Quirk::(\\w+) =>\\s*\\{?\\s*${STR}`, "g"), row = new RegExp(`"(\\w+)" => ${STR}`, "g");

  const listed = all(cut(rules, "const ALL", "];", FILES.rules), /Quirk::(\w+)/g).map(m => m[0]);
  const entry = Object.fromEntries(all(cut(rules, "fn entry", "fn ", FILES.rules), arm));
  const title = Object.fromEntries(all(cut(rules, "fn summary", "fn ", FILES.rules), arm));
  const text = Object.fromEntries(all(details, arm));
  const heading = Object.fromEntries(all(rules, /Section::(\w+) => "([^"]+)"/g));
  const topic = {};
  for (const [names, s] of all(cut(rules, "fn section", "\n    }\n", FILES.rules), /((?:Quirk::\w+\s*\|?\s*)+)=>\s*\{?\s*Section::(\w+)/g))
    for (const [n] of all(names, /Quirk::(\w+)/g)) topic[n] = heading[s];
  const online = new Set(all(cut(rules, "fn fixed_online", "\n    }\n", FILES.rules), /Quirk::(\w+)/g).map(m => m[0]));
  // C444, in no release before v0.4.2: the plain bugs are fixed in Classic too, and Enhanced's lists hold only the rest.
  const plain = rules.includes("fn changes_play"), list = plain ? "ENHANCED:" : "FIXED:";
  const enhanced = new Set([
    ...all(cut(presets, `const ${list}`, "];", FILES.presets), /Quirk::(\w+)/g),
    ...all(cut(presets, `const SCREEN_${list}`, "];", FILES.presets), /"(\w+)"/g),
  ].map(m => m[0]));
  const changes = new Set(!plain ? [] : [
    ...all(cut(rules, "fn changes_play", "\n    }\n", FILES.rules), /Quirk::(\w+)/g),
    ...all(cut(screen, "fn changes_play", "\n    }\n", FILES.screen), /"(\w+)"/g),
  ].map(m => m[0]));

  const fields = all(cut(screen, "pub const PRESENTATION", "];", FILES.screen), /\("(\w+)", "(\w+)", [\w:]*Section::(\w+)\)/g);
  const fieldTitle = Object.fromEntries(all(cut(screen, "pub fn summary", "pub fn detail", FILES.screen), row));
  const fieldText = Object.fromEntries(all(screen.slice(screen.indexOf("pub fn detail")), row));

  const switches = {};
  const add = (name, id, s) => {
    for (const [k, v] of Object.entries({ id, ...s })) if (v === undefined) throw new Error(`${name}: no ${k} found in the source`);
    const [bug, fixed] = unquote(s.text).split(/\s*Fixed: /);
    switches[id] = { topic: s.topic, title: unquote(s.title), bug, fixed: fixed && fixed[0].toUpperCase() + fixed.slice(1), classic: plain && !changes.has(name), enhanced: enhanced.has(name) || (plain && !changes.has(name)), network: s.network };
  };
  for (const n of listed) add(n, entry[n], { topic: topic[n], title: title[n], text: text[n], network: online.has(n) ? "always" : "host" });
  for (const [f, id, s] of fields) add(f, id, { topic: heading[s], title: fieldTitle[f], text: fieldText[f], network: UNUSED_ONLINE.includes(f) ? "none" : "own" });
  const known = new Set([...listed, ...fields.map(f => f[0])]);
  for (const n of [...enhanced, ...online, ...changes]) if (!known.has(n)) throw new Error(`${n} is in a list and has no switch`);
  if (!listed.length || !fields.length || !enhanced.size || !online.size) throw new Error("a switch list read as empty");
  return { plain, switches, ids: catalogue(read(FILES.doc)), topics: Object.values(heading) };
}

module.exports = { facts, catalogue };
