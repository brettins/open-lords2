---
name: close-out
description: Close out a merged pull request on brettins/open-lords2. Reproduce the fix on the build made from the merge, headless, then put the issue in review with a note and before and after pictures. Use after the maintainer merges, when asked to close out a PR or an issue, or when `node tools/pm/close-out.js` lists anything.
---

# Close out a merged PR

The rule is docs/agents.md *Closing out*. Merged is not done: the issue goes to review only
after the fix was seen on the build made from the merge. The note reports what was run and
seen. It never says "fixed" or "works"; the maintainer decides that by playing.

`node tools/pm/close-out.js` lists what is waiting. Work newest first.

## 1. Sort it

Read the PR and each issue it names (`Fixes`, `Closes`, `Refs`).

- Tooling, docs, tests, a refactor, or a rule no screen, sound or control shows: write one
  line on the PR, `Close-out: skipped, <why>`, and stop.
- Anything a player sees, hears or feels: go on.

## 2. Get the build

```bash
gh release view nightly --json targetCommitish --jq .targetCommitish
git merge-base --is-ancestor <merge> <nightly commit> && echo nightly has it
```

- The nightly has it: `gh release download nightly --pattern '*.AppImage'` into a new folder,
  then `./<file>.AppImage --appimage-extract` and run `squashfs-root/l2-game`.
- It does not: `cargo build -p l2-game --release` from a checkout of a `main` commit that
  contains the merge, with `CARGO_TARGET_DIR` set to a folder of its own. One build serves
  every merge it contains.

Write down the commit. The title screen prints it bottom-left as `BUILD <sha>`.

## 3. Run it where nobody sees or hears it

Use `tools/run/agent.sh start` when the checkout has it. Otherwise every run gets all of:

```bash
export HOME=<scratch>/home XDG_DATA_HOME=<scratch>/home/.local/share XDG_CONFIG_HOME=<scratch>/home/.config
export LORDS2_SAVES=$XDG_DATA_HOME/open-lords2/saves LORDS2_REMOTE=<scratch>/remote
export PULSE_SERVER=unix:<scratch>/no-audio PIPEWIRE_REMOTE=<scratch>/no-audio
unset WAYLAND_DISPLAY DISPLAY XAUTHORITY
xvfb-run -a -s "-screen 0 640x480x24 -nolisten tcp" <l2-game> "$LORDS2_DIR" --no-sound
```

- A save the report names is copied into `$LORDS2_SAVES`, never opened in place.
- Copy a `prefs.ini` in as well. Without `Magic=2028` the game ignores it and goes full screen.
- Drive it by appending lines to `$LORDS2_REMOTE/in`: `click x y`, `rclick x y`, `key escape`,
  `hold wasd`, `release wasd`, `text abc`, `shot name`, `close`
  (`crates/l2-game/src/remote.rs`). `$LORDS2_REMOTE/status` names the screen on top.
- `shot name` writes `name.ppm`; `magick name.ppm name.png`. Read every frame you rely on.
- The remote sends no letter key, double click or bare pointer move, and its frames leave
  the pointer out. For those, use `xdotool` and `ffmpeg -f x11grab -draw_mouse 1` against the
  run's own `DISPLAY`, after `xdotool windowfocus`. Never against the desktop's display.
- Give each run its own name and folder. A second game started on a live run's remote
  folder reads the same commands.
- End what you started (docs/agents.md *Clean up processes you start*).

## 4. Reproduce and take the pictures

Follow the issue's **Where** and **Looks right when**, or its report. Keep the frames that
show the change in `docs/shots/close-out/<pr>/`, named `after-<what>-<sha8>.png`. Git ignores
the folder; never commit a frame (CLAUDE.md rule 1).

Before: the PR's own `docs/shots/<branch>/before-*` if it left one. Otherwise build the
merge's parent (`<merge>^`) the same way and take the same screen in the same state.

Stop at what you can reach. A state you could not reach goes under **Not checked**.

## 5. Write the note

One note on each issue the PR names, or on the PR when it names none:

```markdown
**Close-out of #<pr>** (merge `<sha8>`): reproduced | partly reproduced | did not reproduce

- **Ran:** <nightly `<sha8>` AppImage | release build of `<sha8>`>, headless, <frame size>.
- **Did:** <the steps, as a player would say them>
- **Saw:** <what the frames show>
- **Not checked:** <each thing, or "nothing">
- **See it yourself:** <menu path and keys, under a minute>
- **Pictures:** before `<file>`, after `<file>`, in `docs/shots/close-out/<pr>/` on the
  maintainer's machine. They are not on GitHub.
```

Text for GitHub goes through the copy review (docs/agents.md *Before a push*, step 4).
Show the before and after frames to the maintainer in your own chat.

## 6. Put it in review

The issue ends open, with GitHub's issue Status `In review` and the label `needs play check`.
Use `node tools/pm/status.js <n> review` when the checkout has it. Otherwise:

```bash
gh issue reopen <n>                      # only when the merge closed it
gh issue edit <n> --add-label "needs play check"
gh api graphql -f query='{repository(owner:"brettins",name:"open-lords2"){planningStatuses(first:20){nodes{id name}} issue(number:<n>){id}}}'
gh api graphql -f query='mutation{setIssueStatus(input:{issueId:"<issue id>",statusId:"<In review id>"}){clientMutationId}}'
```

Reopen first: a reopened issue comes back as `Backlog`. Read it back with `issue(number:<n>){state status{name}}`.
Never close the issue, set `Done`, or remove `needs play check`.

## 7. It did not reproduce

Say so in the note's first line. Add the label `did not reproduce`. Tell the project manager
in the same turn, with the issue, the build and what the frame showed. Do not fix it here.

## 8. Report

One row per PR: PR, issue, build commit, reproduced, note posted. Then what was skipped and
why, and every **Not checked**.

The project manager keeps the maintainer's play checklist. Send it two lists with the report:
each issue newly in review, with one line of at most fifteen words on what to do and what
should be seen; and each issue the maintainer has closed since the last run.
