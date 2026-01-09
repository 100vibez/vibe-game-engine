# Vibe Game Engine - Development Log

Development coordination documents for the Vibe Game Engine project.

> **Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Current Status

| Area | Status | Details |
|------|--------|---------|
| Rendering | ✅ AAA Foundation | [status/rendering.md](status/rendering.md) |
| Assets | ✅ Pack System v1 | [status/assets.md](status/assets.md) |
| Editor | 🔄 In Progress | [status/editor.md](status/editor.md) |
| UI Framework | 🔄 In Progress | [status/ui.md](status/ui.md) |
| Code Health | 🔄 Refactoring | [status/code-health.md](status/code-health.md) |

**Latest:** Asset pack system v1 complete - binary pack format, zstd/lz4 compression, GUID-based identity, 291 tests passing. See [status/assets.md](status/assets.md).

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
│   ├── ui.md           # UI framework widgets
│   ├── ui-docking.md   # Docking system status
│   └── code-health.md  # Code quality metrics
│
├── roadmap/            # Future plans (what WILL BE)
│   ├── rendering.md    # AAA rendering phases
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

---

## Quick Links

### Current Work
- [Rendering Status](status/rendering.md) - TAA, Fog, Contact Shadows, GPU-Driven
- [Assets Status](status/assets.md) - Pack system, compression, GUID identity
- [Editor Status](status/editor.md) - Viewport, hierarchy, inspector, asset browser
- [UI Framework](status/ui.md) - Widgets, layout, events

### Roadmaps
- [Rendering Roadmap](roadmap/rendering.md) - CSM, SSR, Clustered Lighting, Volumetrics
- [Editor Roadmap](roadmap/editor.md) - Docking, play mode, prefabs
- [Engine Roadmap](roadmap/engine.md) - Audio, scripting, networking

### Testing
- [Manual Testing Guide](testing/manual-project-assets.md) - Project/asset integration tests
- [Quick Checklist](testing/quick-checklist.md) - Fast verification checklist

### Reference
- [Changelog](../CHANGELOG.md) - Timeline of major changes
- [Contributing](../CONTRIBUTING.md) - Code style and development process
- [Git Workflow](../GIT_WORKFLOW.md) - Branching strategy and worktrees
- [Code Health](status/code-health.md) - Current code metrics

---

## For AI Agents

1. **Read first:** Check `status/` files before starting work
2. **Update status:** Mark tasks in-progress/completed as you work
3. **Archive completed:** Move finished work details to `archive/`
4. **Stay in scope:** Only modify files related to your assigned task

---

## Legend

| Symbol | Meaning |
|--------|---------|
| ✅ | Completed |
| 🔄 | In Progress |
| 📋 | Planned |
| ⏸️ | Blocked |

---

*Last Updated: January 2026*
