# Releases

`<tag>.md` is the body of that GitHub release, written for players; `footer.md` is
appended to every release, nightlies and candidates included. A tag `v*` with no notes file
here fails the release workflow.

A version is finished on a branch of its own while `main` stays open for the next one (C419).
With v0.4.2 as the example:

1. **Cut** the branch when everything planned for the version is on `main`:
   `git push origin origin/main:refs/heads/release/v0.4.2`
2. **Open the release pull request** against `release/v0.4.2`: `docs/releases/v0.4.2.md`, and
   `0.4.2` in `crates/l2-game/Cargo.toml` and `Cargo.lock`. Its merge publishes
   `v0.4.2-rc.1`, a pre-release with all the downloads.
3. **Play the candidate.** In it, load a save made by the last release's build (`docs/agents.md`
   *A save format bump*). If it is refused, confirm the maintainer agreed before the merge that
   broke it, and say so in the notes under *Before you update*.
4. **Fix what it shows.** Branch from `origin/release/v0.4.2` and open the pull request against
   `release/v0.4.2`. Each merge publishes the next candidate. Only fixes for this version go
   in; anything else goes to `main`. A fix that changes a save format or the network protocol
   takes a save `VERSION` or protocol version that `main` has not used.
5. **Release.** Run the *CI* workflow by hand on `release/v0.4.2`, which tests Windows, Linux
   and Mac. Once it passes, and only when the maintainer says to release v0.4.2, run the
   *Release* workflow there with `publish` on, from the Actions page or with
   `gh api -X POST repos/brettins/open-lords2/actions/workflows/release.yml/dispatches -f ref=release/v0.4.2 -f 'inputs[publish]=true'`.
   It builds the last candidate's commit as `v0.4.2` and publishes it with the notes and
   downloads. It refuses a commit that has had no candidate, or no passing CI run started by hand.
6. **Bring it back to `main`.** On a topic branch from `origin/release/v0.4.2`, merge
   `origin/main`, and open a pull request to `main`. This one is merged with
   `merge_method=merge`, never squashed: later builds find the last release through its tag in
   `main`'s history.

Approvals, checks and close-outs are those of `docs/agents.md`. A close-out of a fix on a
release branch runs the candidate that contains its merge, and names that candidate on the
note's **Fix is in:** line. GitHub does not close a `Fixes #N` issue
when its fix merges to a release branch; after step 6, check that it is closed.
A build that failed for want of a machine is run again with *Re-run failed jobs*.
