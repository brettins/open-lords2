# The website

Two static pages: the home page and the list of the original's bugs. The art is our own; no
game asset goes here (`NOTICE`). C412 in `docs/decisions.md` has the reasons.

- Build: `node tools/site/build.js <output folder>`. Preview: `python3 -m http.server -d <output folder>`.
- Hosting: GitHub Pages. `.github/workflows/site.yml` builds and publishes on each push to `main`,
  and again after a release or nightly build. The repository's Settings > Pages > Source is *GitHub Actions*.
- The bug list comes from `l2_net::Quirk`, `PRESENTATION`, the Enhanced lists and `docs/bugs.md`.
  `bugs.json` holds the plain words for a bug without a switch. A new `docs/bugs.md` entry with
  no line there fails `tools/site/site.test.js`.
- The address comes from the Pages setting, so a domain set there needs no change here. The
  README's links name the address too; GitHub forwards the old one.
- Download links go to GitHub's `releases/latest`, so a release needs no change here.
- `icon.svg` is a copy of `tools/run/icon/open-lords2.svg`.
- Fonts: Grenze Gotisch and Alegreya Sans, SIL Open Font License (`fonts/`).
