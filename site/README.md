# The website

One static page, no build step. The art is our own; no game asset goes here (`NOTICE`).

- Preview: `python3 -m http.server -d site`
- Hosting: Cloudflare Pages project `open-lords2`, output directory `site`, no build command.
- Download links go to GitHub's `releases/latest`, so a release needs no change here.
- The domain is written in `index.html`, `robots.txt` and `sitemap.xml`.
- `_headers` keeps the `pages.dev` copy out of search engines.
- `icon.svg` is a copy of `tools/run/icon/open-lords2.svg`.
- Fonts: Grenze Gotisch and Alegreya Sans, SIL Open Font License (`fonts/`).
