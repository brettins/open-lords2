# The website

Two static pages: the home page and the list of the original's bugs. The pixel art is our own, and
`tools/site/art/` draws it when the site is built. The only committed pictures are the three screenshots in `shots/`, which
show the original's art and are credited in the home page's footer (`NOTICE`). C412 in `docs/decisions.md` has the reasons.

- Build: `node tools/site/build.js <output folder>`. Preview: `python3 -m http.server -d <output folder>`.
- Hosting: GitHub Pages. `.github/workflows/site.yml` builds and publishes on each push to `main`,
  and again after a release or nightly build. The repository's Settings > Pages > Source is *GitHub Actions*.
- The bug list comes from `l2_net::Quirk`, `PRESENTATION`, the Enhanced lists and `docs/bugs.md`, all read from the last
  release's tag. In the pages, `<!--plain-->a<!--or-->b<!--end-->` shows `a` once that release has C444, and `b` before.
  `bugs.json` holds the plain words for a kept bug without a switch, and a title for one our game never had, which the page only counts. A new `docs/bugs.md` entry with
  no line there fails `tools/site/site.test.js`. Keep a line whose entry is renumbered or gets a switch until the release has the change too.
- The address comes from the Pages setting, so a domain set there needs no change here. The
  README's links name the address too; GitHub forwards the old one.
- Download links go to GitHub's `releases/latest`, so a release needs no change here.
- Art: pixels are drawn once and enlarged by whole numbers (`--px` in `style.css`), or they blur. All pictures share
  `palette.js`. `scene.js` is the home page's picture, `castle.js` its castle (after the original's royal castle, `Castle5.smk`, drawn by us), `parts.js` the bug list's field, the two stones behind the text and the marks,
  `sprites.js` the figures, `title.js` the lettering.
- Text never sits on a panel's edge, and each mark in the bug list differs by shape and has its word beside it.
- Font for headings: Pirata One (`fonts/`); the titles are set in UnifrakturCook and kept as dots (`lettering.js`). Both SIL Open Font License. Text is Verdana or the reader's own sans-serif.
