# ADR-0134: Separate publication of the manual and engineering handbook

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25. The manual and the handbook are built as separate sites by `tools/docs-site` (#1056, #1065, #1071) and published from `develop` |
| Date | 2026-12-17 |
| Serves | Documentation tooling, issues #1045, #1047 and #1048. No change to engine behaviour. |

## Context

The current book puts requirements in the same navigation as first-use guides.
Some source links point to records absent from the table of contents, so checking
the files alone misses broken links after rendering (#1046). A game developer wants
to complete a task. A contributor reviewing the same feature wants to inspect the
criteria and evidence behind it.

## Options considered

- Keep mdBook and override its templates. This preserves current commands and is
  sufficient for visual changes. We would own the record browser, export routes
  and coordination between separate books.
- Use Astro with custom layouts and static search through Pagefind. Each document
  type can have its own layout and output routes. The cost is a web toolchain and
  responsibility for navigation, accessibility and upgrades. A documentation theme
  such as Starlight could reduce that cost if the custom layouts prove expensive.
- Write a renderer in Rust. This keeps one build language for the engine and site
  but makes the team responsible for Markdown processing, templates and search.

## Proposed decision

Build separate static artifacts from the same commit, with shared typography, colours
and controls. Keep the sources in place. Start with a local study using existing
tools. Evaluate custom Astro layouts against the same tasks before adopting any new
dependency. The [publication contract](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/process/documentation.md#publication-contract)
defines the outputs and the checks before moving traffic.

## Consequences

The current book remains the published version. Compare build time and first-search
cost on the same machine and revision. Require independent search indexes, tested
deep links, raw text for agents and a named maintenance owner. If the trial fails,
retain mdBook and the source-link fixes. Decide handbook access and hosting separately.
