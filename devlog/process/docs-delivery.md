# Publishing documentation candidates

The Docs workflow keeps publishing the book by default. Documentation candidates
runs with read access on pull requests and develop. Only successful develop pushes
produce the two retained artifacts. Both artifacts expire after 30 days.

## Rehearse locally

Use a clean checkout with mdBook, Node 24, Python 3.10+ and the engine build
prerequisites. Run from the repository root.

```sh
scripts/docs.sh build
python3 -B scripts/test_docs_package.py
(cd tools/docs-site && npm ci && npm run build && npm test)
cargo doc --locked --no-deps -p vibe-engine
python3 -B scripts/docs_package.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/pages
```

Open /next/index.html and follow both collections. Test a saved chapter URL
with a fragment, the Markdown downloads, search and /next/api/vibe_engine/.
The legacy root leads to the introduction. The combined print edition has a
retirement notice. Package tests exercise two candidate directories and a
return to the older revision with its indexes.

## Promote or restore

1. Record the successful develop run ID, head SHA and expiration of both the
   candidate and a known working fallback. Download both artifacts and inspect
   them locally. Confirm reader checks and publication review on #1045.
2. Before the first switch, set the repository variable DOCS_MANUAL_PUBLISH
   to true. Wait for any in-flight deployment to finish. Automatic book
   publication pauses while this variable is true.
3. Run Docs on develop with the reviewed run ID and output site. The workflow
   verifies the producing workflow, branch, event and outcome. Check the SHA
   in its summary, then verify revision.txt, the two searches and deep links
   on Pages. Record the result on the tracker.
4. To roll back, run Docs again with the saved earlier ID and site, or choose
   book to restore that run's original book. Check the old content and search
   again. To resume automatic book delivery, restore book first, then unset
   DOCS_MANUAL_PUBLISH. Refresh the fallback before its artifacts expire.

This path stages next only. Before the first stable release, add durable
version storage and preserve all existing immutable versions during promotion.

See the [proposed Workers deployment design](workers-deployment.md) for the separate development and production hosts.
