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
