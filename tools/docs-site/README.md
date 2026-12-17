# Documentation interface pilot

Build from a trusted checkout using Git and Python 3.9 or later.

```sh
python3 -B tools/docs-site/build.py
python3 -B tools/docs-site/test_site.py
```

Open the two printed file URLs in a browser. Each run creates a fresh directory
under `target/docs-site/` to keep previous output out of both previews.
Neither output needs a server. The existing book and its deployment are unchanged.

- **Manual** renders the three tasks in [tasks.json](tasks.json) as static pages
  and exports the same instructions with the checkout revision in the generated
  tasks.json. The tasks are sample copy for this study. Their check level is
  `unrun` until someone exercises the games. Source links use the current commit.
- **Engineering** reads the [requirement validator](../../scripts/requirements_index.py)
  and shows the statements and criteria as escaped plain text. Open a row for
  its verification link. A status describes the record, not a fresh test run.

Press Cmd+K or Ctrl+K to search guide titles and objectives or requirement IDs
and titles. In the handbook, filter by area and state, then search for a record
outside the filter. Selecting it should clear conflicting filters and expand
the record. Check narrow screens with the navigation menu and confirm both
previews work independently. JavaScript controls search, filters and navigation
on small screens. Page content and expandable records are static HTML.

Keep this pilot local. The static exports provide separate inputs for review.
Decisions on hosting, access, versioning and production tooling remain open.
