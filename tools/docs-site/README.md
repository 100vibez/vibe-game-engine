# Build the manual and engineering handbook

Use Node 24, npm, Git and Python 3.10 or later in a trusted checkout.
From the repository root run the following commands.

```sh
cd tools/docs-site
npm ci
npm run build
npm test
python3 -m http.server 8000 --bind 127.0.0.1 --directory ../../target/docs-site
```

Open [the preview](http://127.0.0.1:8000/). Use Ctrl+K or Cmd+K to search
the current collection. Escape closes search. Follow the Markdown link on
a page to read the agent export. Chapter links and text work without scripts.
Check the menu at phone width, tab through the controls and test a deep link.

The build regenerates the requirements catalog, clears its output directory
and writes separate HTML, Markdown, route manifests, Pagefind indexes and
llms.txt files. Serve over HTTP so search can fetch its index. Set DOCS_URL
to the deployment root without a trailing slash and DOCS_VERSION to next or
a release version. Use a clean checkout for publishable revision links.

The manual takes its chapter list from docs/SUMMARY.in.md and runnable
tasks from tasks.json. Keep task IDs stable across title changes. Each
export describes what to run and what to expect. Collect actual results
separately. The engineering collection includes design chapters, decisions,
requirements and development records. Browse history from its landing page.
Historical pages are excluded from search and the agent index.

Both collections are intended for public reading. Review a new source before
adding it. The documentation maintainers own the input lists in corpus.mjs
and the publication checks. Keep the existing book online during evaluation.

## Find a record or switch versions

In the handbook, search for a full requirement or decision ID to put that
record first. Select **Include historical material** to also search the
separate archive. The requirements index filters by area and status. Without
scripts the entire index remains readable.

When moving a manual page, change the key in guide-ids.json and retain its
value. Assign a unique value for each new chapter. For deployments with
more than one version, set DOCS_VERSIONS to a comma-separated list such
as `next,1.0.0` and serve each output under its version directory. The
selector looks up the current ID in the destination collection and reports
an unavailable page when the ID is absent. Only list deployed versions.

## Illustrate a guide

Use the stable guide ID in `src/Illustration.astro`. Place a capture after
the introduction and give readers a detail to look for in the caption.
For comparisons keep the camera, resolution and scene fixed while varying
one setting. Ship the default frame and caption in HTML. Enable controls
from `manual.js` so the page works with scripting disabled.

The normal build needs no GPU. It copies the editor snapshots listed in
`build.mjs` from the editor tests. After a layout change, check the numbered
buttons against the viewport snapshot. The display face in `visuals/` is the
Latin variable font from `@fontsource-variable/space-grotesk@5.3.1`. Keep its
OFL license alongside the font.

To refresh the other pictures, run these from the repository root with a
working GPU and the engine build dependencies installed.

```sh
node tools/docs-site/studio/capture.mjs
VIBE_REQUIRE_GPU=1 cargo test --locked -p platformer the_pictures_of_a_walk_through_the_level
VIBE_REQUIRE_GPU=1 cargo test --locked -p sprite-game the_score_and_the_end_message_in_the_font_of_the_menus
```

Review the PNGs in `target/manual-studio/` and copy the approved frames into
`tools/docs-site/visuals/`. Relay shows bloom, the brass spheres show roughness,
and Solarium shows exposure and sun shadows. The simple scene comes from the
example's scene builder. For the platformer use the 480 × 270 captures
`mid-jump.png`, `high-platform.png`, `planks.png` and `far-end.png` from
`target/platformer/`. Copy `target/sprite-game/play-1080p.png` to
`tools/docs-site/visuals/meadow.png` for Fallen Stars. Rebuild and compare
the results on desktop and a phone.
Check the full-size links, toggle bloom, drag the shadow divider and use
the keyboard to change roughness and exposure.
