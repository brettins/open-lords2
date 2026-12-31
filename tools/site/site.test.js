const test = require("node:test"), assert = require("node:assert"), fs = require("fs"), os = require("os"), path = require("path");
const { facts } = require("./facts.js"), { rows, html, inRelease } = require("./bugs.js"), { build } = require("./build.js");

const ROOT = path.join(__dirname, "..", "..");
const read = p => fs.readFileSync(path.join(ROOT, p), "utf8");
const words = () => JSON.parse(read("site/bugs.json"));
const now = facts(read);

// Ablation: a line of site/bugs.json.
test("every catalogued bug has a switch or one line in site/bugs.json", () => {
  const list = rows(now, words());
  assert.ok(list.length > 100);
  assert.ok(Object.keys(words().never).every(id => !list.some(r => r.id === id)));
});

// Ablation: `online.has(n)` or `enhanced.has(name)` in facts.js.
test("a switch's words and settings are the source's", () => {
  const b = now.switches.B109, screen = now.switches.B280;
  assert.deepStrictEqual([b.topic, b.enhanced, b.network], ["Farming and food", true, "always"]);
  assert.ok(read("crates/l2-net/src/quirks/impls.rs").includes(b.title));
  assert.deepStrictEqual([screen.enhanced, screen.network], [false, "none"]);
});

// `Experience::lines` prints FIXED.len() + SCREEN_FIXED.len() on the Enhanced card. Ablation: either `cut(presets, …)` line in facts.js.
test("Enhanced's count is the arrays' own lengths", () => {
  const sizes = [...read("crates/l2-game/src/game/experience.rs").matchAll(/const (?:SCREEN_)?FIXED: \[[^;]+; (\d+)\]/g)].map(m => Number(m[1]));
  assert.strictEqual(sizes.length, 2);
  assert.strictEqual(Object.values(now.switches).filter(s => s.enhanced).length, sizes[0] + sizes[1]);
});

// Ablation: the `places.length !== 1`, `topics.includes` or last `for` check in `rows`.
test("a new entry with no words, a word for no entry and an unknown topic each fail by name", () => {
  assert.throws(() => rows({ ...now, ids: [...now.ids, "B9999"] }, words()), /B9999 is in docs\/bugs\.md and has no line/);
  const extra = words(); extra.kept.B9998 = ["Winning", "t", "d"]; extra.kept.B6[0] = "Nowhere";
  assert.throws(() => rows(now, extra), e => /B9998 under kept/.test(e.message) && /"Nowhere" is not a topic/.test(e.message));
});

// Ablation: the `if (s)` line in `rows`.
test("a switch in the source wins over an old line in site/bugs.json", () => {
  const old = words(); old.kept.B1 = ["Winning", "old", "old"];
  assert.strictEqual(rows(now, old).find(r => r.id === "B1").kind, "switch");
});

// Ablation: any `parts.push` or early return in `inRelease`.
test("a bug that differs in the last release is marked, and one that does not is not", () => {
  const list = rows(now, words()), row = list.find(r => r.id === "B109"), same = { switches: { ...now.switches } };
  assert.strictEqual(inRelease(row, same), "");
  assert.strictEqual(inRelease(row, { switches: { B109: { ...row, network: "host" } } }), "host's choice in network games");
  assert.strictEqual(inRelease(row, { switches: {} }), "kept, with no switch");
  assert.strictEqual(inRelease({ ...row, kind: "kept" }, same), "has a switch");
  assert.match(html(row, { switches: {} }, "v9"), /Changed since v9/);
});

// Ablation: `NOT_SERVED`, the `replace` in `build`, or a name in `ART`.
test("the built pages have no placeholder, no missing file and no request to another site", () => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "site-"));
  build(out, "https://example.org/x");
  for (const f of fs.readdirSync(out).filter(f => f.endsWith(".html"))) {
    const text = fs.readFileSync(path.join(out, f), "utf8");
    assert.doesNotMatch(text, /\{\{|undefined/, f);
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
