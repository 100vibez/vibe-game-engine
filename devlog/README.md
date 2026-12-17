# Vibe Game Engine - Development Log

Development coordination documents for the Vibe Game Engine project.

See the [documentation plan](process/documentation.md) for where to change a guide, requirement or decision and how the manual and engineering handbook will be published.

---

## Current Status

| Area | Status | Details |
|------|--------|---------|
| Rendering | Main features work and are tested; known gaps are listed | [status/rendering.md](status/rendering.md) |
| Editor | Interface complete on egui and tested; the viewport draws with the engine's renderer; Play shows the game in the Viewport, and edits during Play reach it | [status/editor.md](status/editor.md) |
| Demo game | The Courtyard and the Room are played and checked by recorded input; milestone M3 (menus, sounds, two more levels) has its issues | [roadmap/demo-game.md](roadmap/demo-game.md) |
| User Interface | Games have menus of their own, drawn over the picture by the renderer ([ADR-0029](../docs/decisions/ADR-0029-game-ui.md), #579). The debug overlay of games is drawn with `vibe-text` (#101); `vibe-ui` was removed (#77). The editor is on egui ([ADR-0002](../docs/decisions/ADR-0002-editor-ui-toolkit.md)) | - |
| Code Health | The page is out of date (January 2026). The limits are checked in CI since #196, against `scripts/code_standards_baseline.json` | [code-health.md](code-health.md) |

**Latest (2026-12-16):** The editor shows the game in its Viewport during Play ([ADR-0076](../docs/decisions/ADR-0076-play-in-the-viewport.md)); the scene stays editable, and each edit, a changed content file and a changed shader reach the running game ([ADR-0115](../docs/decisions/ADR-0115-changes-to-a-scene-reach-the-running-game.md)). The editor builds the game in the background when its code changes ([ADR-0114](../docs/decisions/ADR-0114-the-build-in-the-background.md)). The renderer has volumes of light probes for rooms, fog lit by the sun and the sky, bloom without a threshold and an exposure of its own for bright regions; what is open is in [roadmap/rendering-backlog.md](roadmap/rendering-backlog.md). Games in 2D have sprites, tile maps, physics, a character controller and colliders solid from one side ([ADR-0014](../docs/decisions/ADR-0014-2d-games.md)). Audio computes a voice from a description ([ADR-0118](../docs/decisions/ADR-0118-sounds-computed-from-a-description.md)) and the hits on a surface from a `.vsurface` file ([ADR-0124](../docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md)). `python3 scripts/requirements_index.py --check` prints how many requirements are verified.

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
│   ├── rendering-backlog.md # Rendering: everything that is open
│   └── demo-game.md    # The demo game: its plan and milestones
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

*Last updated: 2026-12-16*
