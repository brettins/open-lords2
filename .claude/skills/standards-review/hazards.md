# Hazards: the bug classes lords2 has shipped before

Walk every item against the diff. Where a lesson is written down, the item names the place.

## Against the original

Items 1 to 5 need the original's code. Read the cited function with
`node tools/oracle/dossier.js <address>` and `tools/oracle/decomp/`; where those are not
available (in CI they are not), mark the finding `[I]`.

1. **Wrong moment.** The body matches the original function, but runs on a different event,
   phase or screen than the original's caller. Find the trigger first. `.claude/agents/oracle-check.md` step 5.
2. **A guard dropped or added.** Every `if` the original tests, and none it does not.
3. **A constant from the wrong place:** offset, count, threshold, table index, coordinate,
   or the right number read from the wrong table or field.
4. **A number that agrees is not a reading.** Comparison sense, fallback, index base, loop
   bound and signedness are read off the instruction, not inferred from a save value
   that matches. `docs/agents.md` *A number that agrees is not a reading*, C273.
5. **Citing is not reading.** A comment names an address or `Readme.txt` and the code does
   something else. `docs/agents.md` *Citing an oracle is not reading it*.
6. **An original bug fixed in place.** A reproduced defect is fixed only behind a `Quirk`, and
   every `Quirk` is read by the simulation. `docs/bugs.md` §6, `crates/l2-net/src/quirks/mod.rs`.

## Inside the engine

7. **One member of a class.** A change to a function, field or rule reaches one caller or
   path and misses its siblings: preview and apply, host and joiner, save and load, every
   caller of a constructor that gained a parameter. Enumerate the callers. `docs/agents.md`
   *The correction that identifies a class must enumerate the class*.
8. **Determinism.** A float where order matters, an unseeded RNG, iteration in hash order,
   the wall clock in the simulation, presentation state in the digest. `docs/netcode.md`.
9. **Wire and save formats.** A field the codec does not carry, a `Quirk` bit moved or
   reused, a save change without its version. `crates/l2-net/src/quirks/mod.rs` *the bit
   positions are pinned*.
10. **The explanation is there, the work is not.** A correct comment sits above the step it
    describes, and the step is missing. `docs/agents.md` *A correct explanation sitting
    directly above the omission it describes*.

## Tests and checks

11. **A test that passes with its line deleted.** Every new assertion names the line its
    ablation deletes. Read the test and judge whether deleting that line would fail it; do
    not edit the tree. `docs/agents.md` *Ablate the line, or you have not tested anything*.
12. **The picture driven from the wrong field.** The test sets the field the code is not
    reading. `docs/agents.md` *A test that drives the picture from the wrong field passes for ever*.
13. **A test that asserts the defect.** It pins today's wrong output as correct.
    `docs/agents.md` *A test that asserts the defect is not an accidental pass — it is worse*.
14. **A check that passes for an accidental reason,** or one aimed at the wrong object.
    `docs/agents.md` *A check that passes for an accidental reason looks exactly like one that
    passes*, *A check that names a specific object is only as good as the name*.
15. **A hand-staged fixture** that skips the road the real game takes.
    `docs/agents.md` *A hand-staged fixture can manufacture a finding, and it will be believed*.

## Files that are claims

16. **A ledger merged by position.** Figures, the census, `docs/*.json`, symbol tables: they
    state the project's current state, and a merge must recompute them, not splice lines.
    `docs/agents.md` *A file that looks like data is usually a claim, and claims cannot be merged positionally*.
