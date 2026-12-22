# Release notes

`<tag>.md` is the body of that GitHub release, written for players; `footer.md` is
appended to every release, nightly included. A tag `v*` with no notes file here fails
the release workflow: write the notes, then tag.

Before tagging, load a save made by the last release's build in this build (`docs/agents.md`
*A save format bump*). If it is refused, confirm the maintainer agreed before the merge that
broke it, and say so in the notes under *Before you update*.
