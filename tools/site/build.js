// node tools/site/build.js <output folder> [address]
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const { facts } = require("./facts.js"), { rows, html, esc } = require("./bugs.js");
const scene = require("./art/scene.js"), parts = require("./art/parts.js"), { title } = require("./art/title.js");

// For a build by hand; site.yml passes the address the Pages setting holds.
const ADDRESS = "https://brettins.github.io/open-lords2/";
const ROOT = path.join(__dirname, "..", ".."), SITE = path.join(ROOT, "site");
const ART = { castle: scene.draw, flag: scene.flag, ...parts, title: () => title("Open Lords 2"), "bug-title": () => title("The Bug List") };
const NOT_SERVED = ["README.md", "bugs.json"];

const git = (...a) => execFileSync("git", a, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 26, stdio: ["ignore", "pipe", "ignore"] }).trim();

// The pages describe what people download. A tag with a `-` is a prerelease (release.yml), which
// GitHub's releases/latest skips.
function released() {
  // Every tag, because a release is tagged on its own branch and reaches `main` later (docs/releases/README.md).
  const tag = git("tag", "--list", "v*", "--sort=-v:refname").split("\n").find(t => t && !t.includes("-"));
  if (!tag) throw new Error("no release tag here; run git fetch --tags");
  return { tag, then: facts(p => git("show", `${tag}:${p}`)) };
}

function values(address) {
  const now = facts(p => fs.readFileSync(path.join(ROOT, p), "utf8")), words = JSON.parse(fs.readFileSync(path.join(SITE, "bugs.json"), "utf8"));
  const { tag, then } = released();
  // The checkout's own list is not shown; it fails here while its missing words are still easy to write.
  rows(now, words);
  const list = rows(then, words), count = f => String(list.filter(f).length);
  const topics = [...new Set(list.map(r => r.topic))].sort();
  return {
    address, plain: then.plain, count_all: count(() => true), count_switch: count(r => r.kind === "switch"), count_classic: count(r => r.classic), count_enhanced: count(r => r.enhanced),
    count_more: count(r => r.enhanced && !r.classic), count_online: count(r => r.network === "always"), count_kept: count(r => r.kind === "kept"), count_never: count_never(then, words),
    release: tag,
    topics: topics.map(t => `<option>${esc(t)}</option>`).join(""), rows: list.map(html).join("\n"),
  };
}
const count_never = (then, words) => String(then.ids.filter(id => words.never[id] && !then.switches[id]).length);

// `<!--plain-->a<!--or-->b<!--end-->` keeps `a` once the release fixes plain bugs in Classic (C444), and `b` before.
const choose = (text, plain) => text.replace(/<!--plain-->([^]*?)<!--or-->([^]*?)<!--end-->/g, (_, a, b) => plain ? a : b);

function build(out, address = ADDRESS) {
  const v = values(address.replace(/\/*$/, "/"));
  fs.cpSync(SITE, out, { recursive: true, filter: f => !NOT_SERVED.includes(path.relative(SITE, f)) });
  fs.mkdirSync(path.join(out, "art"), { recursive: true });
  for (const [name, draw] of Object.entries(ART)) fs.writeFileSync(path.join(out, "art", `${name}.png`), draw().png());
  for (const f of fs.readdirSync(out).filter(f => /\.(html|xml)$/.test(f))) {
    const text = choose(fs.readFileSync(path.join(out, f), "utf8"), v.plain).replace(/\{\{(\w+)\}\}/g, (_, k) => {
      if (v[k] === undefined) throw new Error(`site/${f}: {{${k}}} is not a value tools/site/build.js knows`);
      return v[k];
    });
    fs.writeFileSync(path.join(out, f), text);
  }
  return v;
}

if (require.main === module) {
  const [out, address] = process.argv.slice(2);
  if (!out) { console.error("usage: node tools/site/build.js <output folder> [address]"); process.exit(2); }
  const v = build(path.resolve(out), address);
  console.log(`${v.release}: ${v.count_all} bugs listed: ${v.count_switch} with a switch (${v.count_classic} fixed in Classic, ${v.count_enhanced} in Enhanced, ${v.count_online} always fixed in network games), ${v.count_kept} kept; ${v.count_never} never copied and not listed`);
}
module.exports = { build, choose, ADDRESS };
