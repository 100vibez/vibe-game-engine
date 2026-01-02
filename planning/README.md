# Vibe Game Engine - Planning & Status

This directory contains development coordination documents - a shared "mindmap" between developers and AI agents working on the codebase.

**Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Quick Status

| Area | Status | Document |
|------|--------|----------|
| Core Engine (ECS, transforms, time) | Completed | [completed/foundation.md](completed/foundation.md) |
| Basic Rendering (wgpu, meshes, materials) | Completed | [completed/foundation.md](completed/foundation.md) |
| Input System | Completed | [completed/foundation.md](completed/foundation.md) |
| Asset Pipeline | Completed | [completed/foundation.md](completed/foundation.md) |
| Physics (Rapier 3D) | Completed | [completed/physics.md](completed/physics.md) |
| AAA Rendering (R.1-R.5) | Completed | [completed/renderer-pbr.md](completed/renderer-pbr.md) |
| IBL Fix (Env Reflections) | Planned | [current/ibl-fix.md](current/ibl-fix.md) |
| vibe-ui Framework | In Progress | [current/ui-framework.md](current/ui-framework.md) |
| Visual Editor | In Progress | [current/editor.md](current/editor.md) |

---

## Directory Structure

```
planning/
├── README.md              # This file - overview and index
├── code-quality.md        # Code style guidelines and metrics
│
├── completed/             # Archive of finished work
│   ├── foundation.md      # Phases 0-4: setup, core, rendering, input, assets
│   ├── physics.md         # Phase P: Rapier integration
│   ├── editor-foundation.md  # Basic editor shell + vibe-ui core widgets
│   └── renderer-pbr.md    # Phase R: PBR, lighting, shadows, IBL
│
├── current/               # Active development
│   ├── editor.md          # Editor features and status (Phase A complete)
│   ├── ibl-fix.md         # IBL environment reflections fix
│   └── ui-framework.md    # vibe-ui widget completion
│
└── roadmap/               # Future plans
    ├── editor.md          # Editor phases and features
    └── engine.md          # Engine features (audio, scripting, etc.)
```

---

## How to Use These Documents

### For AI Agents

1. **Read first:** Check relevant `current/` files before starting work
2. **Update status:** Mark tasks in-progress/completed as you work
3. **Move to completed:** When a phase finishes, move content to `completed/`
4. **Stay in scope:** Only modify files related to your assigned task

### For Developers

1. **Quick status:** Check the table above or specific `current/` files
2. **Historical reference:** Look in `completed/` for implementation details
3. **Future planning:** Update `roadmap/` files when planning new features

---

## Legend

- Completed - Work finished and tested
- In Progress - Active development
- Planned - In roadmap, not yet started
- Blocked - Waiting on dependency

---

*Last Updated: January 2026*
