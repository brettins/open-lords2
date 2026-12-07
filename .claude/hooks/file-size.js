// PostToolUse on Edit|Write: lines back to the agent about a Rust file it edited. Never blocks.
// Over the cap (300 lines for a test file, 500 for a source; the player's target for any
// new file is 300): the split command. Standard 4 of docs/agents.md *One fact, one
// definition* (#120), for what the edit adds and not for what already stands: a file new
// since HEAD under a repeated directory, and a `#![allow(unused_imports)]` HEAD did not have.
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const ALLOW = /^\s*#!\[allow\((?:[^)]*,\s*)?unused_imports\b/m;

// `head` is the file's text at HEAD, null when HEAD has no such file.
function warnings(rel, text, head) {
  const out = [];
  const lines = text.split("\n").length, cap = /\/tests\//.test(rel) ? 300 : 500;
  if (lines > cap) out.push(`file-size: ${rel} is ${lines} lines (cap ${cap}). Split it before reporting: node tools/review/split-llm.js ${rel}, then node tools/review/widen.js <crate> crates/<crate> until cargo check is clean. New files stay under 300.`);
  const dirs = rel.split("/").slice(0, -1), twice = dirs.find((d, i) => i > 0 && d === dirs[i - 1]);
  if (head === null && twice) out.push(`file-name: ${rel} is a new file under ${twice}/${twice}/. A file is named for what it holds; move it up and name it for its content (docs/agents.md *One fact, one definition*, standard 4).`);
  if (ALLOW.test(text) && !(head !== null && ALLOW.test(head))) out.push(`file-name: ${rel} adds #![allow(unused_imports)]. It hides the warning tools/review/prune-imports.js reads; remove it and the imports nothing uses (docs/agents.md *One fact, one definition*, standard 4).`);
  return out;
}

if (require.main === module) {
  let input = ""; process.stdin.on("data", d => input += d).on("end", () => {
    let file; try { file = JSON.parse(input).tool_input?.file_path; } catch { return; }
    if (!file || !/[.]rs$/.test(file) || !fs.existsSync(file)) return;
    // The file's own checkout: an agent's worktree sits under CLAUDE_PROJECT_DIR.
    let root; try { root = execFileSync("git", ["rev-parse", "--show-toplevel"], { cwd: path.dirname(file), encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim(); } catch { root = process.env.CLAUDE_PROJECT_DIR || process.cwd(); }
    const rel = path.relative(root, file).split(path.sep).join("/");
    if (rel.startsWith("..")) return;
    let head = null; try { head = execFileSync("git", ["show", `HEAD:${rel}`], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 1 << 26 }); } catch {}
    const out = warnings(rel, fs.readFileSync(file, "utf8"), head);
    if (out.length) process.stdout.write(out.join("\n") + "\n");
  });
}
module.exports = { warnings };
