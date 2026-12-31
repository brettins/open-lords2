// node tools/site/build.js <output folder> [address]
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const { facts } = require("./facts.js"), { rows, html, inRelease, esc } = require("./bugs.js");
const scene = require("./art/scene.js"), parts = require("./art/parts.js"), { title } = require("./art/title.js");

// For a build by hand; site.yml passes the address the Pages setting holds.
const ADDRESS = "https://brettins.github.io/open-lords2/";
const ROOT = path.join(__dirname, "..", ".."), SITE = path.join(ROOT, "site");
const ART = { castle: scene.draw, flag: scene.flag, ...parts, title: () => title("OPEN LORDS 2"), "bug-title": () => title("THE BUG LIST") };
const NOT_SERVED = ["README.md", "bugs.json"];

const git = (...a) => execFileSync("git", a, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 26, stdio: ["ignore", "pipe", "ignore"] }).trim();
const quietly = f => { try { return f(); } catch { return null; } };

// A tag with a `-` is a prerelease (release.yml), which GitHub's releases/latest skips.
function lastRelease() {
  const tag = quietly(() => git("describe", "--tags", "--abbrev=0", "--match", "v*", "--exclude", "*-*"));
  const then = tag && quietly(() => facts(p => git("show", `${tag}:${p}`)));
  if (tag && !then) console.warn(`warning: ${tag}'s source could not be read; the page will not say what differs from it`);
  return { tag, then };
}

function values(address) {
  const now = facts(p => fs.readFileSync(path.join(ROOT, p), "utf8"));
  const words = JSON.parse(fs.readFileSync(path.join(SITE, "bugs.json"), "utf8")), list = rows(now, words);
  const { tag, then } = lastRelease();
  const changed = list.filter(r => inRelease(r, then)).length, count = f => String(list.filter(f).length);
  const date = new Date(git("log", "-1", "--format=%cI")).toLocaleDateString("en-US", { dateStyle: "long", timeZone: "UTC" });
  const release = !then ? "" : changed
    ? ` The newest numbered version is ${tag}, and the ${changed} ${changed === 1 ? "bug" : "bugs"} marked <mark>Changed since ${tag}</mark> ${changed === 1 ? "works" : "work"} differently in it.`
    : ` The newest numbered version, ${tag}, has the same fixes to choose from.`;
  const topics = [...new Set(list.map(r => r.topic))].sort();
  return {
    address, count_all: count(() => true), count_switch: count(r => r.kind === "switch"), count_enhanced: count(r => r.enhanced),
    count_online: count(r => r.network === "always"), count_kept: count(r => r.kind === "kept"), count_never: String(Object.keys(words.never).filter(id => !now.switches[id]).length),
    version: `This page was last updated on ${date}, and the next Nightly download will match it.${release}`,
    release: tag || "on the download page",
    topics: topics.map(t => `<option>${esc(t)}</option>`).join(""),
    rows: list.map(r => html(r, then, tag)).join("\n"),
  };
}

function build(out, address = ADDRESS) {
  const v = values(address.replace(/\/*$/, "/"));
  fs.cpSync(SITE, out, { recursive: true, filter: f => !NOT_SERVED.includes(path.relative(SITE, f)) });
  fs.mkdirSync(path.join(out, "art"), { recursive: true });
  for (const [name, draw] of Object.entries(ART)) fs.writeFileSync(path.join(out, "art", `${name}.png`), draw().png());
  for (const f of fs.readdirSync(out).filter(f => /\.(html|xml)$/.test(f))) {
    const text = fs.readFileSync(path.join(out, f), "utf8").replace(/\{\{(\w+)\}\}/g, (_, k) => {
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
  console.log(`${v.count_all} bugs listed: ${v.count_switch} with a switch (${v.count_enhanced} fixed in Enhanced, ${v.count_online} always fixed in network games), ${v.count_kept} kept; ${v.count_never} never copied and not listed`);
}
module.exports = { build, ADDRESS };
