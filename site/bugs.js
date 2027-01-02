// Filters the list on bugs.html. Without it the page shows every bug.
const PAGE = 15;
const VIEWS = {
  online: ["These are fixed in every network game, whichever fixes the host has chosen.", r => "online" in r.dataset],
  classic: ["These are fixed in both Classic and Enhanced.", r => "classic" in r.dataset],
  enhanced: ["These are fixed when you choose Enhanced.", r => "enhanced" in r.dataset],
  switch: ["You can turn the fix for each of these on or off in the game.", r => r.dataset.kind === "switch"],
  kept: ["These still happen in our game, the way they did in 1996, and there is no setting that changes them.", r => r.dataset.kind === "kept"],
  all: ["These are the bugs we have written down so far.", () => true],
};
const $ = id => document.getElementById(id);
const rows = [...document.querySelectorAll("#list details")];
const words = new Map(rows.map(r => [r, [".id", ".t", ".more"].map(s => r.querySelector(s).textContent).join(" ").toLowerCase()]));
let view = "all", size = PAGE;

function draw() {
  const q = $("q").value.trim().toLowerCase(), topic = $("topic").value, exact = /^[bn]\d+[a-z]?$/.test(q);
  const hit = rows.filter(r => VIEWS[view][1](r) && (!topic || r.dataset.topic === topic)
    && (exact ? r.id.toLowerCase() === q : q.split(/\s+/).every(w => words.get(r).includes(w))));
  const shown = new Set(hit.slice(0, size));
  for (const r of rows) r.hidden = !shown.has(r);
  for (const b of document.querySelectorAll("#views button")) b.setAttribute("aria-pressed", b.dataset.view === view);
  $("what").textContent = VIEWS[view][0] + (q || topic ? ` ${hit.length} ${hit.length === 1 ? "match" : "matches"}.` : "");
  $("none").hidden = hit.length > 0;
  $("pages").hidden = !hit.length;
  $("next").hidden = hit.length <= size;
  $("pos").textContent = `Showing ${shown.size} of ${hit.length}`;
}

$("views").onclick = e => { const b = e.target.closest("button"); if (b) { view = b.dataset.view; size = PAGE; draw(); } };
$("q").oninput = () => { if ($("q").value.trim()) view = "all"; size = PAGE; draw(); };
$("topic").onchange = () => { size = PAGE; draw(); };
$("next").onclick = () => { size += PAGE; draw(); };

// bugs.html#B14 opens that bug.
function follow() {
  const r = rows.find(r => r.id.toLowerCase() === location.hash.slice(1).toLowerCase());
  if (!r) return;
  view = "all"; $("topic").value = ""; $("q").value = r.id; size = PAGE; r.open = true;
  draw();
}
$("tools").hidden = false;
draw();
follow();
addEventListener("hashchange", follow);
