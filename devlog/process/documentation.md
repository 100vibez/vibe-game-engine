# Maintaining the manual and engineering handbook

The [manual](https://docs-next.vibe-engine.com/) helps people build a game.
The [engineering handbook](https://dev-next.vibe-engine.com/) explains how the
engine works and how to verify it. Both are public development builds. Check the
revision before following instructions for a particular checkout.

## Where to change a fact

Update the source below and link to it from other pages. Check claims about
existing behaviour against the code and tests on the latest `develop`.

| Information | Source to edit |
|---|---|
| How to complete a task, use a format or recover from an error | The relevant [manual chapter](../../docs/SUMMARY.in.md). Keep enough detail there to finish without the handbook. |
| Available features | [User overview](../../docs/getting-started/features.md) and [rendering matrix](../../docs/rendering/feature-matrix.md) for engineering detail. |
| API behaviour, units and defaults | Rust doc comments on the exported items. Check feature flags in the crate manifests. |
| How to start | [Repository README](../../README.md) for the first run, crate READMEs for entry points and [example](../../examples/) READMEs for the scene, command and expected result. |
| Required behaviour and verification | [Requirements](../../docs/requirements/README.md) own the criteria, status and named checks. |
| Why a design was chosen | [Decision records](https://github.com/100vibez/vibe-game-engine/tree/develop/docs/decisions). Check amendments and acceptance evidence. Follow the [numbering guide](../../docs/decisions/README.md) for older citations. |
| Current implementation and evidence | [Subsystem map](../architecture/README.md), [dated status](../status/) and [test procedures](../testing/). Link to the test or inspection and its results. |
| Plans and active work | [Roadmaps](../roadmap/) for sequencing. [Issues](https://github.com/100vibez/vibe-game-engine/issues) for claims, progress and blockers. |
| Earlier work | [Research](../research/README.md) for studies, [measurements](../measurements/) for dated results and [archive](../archive/) for history. Cite the date and link to later decisions. |
| Contributor process | [Git workflow](../../GIT_WORKFLOW.md) for branches and merges, [lifecycle](sdlc.md) for gates and parallel work, [contributing guidelines](../../CONTRIBUTING.md) for standards and CI. |
| Changes for users and release scope | [Changelog](../../CHANGELOG.md) for user-visible changes, [migration guide](../../docs/shipping/migrate.md) for upgrade steps and [release evidence](../releases/README.md) for coverage by target. |

## How to document a change

1. Claim the issue using the [Git workflow](../../GIT_WORKFLOW.md). Follow the
   [lifecycle](sdlc.md) for behaviour changes or its maintenance path for corrections.
2. Give the working directory, prerequisites, feature flags, downloads and any
   files the command replaces. Show the expected result and recovery steps.
   Use a compiled example where possible. Label incomplete fragments.
3. For a new manual chapter, track its source, list it in
   [SUMMARY.in.md](../../docs/SUMMARY.in.md) and assign a unique
   [guide ID](../../tools/docs-site/guide-ids.json). Preserve the ID on moves.
   Update [runnable tasks](../../tools/docs-site/tasks.json) when their commands
   or effects change. Keep task IDs stable.
4. Check the [collection rules](../../tools/docs-site/corpus.mjs). Design pages,
   feature matrices, requirements, decisions and development records go to
   the handbook. A listing in the book alone does not ensure a manual page.
   The build generates the catalog, `docs/SUMMARY.md`, Markdown exports,
   `llms.txt` and search indexes. Edit their inputs.
5. Link the issue, relevant requirements and decisions in the pull request.
   Identify the affected guide and report what you ran, observed or skipped.

## Example of a trace

For a change to undo after Play, start with the
[Stop instructions](../../docs/editor/projects-and-scenes.md#play-pause-and-stop).
Compare the default and the point at which the command expires with
[REQ-EDITOR-262](../../docs/requirements/editor/REQ-EDITOR-262.md).
The [Play checks](../testing/guide-checks.md#play-and-stop) connect the issue,
decisions and tests to the observations still needed in the editor.

## Screenshots and comparisons

Capture the running example or use a reviewed editor snapshot. Follow the
[capture instructions](https://github.com/100vibez/vibe-game-engine/blob/develop/tools/docs-site/README.md#illustrate-a-guide).
Record the revision, command or test, scene, settings, resolution, platform,
graphics backend and source frame in the pull request so another contributor
can reproduce it. Note crops or annotations and keep asset licences with the
assets. For a comparison, hold the camera and scene fixed and vary one setting.
Check the caption, alternative text and full-size image against the result.
Check numbered callouts again after a layout change.

## Check the rendered result

From the repository root with mdBook, Python 3.10+ and Node 24, run

```sh
scripts/docs.sh build
(cd tools/docs-site && npm ci && npm run build && npm test)
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/docs-site
```

- The first command builds the [Pages book](https://100vibez.github.io/vibe-game-engine/)
  in `target/book` and checks source links and rendered local links and anchors.
  Inspect affected book chapters there.
- Open the [split preview](http://127.0.0.1:8000/). Follow links from the
  reader's starting page, including saved fragments and links between collections.
  Check external targets, search, Markdown downloads, phone layout, keyboard
  navigation and reading without scripts. On moves, check the old URL too.
- For changed examples, follow the [guide checks](../testing/guide-checks.md)
  and run the affected task. Record what you saw separately from compilation.
  Use the [Worker preview](workers-deployment.md#build-the-development-pair-locally)
  to check host routing and matching rustdoc.

## Publication contract

[Documentation candidates](../../.github/workflows/docs-preview.yml) builds
both collections on pull requests and pushes to `develop`. Pull request
artifacts are for review only. The [development workflow](../../.github/workflows/docs-next.yml)
publishes the pair automatically when `DOCS_NEXT_AUTO` is true and CI and
candidate checks pass for the same push. Compare the
[manual revision](https://docs-next.vibe-engine.com/revision.txt) and
[handbook revision](https://dev-next.vibe-engine.com/revision.txt) with the
expected commit. Follow the [Workers runbook](workers-deployment.md) for
deployment and recovery. The [Pages book](docs-delivery.md) has its own workflow
and rollback procedure.

## Before a release

Treat `next` as development work. List only deployed versions in the
[version selector](https://github.com/100vibez/vibe-game-engine/blob/develop/tools/docs-site/README.md#find-a-record-or-switch-versions).
Check that a switch finds the same guide or reports it unavailable.

Follow [release readiness](sdlc.md#46-integration) and the
[first release rehearsal](../releases/1.0/rehearsal.md). Compare the changelog
and migration steps with the reviewed scope. Run the getting-started, packaging
and upgrade instructions on each included target. Check the
[strict evidence report](../releases/README.md#collect-results) for fresh
results per criterion and target. Recheck the final SHA across packages,
guides, API documentation and retained evidence after any merge.
Rehearse rollback and retain both versions beyond the CI artifact lifetime.
Production publication awaits maintainer approval. A tag alone does not deploy it.
