# Vibe Game Engine - Development Log

Development coordination documents for the Vibe Game Engine project.

> **Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Current Status

| Area | Status | Details |
|------|--------|---------|
| Rendering | Main features work and are tested; known gaps are listed | [status/rendering.md](status/rendering.md) |
| Editor | Interface complete on egui and tested; the viewport does not use the engine renderer yet | [status/editor.md](status/editor.md) |
| User Interface | Games have menus of their own, drawn over the picture by the renderer ([ADR-0029](../docs/decisions/ADR-0029-game-ui.md), #579). The debug overlay of games is drawn with `vibe-text` (#101); `vibe-ui` was removed (#77). The editor is on egui ([ADR-0002](../docs/decisions/ADR-0002-editor-ui-toolkit.md)) | - |
| Code Health | The page is out of date (January 2026). The limits are checked in CI since #196, against `scripts/code_standards_baseline.json` | [code-health.md](code-health.md) |

**Latest (2026-12-12):** All steps of [ADR-0010](../docs/decisions/ADR-0010-borders-in-the-renderer.md) are done: the frame graph orders the passes by what they read and write (#274), the frame is put together by features, each chosen by one setting of `RenderConfig` for its slot (#384), the shader of surfaces is joined from the files of the chosen versions only (#421), so REQ-RND-029 is verified, and a game adds its own features at named points and its own ambient occlusion through the interface that the engine's features use (#431), so REQ-RND-030 is verified. New techniques, held back until step 4 (ADR-0010, Consequences), can come again. Steps 1 to 4 of [ADR-0012](../docs/decisions/ADR-0012-ecs-border.md) are done: the frame runs in phases with a fixed step, games use the engine's own ECS types, the world transform is computed once for what changed, and physics runs in the fixed step. What is open in rendering is in [roadmap/rendering-backlog.md](roadmap/rendering-backlog.md). On 2026-12-12 every requirement was checked against the code (#471): After the tests of #474 and the work since, 195 of 223 are verified, 13 implemented, 2 accepted, 11 proposed, 1 rejected and 1 superseded. What is still open has its own issue (#488 to #498).

---

## Directory Structure

```
devlog/
├── README.md           # This file
│
├── status/             # Current state (what IS)
│   ├── rendering.md    # Rendering capabilities
│   └── editor.md       # Editor features
│
├── roadmap/            # Future plans (what WILL BE)
│   ├── render-engine.md # Rendering: the steps and their state
│   └── rendering-backlog.md # Rendering: everything that is open
│
├── archive/            # Completed work (what WAS)
│   ├── foundation.md   # Core engine setup
│   ├── physics.md      # Rapier integration
│   ├── pbr.md          # PBR implementation
│   ├── rendering-2026-01/ # Plans, designs and reviews of rendering from January 2026
│   └── ...             # Other completed work
│
├── testing/            # Manual test procedures
│   ├── manual-project-assets.md  # Project/asset integration tests
│   ├── quick-checklist.md        # Quick verification checklist
│   └── render-parity-checklist.md # How to check a change to rendering
│
├── measurements/       # Numbers from named machines
│
├── process/            # How the work is organised
│
└── research/           # Ideas & analysis
    ├── rendering-survey-2026-12-03.md
    ├── study-*.md      # One study for each technique (ADR-0005)
    └── ...
```

### status/
**"What can this system do?"** - Feature lists with completion status, key capabilities, file locations. Concise, scannable.

### roadmap/
**"What's coming next?"** - Committed future direction with phases and priorities.

### research/
**"What are we exploring?"** - Specs, analysis, ideas. May or may not lead to implementation.

### archive/
**"What was built?"** - Completed work, implementation plans, detailed design docs. Historical reference.

### testing/
**"How do we verify?"** - Manual test checklists and procedures.

---

## Quick Links

**Status:** [Editor](status/editor.md) | [Rendering](status/rendering.md)

**Roadmap:** [Rendering](roadmap/render-engine.md) | [Rendering backlog](roadmap/rendering-backlog.md) | [Demo game](roadmap/demo-game.md)

**Testing:** [Project/Assets](testing/manual-project-assets.md) | [Quick Checklist](testing/quick-checklist.md)

---

## For AI Agents

1. Check `status/` before starting work
2. Put implementation plans in `roadmap/`
3. Move completed work to `archive/`
4. Stay in scope of assigned task

---

*Last updated: 2026-12-09*
