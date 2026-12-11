const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');

function lookup(key) {
  const env = process.env[key];
  if (env) return env.replace(/[\\/]+$/, '');
  for (const file of files()) {
    let text = '';
    try { text = fs.readFileSync(file, 'utf8'); } catch { continue; }
    for (const line of text.split(/\r?\n/)) {
      const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.+?)\s*$/);
      if (m && m[1] === key && fs.existsSync(m[2])) return m[2].replace(/[\\/]+$/, '');
    }
  }
  return null;
}

// #166: paths.local is gitignored, so a linked worktree has none; the main checkout's is read second.
function files() {
  const own = path.join(ROOT, 'paths.local');
  try {
    const common = require('child_process').execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'],
      { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const main = path.join(path.dirname(common), 'paths.local');
    return main === own ? [own] : [own, main];
  } catch { return [own]; }
}

function need(key) {
  const v = lookup(key);
  if (v) return v;
  console.error(`${key} is not set: export it, or add it to paths.local (see paths.local.example).`);
  process.exit(2);
}

module.exports = {
  ROOT,
  lookup,
  need,
  game: (...rest) => path.join(need('LORDS2_DIR'), ...rest),
  dos: (...rest) => path.join(need('LORDS2_DOS_DIR'), ...rest),
};

if (require.main === module) console.log(need(process.argv[2]));
