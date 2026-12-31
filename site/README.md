# The website

Two static pages: the home page and the list of the original's bugs. The art is our own; no
game asset goes here (`NOTICE`), and no picture file is committed: `tools/site/art/` draws each one when the site is built. C412 in `docs/decisions.md` has the reasons.

- Build: `node tools/site/build.js <output folder>`. Preview: `python3 -m http.server -d <output folder>`.
- Hosting: GitHub Pages. `.github/workflows/site.yml` builds and publishes on each push to `main`,
  and again after a release or nightly build. The repository's Settings > Pages > Source is *GitHub Actions*.
- The bug list comes from `l2_net::Quirk`, `PRESENTATION`, the Enhanced lists and `docs/bugs.md`.
  `bugs.json` holds the plain words for a bug without a switch. A new `docs/bugs.md` entry with
  no line there fails `tools/site/site.test.js`.
- The address comes from the Pages setting, so a domain set there needs no change here. The
  README's links name the address too; GitHub forwards the old one.
- Download links go to GitHub's `releases/latest`, so a release needs no change here.
- Art: pixels are drawn once and enlarged by whole numbers (`--px` in `style.css`), or they blur. All pictures share
  `palette.js`. `scene.js` is the castle, `parts.js` the bug list's field, the frame, the ground, the map and the marks,
  `sprites.js` the figures, `title.js` the lettering.
- Text never sits on the stone frame, and each mark in the bug list differs by shape and has its word beside it.
- Font for headings: Jersey 15, SIL Open Font License (`fonts/`). Text is Verdana or the reader's own sans-serif.
