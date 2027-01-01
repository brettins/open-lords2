---
name: close-out
description: Close out a merged pull request on brettins/open-lords2. Confirm the fix on the build made from the merge, headless, then hand the issue to QA with steps to confirm and before and after pictures, then close it or put it in review. Use after your own PR is merged: the session that opened it closes it out. Another session uses it only when the author session no longer exists, or when asked to close out such a PR.
---

# Close out a merged PR

The session that opened the PR closes it out, as its last step, as soon as it learns of the
merge; it does not wait to be asked or hand it on. Another session does so only when the author
session no longer exists (archived, or gone from the session list), and says so on the note's
**Tested on:** line.

The rule is docs/agents.md *Closing out*. Merged is not done: the issue is closed or goes to
review only after the fix was tested on the build made from the merge.

Every picture and recording comes from the game itself: that build, and for "before" a build
of the merge's parent, launched as in section 3 and driven through its own inputs. A test, an example program or any other code that draws frames
without running the game is never evidence. If the real run cannot be done, the result is
`Could not test` (#314). The note is a QA hand-off: a
person who has never seen the session must be able to follow its steps and know what was and
was not tested.

`node tools/pm/close-out.js` is the project manager's check for merged PRs nobody closed out.

## 1. Sort it

Read the PR and each issue it names (`Fixes`, `Closes`, `Refs`).

- Tooling, docs, tests, a refactor, or a rule no screen, sound or control shows: write one
  line on the PR, `No QA needed: <why>`, then do sections 8 and 9 and stop.
- Anything a player sees, hears or feels: go on. Section 6 says whether it ends closed or in
  review.

## 2. Get the build

```bash
gh release view nightly --json targetCommitish --jq .targetCommitish
git merge-base --is-ancestor <merge> <nightly commit> && echo nightly has it
```

- The nightly has it: `gh release download nightly --pattern '*.AppImage'` into a new folder,
  then `./<file>.AppImage --appimage-extract` and run `squashfs-root/l2-game` as section 3 shows.
- It does not: `bash tools/run/agent.sh cargo build -p l2-game --release` from a checkout of a
  `main` commit that contains the merge; the sandbox gives it a target folder of its own. One build serves
  every merge it contains.

Write down the commit. The title screen prints it bottom-left as `BUILD <sha>`.

## 3. Run it where nobody sees or hears it

On Linux, `.claude/hooks/run-guard.js` refuses a bare `xvfb-run`, `xdotool` or built binary:

- A build of this checkout: `bash tools/run/agent.sh start --release`, which prints its
  `LORDS2_REMOTE`; `bash tools/run/agent.sh x xdotool …` reaches its display.
- Another binary (the nightly): `run` gives it a display of its own and no remote folder,
  and `x` does not reach that display, so the remote folder and any `xdotool` go inside the
  one command:
  `bash tools/run/agent.sh run sh -c 'LORDS2_REMOTE=<scratch>/remote exec squashfs-root/l2-game "$(node tools/paths.js LORDS2_DIR)" --no-sound'`

Where that hook is not in force, every run gets all of:

```bash
export HOME=<scratch>/home XDG_DATA_HOME=<scratch>/home/.local/share XDG_CONFIG_HOME=<scratch>/home/.config
export LORDS2_SAVES=$XDG_DATA_HOME/open-lords2/saves LORDS2_REMOTE=<scratch>/remote
export PULSE_SERVER=unix:<scratch>/no-audio PIPEWIRE_REMOTE=<scratch>/no-audio
unset WAYLAND_DISPLAY DISPLAY XAUTHORITY
xvfb-run -a -s "-screen 0 640x480x24 -nolisten tcp" <l2-game> "$LORDS2_DIR" --no-sound
```

- A save the report names is copied into `$LORDS2_SAVES`, never opened in place.
- Copy a `prefs.ini` in as well. Without `Magic=2028` the game ignores it and goes full screen.
- Set `PlayerName=Player` in that scratch `prefs.ini`. No picture that goes to GitHub shows a
  person's name. A save made under someone's own name draws it on battle prompts, result
  scrolls and setup pages: use a new game, or keep those screens out of the picture, and look
  at every frame for a name before it is uploaded.
- Drive it by appending lines to `$LORDS2_REMOTE/in`: `click x y`, `rclick x y`, `key escape`,
  `hold wasd`, `release wasd`, `text abc`, `shot name`, `close`
  (`crates/l2-game/src/remote.rs`). `$LORDS2_REMOTE/status` names the screen on top.
- `shot name` writes `name.ppm`; `magick name.ppm name.png`. Read every frame you rely on.
- The remote sends no letter key, double click or bare pointer move, and its frames leave
  the pointer out. For those, use `xdotool` and `ffmpeg -f x11grab -draw_mouse 1` against the
  run's own `DISPLAY`, after `xdotool windowfocus`. Never against the desktop's display.
- Give each run its own name and folder. A second game started on a live run's remote
  folder reads the same commands.
- Keep the command exactly as launched, and how the run was driven: both go on the note's
  **Run:** line.
- For sound (music, effects, speech), record with the `record-sound` skill. Never start a
  recorder or an audio server by hand.
- End what you started: section 8.

## 4. Test it and take the pictures

Follow the issue's **Where** and **Looks right when**, or its report. Keep the full frames
in `docs/shots/close-out/<pr>/`, named `after-<what>-<sha8>.png`. Git ignores the folder;
never commit a frame: frames are working files.

Before: build the merge's parent (`<merge>^`) the same way and take the same screen in the
same state. Never the PR's `docs/shots/<branch>/`: some of its frames come from
`screens_shoot.rs`, which draws in-process.

Stop at what you can reach. A state you could not reach goes under **Not covered by this test**.

For the note, show the whole frame, before and after, at a size a person can read on a
large screen. A crop the size of a thumbnail is not a picture.

- A 640x480 capture is scaled by a whole number with nearest-neighbour, so pixels stay crisp:
  `magick <frame>.png -filter point -resize 300% -strip PNG24:<issue>-after.png` (1920x1440).
- A change about wide or high-resolution drawing is captured at 1920x1080 or larger, not scaled up.
- Before and after are the same screen at the same scale.
- When the change is small on the frame, add a second pair: the changed area cut out and
  scaled up the same way, `<issue>-zoom-before.png` and `<issue>-zoom-after.png`.
- PNG only, never a lossy format or a reduced palette. A few MB a file is fine.

Hosting: pictures are GitHub attachments, uploaded through the maintainer's own signed-in
Chrome with the Claude in Chrome tools; they post under the maintainer's account, not
`brettins-ai`. A click on one opens it at full size. Release assets download when clicked and
are not used. The attachment is the copy that lasts; the frame is never committed.

1. Pick the connected browser that is signed in to GitHub and open any issue of the
   repository in a tab of your own. If the page says "Sign in to comment", stop: see below.
2. The comment box has no file input until its "Paste, drop, or click to add files" button
   makes one and opens a file picker. In the page, patch `HTMLInputElement.prototype.click`
   so a `type=file` input is given an `aria-label`, made visible and appended to
   `document.body` instead of opening the picker; then click that button from script. `find`
   now returns the input.
3. `file_upload` the pictures to it, under 10 MB a call. GitHub writes one `<img ... alt="<file
   name>" src="https://github.com/user-attachments/assets/<id>">` line per file into the
   comment box. Read the box, keep the name-to-URL pairs, and empty the box. The input is
   used up: make a new one for the next batch. **Never press Comment.** The box is only a way
   to get URLs.
4. GitHub refuses uploads after about a hundred in a few minutes (`Failed to upload` lines in
   the box). Stop, wait a quarter of an hour, and send the refused files again in small batches.
5. Put the URLs in the note as `![what it shows](<url>)`. An attachment that no posted
   comment uses yet answers 404 to anyone else; after posting, fetch every URL in the note and
   check each answers 200.
6. Close your tab.

When his Chrome is not running or not signed in, the hand-off is posted with
`**Pictures:** pending` and the project manager is told in the same turn. Never a path, never
a release link.

## 5. Write the note

One note on each issue the PR names, or on the PR when it names none. This shape and no
other section:

```markdown
**Ready for QA: <the fix in a player's words, as what is now true>**

**Fix is in:** nightly build of <date> or later (commit `<sha8>`). Fixed by PR #<n>.

**Tested on:** <system>, <automated run with no screen attached | played by hand>, <window size or full screen>, <single player | network>. **Not tested on:** <every platform, size and mode not run: Windows, full screen, wide screen, 4K, a network game, as apply>.

**Run:** <for each build: `<the command as launched, with <scratch> and $LORDS2_DIR in place of paths on this machine>`, driven by <the remote-control file | xdotool on the run's own display | a person playing>>.

**Result: <Fix confirmed | Fix confirmed, with gaps | Fix not confirmed | Could not test>** (see "Not covered")

**Steps to confirm**
1. <one action, from starting the game, in the words on the menus>
2. ...

**Expected:** <what they should see. One sentence on how it looked before the fix.>

**Not covered by this test:** <each thing, or "nothing">

**Pictures:** <one line on what they show>

Before:

![<what it shows>](<attachment url of the before picture>)

After:

![<what it shows>](<attachment url of the after picture>)
```

- Never write "reproduced" about a fix: to a tester it means the bug was seen.
- The result is one of the four phrases. `Fix confirmed, with gaps` when the change was seen
  and part of the issue was not run. `Could not test` when the thing the issue reports was never reached, or the build
  before the fix did not show it. `Fix not confirmed` when it was reached and still looks wrong, or when the
  reported problem shows again even once: `with gaps` is for what was not run, never for a run
  that failed (issue 239, PR 248). `Could not test` also when the game itself could not be run
  and driven: no other program's output stands in for it.
- No commit hash or file path in the title or the steps. A stranger with the build follows
  the steps from the title menu.
- **Tested on** is what this run was, not what the maintainer plays on. When the build tested
  is older than the nightly named, say which commit was tested and list the nightly itself as
  not tested.
- A hand-off for a visible change always shows its pictures in the note. If no picture
  exists, take one from a real run, or the result is `Could not test`. Only a change with
  nothing to see has no pictures, and its note says `**Pictures:** none:` and why. Never name
  a folder, a file on someone's disk, or `docs/shots/` in anything posted to GitHub: upload the
  picture and show it. The **Run:** line writes paths as `<scratch>` and `$LORDS2_DIR`.
- Something seen on the way that is not this fix goes to the project manager, not in the note.

Text for GitHub goes through the copy review (docs/agents.md *Before a push*, step 5).
To correct a note, replace it in place and never add a second one:
`node tools/review/edit-comment.js <comment-id> <file>`. `gh issue comment --edit-last` edits
the machine account's newest comment, which can be another session's.
Posting notes in a shape the maintainer has not seen: post one, show it, then the rest.

## 6. Close it or put it in review

Unless the result is `Fix not confirmed` (section 7), decide what the run settled
(docs/agents.md *Closed means checked*):

- **A fact fix**: a fix whose rightness a run of the game settles (where a box is drawn, what it
  says, what a key, click or drag does, a count on a panel, whether a message arrives, a crash, an
  AI's choice), with nothing a person must judge. When its result is `Fix confirmed`, or
  `Fix confirmed, with gaps` whose gaps leave out nothing the issue
  reported, and the same save and steps showed the problem on the build before the fix: close it.

  ```bash
  gh issue edit <n> --remove-label "needs play check"   # only when it carries it
  gh issue close <n> --reason completed
  ```

  Read it back: `issue(number:<n>){state status{name}}` reads `CLOSED` and `Done`.

- **A fact fix whose result is `Could not test`**: it ends open, with Status `In review` and its
  note, and no `needs play check`. It is not on the play checklist (section 10). A later run of
  the real game that settles it closes it under the first bullet, with its result in place of
  the note (section 5).

- **Anything else**: a fix a person must judge, `Could not test` or not (how it feels or sounds,
  or it needs what no run has: a Mac, the speed on a 4K screen, two people playing over a real
  network), or gaps that hold what the issue reported and that no run can cover. A gap a run can
  cover is run before the note is posted. The issue ends open, with GitHub's issue Status `In review` and the label `needs play check`.

Use `node tools/pm/status.js <n> review` when the checkout has it, with `--no-play-check` for
a fact fix whose result is `Could not test` (it takes the label off one that has it). Otherwise:

```bash
gh issue reopen <n>                      # only when the merge closed it
gh issue edit <n> --add-label "needs play check"   # not for a fact fix whose result is `Could not test`
gh api graphql -f query='{repository(owner:"brettins",name:"open-lords2"){planningStatuses(first:20){nodes{id name}} issue(number:<n>){id}}}'
gh api graphql -f query='mutation{setIssueStatus(input:{issueId:"<issue id>",statusId:"<In review id>"}){clientMutationId}}'
```

Reopen first: a reopened issue comes back as `Backlog`. Read it back with `issue(number:<n>){state status{name}}`.
Never close an issue in review that carries `needs play check`, or set it `Done`: both are the
maintainer's. Remove `needs play check` only before closing a fix the run settled, in section 7,
or from a fact fix whose result is `Could not test`.

Then, unless it is a fact fix whose result is `Could not test`, put it on the QA board, the project
https://github.com/users/brettins/projects/1 (view "QA"): the issue is an item there with **Area**
set to the part of the game it is in and **QA result** `Not tested`.

```bash
gh project view 1 --owner brettins --format json --jq .id          # project id
gh project field-list 1 --owner brettins --format json             # Area, QA result and their option ids
item=$(gh project item-add 1 --owner brettins --url https://github.com/brettins/open-lords2/issues/<n> --format json --jq .id)
gh project item-edit --project-id <project id> --id "$item" --field-id <QA result id> --single-select-option-id <Not tested id>
gh project item-edit --project-id <project id> --id "$item" --field-id <Area id> --single-select-option-id <area option id>
```

`item-add` returns the item an issue already has, fields kept. The machine account writes to
the project; if a command is refused, send the project manager the issue and its Area.

## 7. The fix is not confirmed

The result reads `Fix not confirmed`. The issue goes back to the session that owns it and is
never put in front of the maintainer to check:

```bash
gh issue reopen <n>                      # only when the merge closed it
node tools/pm/status.js <n> todo
gh issue edit <n> --add-label "fix not confirmed" --remove-label "needs play check"
```

Tell the project manager in the same turn, with the issue, the build and what the frame
showed. The fix is new work for the owning session, normally this one, on a new PR.

## 8. Clean up the headless runs

Before the report, end every run this close-out started, failed or not. In each worktree it
used:

```bash
bash tools/run/agent.sh stop      # every game, display, recorder and audio server it started
bash tools/run/agent.sh status    # prints <sandbox>
grep -lzxF "L2_SANDBOX=<sandbox>" /proc/[0-9]*/environ   # prints nothing
```

`status` alone lists only games from `start`; a run or an `exec` has no line there.

Then look for anything started outside `agent.sh`, such as an Xvfb, a game, a private
`pipewire` or `wireplumber`, or a `pw-record`. Stop only what this session started, by its
process id; ask the project manager about any other. Delete the recordings once the note is
posted. On 2026-12-14 these were left from earlier close-outs: two headless games, their
displays, a private pipewire and wireplumber, four idle Xvfb and a recording script that
started over when its first run was stopped (#329).

## 9. Remove the worktree, the build and the branch

Every merged PR ends here, docs and tooling too. Copy out first any git-ignored file the note
still needs, such as a picture in `docs/shots/`. Then, in the PR's worktree and in each worktree
this close-out made:

```bash
bash tools/run/retire.sh <PR>     # the close-out's own worktrees first, the PR's last
cd <main checkout>                # the folder you were in is gone
```

It checks that the PR is merged and that nothing here is uncommitted, unpushed or stashed, then
stops what the sandbox started and removes the worktree, its sandbox (build output included) and
the local branch. Run from the main checkout, it keeps the checkout and switches it to `main`.
When it refuses over work, push the work to a new branch, or drop it if it is yours and finished
with. Then put the worktree back at the PR's head, on the PR's branch or detached as it was, and
run it again; never force it.

It acts only on the worktree it is run from. Never run it in, or delete, a worktree this session
did not make. A target folder you made outside the sandbox and an unpacked nightly are yours to
delete by hand.

## 10. Report

One row per PR: PR, issue, build commit, result, note posted. Then what needed no QA and
why, and every **Not covered**.

The project manager keeps the maintainer's play checklist. Send them three lists
with the report, two for the checklist and a third that stays off it: each issue newly In review
that carries `needs play check`, with one line of at most fifteen words on what to do and what
should be seen; each issue closed since the last run, by the maintainer or by section 6; and each
fact fix left In review with the result `Could not test`, with what stopped the run.
