# Vibe Game Engine - Planning & Status

This directory contains development coordination documents - a shared "mindmap" between developers and AI agents working on the codebase.

**Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Quick Status

| Area | Status | Document |
|------|--------|----------|
| Core Engine (ECS, transforms, time) | ✅ Completed | [completed/foundation.md](completed/foundation.md) |
| Basic Rendering (wgpu, meshes, materials) | ✅ Completed | [completed/foundation.md](completed/foundation.md) |
| Input System | ✅ Completed | [completed/foundation.md](completed/foundation.md) |
| Asset Pipeline | ✅ Completed | [completed/foundation.md](completed/foundation.md) |
| Physics (Rapier 3D) | ✅ Completed | [completed/physics.md](completed/physics.md) |
| AAA Rendering (PBR, Shadows, Post-FX) | ✅ Completed | [completed/rendering-foundation.md](completed/rendering-foundation.md) |
| IBL GPU Migration | ✅ Completed | [completed/ibl-gpu-migration.md](completed/ibl-gpu-migration.md) |
| Post-Processing Pipeline | ✅ Completed | [completed/post-processing-integration.md](completed/post-processing-integration.md) |
| TAA (Temporal Anti-Aliasing) | ✅ Completed | [current/rendering-state.md](current/rendering-state.md) |
| Fog System | ✅ Completed | [current/rendering-state.md](current/rendering-state.md) |
| Contact Shadows | ✅ Completed | [current/rendering-state.md](current/rendering-state.md) |
| TAA Demo Example | ✅ Created | `examples/taa-demo/` |
| Fog Demo Example | ✅ Created | `examples/fog-demo/` |
| Contact Shadows Demo | ✅ Created | `examples/contact-shadows-demo/` |
| vibe-ui Core Widgets | ✅ Completed | [completed/editor-foundation.md](completed/editor-foundation.md) |
| vibe-ui Menu/Popup | ✅ Completed | [current/ui-framework.md](current/ui-framework.md) |
| Editor Undo/Redo | ✅ Completed | [current/editor.md](current/editor.md) |
| Editor Asset Browser | ✅ Completed | [current/editor.md](current/editor.md) |
| Editor Context Menus | ✅ Completed | [current/editor.md](current/editor.md) |
| Editor Menu Bar | ✅ Completed | [current/editor.md](current/editor.md) |
| vibe-ui Advanced Layout | 🔄 In Progress | [current/ui-framework.md](current/ui-framework.md) |
| Visual Editor | 🔄 In Progress | [current/editor.md](current/editor.md) |
| **Rendering State** | 📊 Overview | [current/rendering-state.md](current/rendering-state.md) |
| **Rendering Roadmap** | 📋 Planned | [roadmap/rendering.md](roadmap/rendering.md) |
| **Editor Roadmap** | 📋 Planned | [roadmap/editor.md](roadmap/editor.md) |
| **Engine Roadmap** | 📋 Planned | [roadmap/engine.md](roadmap/engine.md) |

---

## Directory Structure

```
planning/
├── README.md                    # This file - overview and index
├── code-quality.md              # Code style guidelines and metrics
│
├── completed/                   # Archive of finished work
│   ├── foundation.md            # Phases 0-4: setup, core, rendering, input, assets
│   ├── physics.md               # Phase P: Rapier integration
│   ├── editor-foundation.md     # Basic editor shell + vibe-ui core widgets
│   ├── renderer-pbr.md          # Phase R: PBR, lighting, shadows
│   ├── rendering-foundation.md  # Full rendering pipeline documentation
│   ├── ibl-gpu-migration.md     # IBL GPU compute migration (97% faster)
│   └── post-processing-integration.md  # HDR, Bloom, Tonemapping, FXAA
│
├── current/                     # Active development
│   ├── editor.md                # Editor features and status
│   ├── ui-framework.md          # vibe-ui widget completion
│   └── rendering-state.md       # Current rendering capabilities
│
└── roadmap/                     # Future plans
    ├── editor.md                # Editor phases and features
    ├── engine.md                # Engine features (audio, scripting, etc.)
    └── rendering.md             # AAA rendering roadmap (TAA, SSR, GI, etc.)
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

- ✅ Completed - Work finished and tested
- 🔄 In Progress - Active development
- 📋 Planned - In roadmap, not yet started
- 📊 Overview - Status summary document
- ⏸️ Blocked - Waiting on dependency

---

*Last Updated: January 2026*
