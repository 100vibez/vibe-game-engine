# Rendering documents of January 2026

> **Historical record.** [Archive index](../README.md)

Moved here on 2026-12-05 (issue #204). None of these pages describes the renderer of today or its plan. They are kept as history, and nothing in them is a commitment.

| Now | Where |
|---|---|
| The design of the renderer | [docs/rendering/design.md](../../../docs/rendering/design.md) |
| The order of the work and its state | [roadmap/render-engine.md](../../roadmap/render-engine.md) |
| What the renderer does today | [status/rendering.md](../../status/rendering.md) |
| What is open | [roadmap/rendering-backlog.md](../../roadmap/rendering-backlog.md) |

## What is here

| Page | What it was |
|---|---|
| [`rendering-roadmap.md`](rendering-roadmap.md) (was `roadmap/rendering.md`), [`renderer-overhaul-plan.md`](renderer-overhaul-plan.md), [`renderer-phase2-plan.md`](renderer-phase2-plan.md), [`pass-implementation-plan.md`](pass-implementation-plan.md) | Four plans that the roadmap of December replaced. They name many files that are gone |
| [`render-capability-spec.md`](render-capability-spec.md), [`renderer-overhaul-spec.md`](renderer-overhaul-spec.md), [`renderer-overhaul-workstreams.md`](renderer-overhaul-workstreams.md) | Designs from before the Renderer Design. The first one puts the web first; the design puts desktop first |
| [`renderer-architecture-review-2026-01-11.md`](renderer-architecture-review-2026-01-11.md), [`renderer-refactoring-assessment.md`](renderer-refactoring-assessment.md), [`renderer-gap-analysis.md`](renderer-gap-analysis.md) | Reviews of code that was replaced since |
| [`antialiasing.md`](antialiasing.md) | Answers of a chat assistant, pasted without sources. The survey of 2026-12-03 and the feature matrix replace them |
| [`taa-research.md`](taa-research.md) | Notes for a TAA that was removed with #156 |
| [`ssr_debug/`](#screen-space-reflections) | Three analyses of one defect of SSR, which was fixed. SSR was rewritten since |

## Screen-space reflections

The reports give different explanations for the same stretching in the demo.

- [Depth conventions](ssr_debug/ssr-analysis-report_CLAUDE.md)
- [Sampling hit positions and masks](ssr_debug/ssr-demo-issue-analysis_CODEX.md)
- [Reconstructing the view position](ssr_debug/ssr-issue-analysis_GEMINI.md)

The archive includes [debug image 1](ssr_debug/ssr_debug_1.png), [debug image 2](ssr_debug/srr_debug_2.png)
and [debug image 3](ssr_debug/ssr_debug_3.png). The original screenshot cited by the first report is missing.

## Archive history

The paths quoted in these pages refer to the layout at the time. Some files have moved or disappeared.

Three notes that were mostly about other engines were removed on 2026-12-06: the render graph architecture, the first architecture review and the state-of-the-art checklist.
