# Engineering handbook

Start with the [subsystem map](architecture/README.md) to trace a change through the engine.
To build a game, use the [manual](https://docs-next.vibe-engine.com/).
The [published handbook](https://dev-next.vibe-engine.com/) and manual track development.

## Current behaviour and evidence

| Question | Where to look |
|---|---|
| What must the engine do? | [Requirements and their states](../docs/requirements/README.md). Run `python3 scripts/requirements_index.py --check` for the current counts. |
| Why was a choice made? | [Decision records](https://github.com/100vibez/vibe-game-engine/tree/develop/docs/decisions). Check the status, adoption evidence and any later amendments. |
| Where is the behaviour tested? | [Editor](status/editor.md) and [renderer](status/rendering.md) evidence guides, then the named tests and [runs](https://github.com/100vibez/vibe-game-engine/actions) for the revision in question. |
| How can I reproduce a check? | [Project and assets](testing/manual-project-assets.md), [quick checklist](testing/quick-checklist.md), [render parity](testing/render-parity-checklist.md), [ignored tests](testing/ignored-tests.md) and [measurement records](measurements/). |
| Which code limits apply? | [Contributing guidelines](../CONTRIBUTING.md) and the [standards checker](../scripts/code_standards.py) with its [baseline](../scripts/code_standards_baseline.json). |
| What changed for users? | [Changelog](../CHANGELOG.md) and [merged pull requests](https://github.com/100vibez/vibe-game-engine/pulls?q=is%3Apr+is%3Amerged). |
| How do we publish documentation? | [Development sites and recovery](process/workers-deployment.md), [Pages book and rollback](process/docs-delivery.md) and [Cloudflare access](process/cloudflare-access.md) |

## Work in progress

Check [open issues](https://github.com/100vibez/vibe-game-engine/issues?q=is%3Aissue+is%3Aopen)
for ownership and blockers and [open pull requests](https://github.com/100vibez/vibe-game-engine/pulls)
for work under review. The [Git workflow](../GIT_WORKFLOW.md) explains how to claim work.
Agents start with [AGENTS.md](../AGENTS.md).

- [Development lifecycle](process/sdlc.md) explains the gates, their enforcement and proposed automation.
- [Documentation maintenance](process/documentation.md) covers sources, screenshots and release checks. It
  [traces an editor change](process/documentation.md#example-of-a-trace) from issue to evidence.
- [Renderer roadmap](roadmap/render-engine.md) and [demo plan](roadmap/demo-game.md)
  explain sequencing. The [renderer backlog](roadmap/rendering-backlog.md) includes
  unscheduled ideas. Check release scope separately before promising a feature.

## Design, research and history

The [renderer design](../docs/rendering/design.md) and [editor design](../docs/editor/design.md)
describe target designs. Read their status before relying on a choice.
[Research](research/README.md) records questions and experiments. Follow the links to
decisions and requirements for the outcome.

The [archive](archive/), [January rendering collection](archive/rendering-2026-01/README.md)
and [old code metrics](code-health.md) preserve earlier work. Dates, commands, outstanding
items and benchmark figures in those records refer to their original context.
