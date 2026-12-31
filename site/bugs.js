// Filters the list on bugs.html. Without it the page shows every bug.
const PAGE = 15;
const VIEWS = {
  online: ["These are fixed in every network game, whichever fixes the host has chosen.", r => "online" in r.dataset],
  enhanced: ["These are fixed when you choose Enhanced.", r => "enhanced" in r.dataset],
  switch: ["You can turn the fix for each of these on or off in the game.", r => r.dataset.kind === "switch"],
  kept: ["These still happen in our game, the way they did in 1996, and there is no setting that changes them.", r => r.dataset.kind === "kept"],
  never: ["These happen in the original, and they have never been part of our game.", r => r.dataset.kind === "never"],
  all: ["These are all the bugs in the original that we have written down so far.", () => true],
};
const $ = id => document.getElementById(id);
const rows = [...document.querySelectorAll("#list details")];
const words = new Map(rows.map(r => [r, [".id", ".t", ".more"].map(s => r.querySelector(s).textContent).join(" ").toLowerCase()]));
let view = "all", page = 0;

function draw() {
  const q = $("q").value.trim().toLowerCase(), topic = $("topic").value, exact = /^[bn]\d+[a-z]?$/.test(q);
  const hit = rows.filter(r => VIEWS[view][1](r) && (!topic || r.dataset.topic === topic)
    && (exact ? r.id.toLowerCase() === q : q.split(/\s+/).every(w => words.get(r).includes(w))));
  const pages = Math.max(1, Math.ceil(hit.length / PAGE));
  page = Math.min(page, pages - 1);
  const shown = new Set(hit.slice(page * PAGE, (page + 1) * PAGE));
  for (const r of rows) r.hidden = !shown.has(r);
  for (const b of document.querySelectorAll("#views button")) b.setAttribute("aria-pressed", b.dataset.view === view);
  $("what").textContent = VIEWS[view][0] + (q || topic ? ` ${hit.length} ${hit.length === 1 ? "match" : "matches"}.` : "");
  $("none").hidden = hit.length > 0;
  $("pages").hidden = pages < 2;
  $("pos").textContent = `Page ${page + 1} of ${pages}`;
  $("prev").disabled = page === 0;
  $("next").disabled = page === pages - 1;
}

function turn(by) {
  page += by;
  draw();
  $("what").scrollIntoView();
}

$("views").onclick = e => { const b = e.target.closest("button"); if (b) { view = b.dataset.view; page = 0; draw(); } };
$("q").oninput = () => { if ($("q").value.trim()) view = "all"; page = 0; draw(); };
$("topic").onchange = () => { page = 0; draw(); };
$("prev").onclick = () => turn(-1);
$("next").onclick = () => turn(1);

// bugs.html#B14 opens that bug.
function follow() {
  const r = rows.find(r => r.id.toLowerCase() === location.hash.slice(1).toLowerCase());
  if (!r) return;
  view = "all"; $("topic").value = ""; $("q").value = r.id; page = 0; r.open = true;
  draw();
}
$("tools").hidden = false;
draw();
follow();
addEventListener("hashchange", follow);
