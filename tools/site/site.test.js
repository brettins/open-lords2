const test = require("node:test"), assert = require("node:assert"), fs = require("fs"), os = require("os"), path = require("path"), { execFileSync } = require("child_process");
const { facts } = require("./facts.js"), { rows, html } = require("./bugs.js"), { build, choose } = require("./build.js");

const ROOT = path.join(__dirname, "..", "..");
const read = p => fs.readFileSync(path.join(ROOT, p), "utf8");
const words = () => JSON.parse(read("site/bugs.json"));
const now = facts(read), old = facts(p => execFileSync("git", ["show", `v0.4.1:${p}`], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 26 }));

// Ablation: a line of site/bugs.json.
test("every catalogued bug has a switch or one line in site/bugs.json", () => {
  const list = rows(now, words());
  assert.ok(list.length > 100);
  // v0.4.1 is the oldest version the page has described; N515 is there and not here.
  const known = new Set([...now.ids, ...old.ids]);
  assert.deepStrictEqual(Object.values(words()).flatMap(Object.keys).filter(id => !known.has(id)), []);
  assert.ok(Object.keys(words().never).every(id => !list.some(r => r.id === id)));
});

// Ablation: `online.has(n)` or `enhanced.has(name)` in facts.js.
test("a switch's words and settings are the source's", () => {
  const b = now.switches.B109, screen = now.switches.B280;
  assert.deepStrictEqual([b.topic, b.enhanced, b.network], ["Counties and castles", true, "always"]);
  assert.ok(read("crates/l2-net/src/quirks/impls.rs").includes(b.title));
  assert.deepStrictEqual([screen.enhanced, screen.network], [false, "none"]);
});

// C444. `Experience::lines` prints ENHANCED.len() + SCREEN_ENHANCED.len() on the Enhanced card. Ablation: either
// `cut(presets, …)` line or `!changes.has(name)` in facts.js.
test("Classic fixes the plain bugs, and Enhanced its own arrays' length more", () => {
  const sizes = [...read("crates/l2-game/src/game/experience.rs").matchAll(/const (?:SCREEN_)?ENHANCED: \[[^;]+; (\d+)\]/g)].map(m => Number(m[1]));
  const all = Object.values(now.switches), { B1, B2, B89 } = now.switches;
  assert.strictEqual(sizes.length, 2);
  assert.strictEqual(all.filter(s => s.enhanced && !s.classic).length, sizes[0] + sizes[1]);
  assert.deepStrictEqual([B1, B2, B89].map(s => [s.classic, s.enhanced]), [[false, false], [false, true], [true, true]]);
});

// Before C444 no switch was on in Classic. Ablation: `plain &&` in facts.js.
test("a version without C444 reads as it was", () => {
  const all = Object.values(old.switches);
  assert.deepStrictEqual([old.plain, all.length, all.filter(s => s.enhanced).length, all.filter(s => s.classic).length], [false, 38, 27, 0]);
});

// Ablation: the `plain ? a : b` in `choose`.
test("the words follow the version that is described", () => {
  const text = "1<!--plain-->a<!--or-->b<!--end-->2<!--plain-->c<!--or--><!--end-->";
  assert.deepStrictEqual([choose(text, true), choose(text, false)], ["1a2c", "1b2"]);
  assert.match(html(rows(now, words()).find(r => r.id === "B89")), /data-classic data-enhanced.*Classic: <\/span>Fixed/);
});

// Ablation: the `places.length !== 1` or `topics.includes` check in `rows`.
test("a new entry with no words and an unknown topic each fail by name", () => {
  assert.throws(() => rows({ ...now, ids: [...now.ids, "B9999"] }, words()), /B9999 is in docs\/bugs\.md and has no line/);
  const extra = words(); extra.kept.B6[0] = "Nowhere";
  assert.throws(() => rows(now, extra), /"Nowhere" is not a topic/);
});

// Ablation: the `if (s)` line in `rows`.
test("a switch in the source wins over an old line in site/bugs.json", () => {
  const stale = words(); stale.kept.B1 = ["Winning", "old", "old"];
  assert.strictEqual(rows(now, stale).find(r => r.id === "B1").kind, "switch");
});

// Ablation: `NOT_SERVED`, the `replace` in `build`, or a name in `ART`.
test("the built pages have no placeholder, no missing file and no request to another site", () => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "site-"));
  build(out, "https://example.org/x");
  for (const f of fs.readdirSync(out).filter(f => f.endsWith(".html"))) {
    const text = fs.readFileSync(path.join(out, f), "utf8");
    assert.doesNotMatch(text, /\{\{|undefined|<!--(plain|or|end)-->/, f);
    for (const [, tag, url] of text.matchAll(/<(link|script|img|a)\b[^>]*?(?:href|src)="([^"]+)"/g)) {
      const local = url.startsWith("https://example.org/x/") ? url.slice(22) : url;
      if (/^(https?|data):/.test(local)) { assert.ok(tag === "a", `${f} loads ${url}`); continue; }
      const file = local.replace(/[#?].*/, "").replace(/^\.\//, "");
      assert.ok(fs.existsSync(path.join(out, file || "index.html")), `${f} links to ${url}`);
    }
  }
  for (const f of ["style.css", "bugs.css"]) for (const [, url] of fs.readFileSync(path.join(out, f), "utf8").matchAll(/url\(([^)]+)\)/g))
    assert.ok(fs.existsSync(path.join(out, url)), `${f} names ${url}`);
  assert.deepStrictEqual(["README.md", "bugs.json"].filter(f => fs.existsSync(path.join(out, f))), []);
  fs.rmSync(out, { recursive: true });
});
