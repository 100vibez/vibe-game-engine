# Vibe Game Engine - Development Log

Development coordination documents for the Vibe Game Engine project.

> **Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Current Status

| Area | Status | Details |
|------|--------|---------|
| Rendering | Main features work and are tested; known gaps are listed | [status/rendering.md](status/rendering.md) |
| Assets | ✅ Pack System v1 | [status/assets.md](status/assets.md) |
| Editor | Interface complete on egui and tested; the viewport does not use the engine renderer yet | [status/editor.md](status/editor.md) |
| UI Framework | ✅ Complete | [status/ui.md](status/ui.md) |
| Code Health | 🔄 Refactoring | [code-health.md](code-health.md) |

**Latest (2026-12-03):** Every rendering feature has an automated test, and most of the broken ones are fixed. See [status/rendering.md](status/rendering.md).

---

## Directory Structure

```
devlog/
├── README.md           # This file
│
├── status/             # Current state (what IS)
│   ├── rendering.md    # Rendering capabilities
│   ├── assets.md       # Asset pack system
│   ├── editor.md       # Editor features
│   └── ui.md           # UI framework widgets
│
├── roadmap/            # Future plans (what WILL BE)
│   ├── render-engine.md # Rendering phases
│   ├── editor.md       # Editor features planned
│   └── engine.md       # Engine features planned
│
├── archive/            # Completed work (what WAS)
│   ├── foundation.md   # Core engine setup
│   ├── physics.md      # Rapier integration
│   ├── pbr.md          # PBR implementation
│   └── ...             # Other completed work
│
├── testing/            # Manual test procedures
│   ├── manual-project-assets.md  # Project/asset integration tests
│   └── quick-checklist.md        # Quick verification checklist
│
└── research/           # Ideas & analysis
    ├── antialiasing.md
    ├── taa-research.md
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

**Status:** [Editor](status/editor.md) | [Rendering](status/rendering.md) | [Assets](status/assets.md) | [UI](status/ui.md)

**Roadmap:** [Editor](roadmap/editor.md) | [Rendering](roadmap/render-engine.md) | [Engine](roadmap/engine.md)

**Testing:** [Project/Assets](testing/manual-project-assets.md) | [Quick Checklist](testing/quick-checklist.md)

---

## For AI Agents

1. Check `status/` before starting work
2. Put implementation plans in `roadmap/`
3. Move completed work to `archive/`
4. Stay in scope of assigned task

---

*Last updated: December 2026*
