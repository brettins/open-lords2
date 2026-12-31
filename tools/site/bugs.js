const TOPICS_WITHOUT_A_SWITCH = ["Computer lords", "Moving on the map", "Saving and network"];
const NETWORK = { always: "Always fixed", host: "Host's choice", own: "Your own choice", none: "No effect" };

const esc = s => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const number = id => Number(id.match(/\d+/)[0]);
const order = (a, b) => a.id[0].localeCompare(b.id[0]) || number(a.id) - number(b.id) || a.id.localeCompare(b.id);

/// `words` is site/bugs.json. A switch in the source wins over a row there.
function rows(facts, words) {
  const problems = [], out = [], topics = [...facts.topics, ...TOPICS_WITHOUT_A_SWITCH];
  for (const id of facts.ids) {
    const s = facts.switches[id], places = ["kept", "never", "left_out"].filter(k => words[k][id]);
    if (s) { out.push({ id, kind: "switch", ...s }); continue; }
    if (places.length !== 1) {
      problems.push(places.length ? `${id} is in ${places.join(" and ")}` : `${id} is in docs/bugs.md and has no line in site/bugs.json: add ["topic", "title", "what happens"] under "kept" (our game copies it) or "never" (it does not), or a reason under "left_out"`);
      continue;
    }
    if (places[0] === "left_out") continue;
    const [topic, title, bug] = words[places[0]][id];
    if (!topics.includes(topic)) problems.push(`${id}: "${topic}" is not a topic (${topics.join(", ")})`);
    out.push({ id, kind: places[0], topic, title, bug, enhanced: false, network: null });
  }
  for (const id of Object.keys(facts.switches)) if (!facts.ids.includes(id)) problems.push(`${id} has a switch and no entry in docs/bugs.md`);
  for (const k of ["kept", "never", "left_out"]) for (const id of Object.keys(words[k])) if (!facts.ids.includes(id)) problems.push(`site/bugs.json has ${id} under ${k}; docs/bugs.md does not`);
  if (problems.length) throw new Error(`the bug page and docs/bugs.md disagree:\n  ${problems.join("\n  ")}`);
  return out.sort(order);
}

const enhancedWord = s => s && s.enhanced ? "Fixed" : "Kept";
const networkWord = s => s ? NETWORK[s.network] : "Kept";

function inRelease(row, release) {
  if (!release) return "";
  const old = release.switches[row.id];
  if (row.kind !== "switch") return old ? "has a switch" : "";
  if (!old) return "kept, with no switch";
  const parts = [];
  if (old.enhanced !== row.enhanced) parts.push(`${enhancedWord(old).toLowerCase()} in Enhanced`);
  if (old.network !== row.network) parts.push(`${networkWord(old).toLowerCase()} in network games`);
  return parts.join(", ");
}

function html(row, release, tag) {
  const never = row.kind === "never", old = inRelease(row, release);
  const cell = (label, word) => `<span class="s${never || word === NETWORK.none ? " x" : /fixed/i.test(word) ? " f" : word === "Kept" ? " k" : ""}"><span class="lab">${label}: </span>${esc(word)}</span>`;
  const [classic, enhanced, network] = never ? Array(3).fill("Never in our game") : ["Kept", enhancedWord(row), networkWord(row.kind === "switch" && row)];
  return `<details id="${row.id}" data-kind="${row.kind}" data-topic="${esc(row.topic)}"${row.enhanced ? " data-enhanced" : ""}${row.network === "always" ? " data-online" : ""}>`
    + `<summary><span class="id">${row.id}</span><span class="t">${esc(row.title)}${old ? ` <mark>Changed since ${tag}</mark>` : ""}</span>${cell("Classic", classic)}${cell("Enhanced", enhanced)}${cell("Network game", network)}</summary>`
    + `<div class="more"><p>${esc(row.bug)}</p>${row.fixed ? `<p><b>When fixed:</b> ${esc(row.fixed)}</p>` : ""}${old ? `<p><b>In ${tag}:</b> ${old}.</p>` : ""}<p class="topic">${esc(row.topic)}</p></div></details>`;
}

module.exports = { rows, html, inRelease, esc };
