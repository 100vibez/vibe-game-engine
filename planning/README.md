# Vibe Game Engine - Planning & Status

This directory contains development coordination documents - a shared "mindmap" between developers and AI agents working on the codebase.

**Note:** This is separate from `docs/` which contains user-facing mdBook documentation.

---

## Quick Status

| Area | Status | Document |
|------|--------|----------|
| Core Engine (ECS, transforms, time) | ✅ Completed | [03. completed/foundation.md](03.%20completed/foundation.md) |
| Basic Rendering (wgpu, meshes, materials) | ✅ Completed | [03. completed/foundation.md](03.%20completed/foundation.md) |
| Input System | ✅ Completed | [03. completed/foundation.md](03.%20completed/foundation.md) |
| Asset Pipeline | ✅ Completed | [03. completed/foundation.md](03.%20completed/foundation.md) |
| Physics (Rapier 3D) | ✅ Completed | [03. completed/physics.md](03.%20completed/physics.md) |
| AAA Rendering (PBR, Shadows, Post-FX) | ✅ Completed | [03. completed/rendering-foundation.md](03.%20completed/rendering-foundation.md) |
| IBL GPU Migration | ✅ Completed | [03. completed/ibl-gpu-migration.md](03.%20completed/ibl-gpu-migration.md) |
| Post-Processing Pipeline | ✅ Completed | [03. completed/post-processing-integration.md](03.%20completed/post-processing-integration.md) |
| TAA (Temporal Anti-Aliasing) | ✅ AAA Complete | [02. current/rendering-state.md](02.%20current/rendering-state.md) |
| Fog System | ✅ Completed | [02. current/rendering-state.md](02.%20current/rendering-state.md) |
| Contact Shadows | ✅ Completed | [02. current/rendering-state.md](02.%20current/rendering-state.md) |
| **GPU-Driven Rendering (Phase 1)** | ✅ Completed | [02. current/rendering-state.md](02.%20current/rendering-state.md) |
| Render Graph | ✅ Completed | `vibe_renderer::graph` module |
| GPU Scene Buffers | ✅ Completed | `vibe_renderer::scene` module |
| GPU Frustum Culling | ✅ Completed | `vibe_renderer::culling` module |
| PBR Indirect Pipeline | ✅ Completed | `vibe_renderer::PbrIndirectPipeline` |
| TAA Demo Example | ✅ Created | `examples/taa-demo/` |
| Fog Demo Example | ✅ Created | `examples/fog-demo/` |
| Contact Shadows Demo | ✅ Created | `examples/contact-shadows-demo/` |
| vibe-ui Core Widgets | ✅ Completed | [03. completed/editor-foundation.md](03.%20completed/editor-foundation.md) |
| vibe-ui Menu/Popup | ✅ Completed | [02. current/ui-framework.md](02.%20current/ui-framework.md) |
| Editor Undo/Redo | ✅ Completed | [02. current/editor.md](02.%20current/editor.md) |
| Editor Asset Browser | ✅ Completed | [02. current/editor.md](02.%20current/editor.md) |
| Editor Context Menus | ✅ Completed | [02. current/editor.md](02.%20current/editor.md) |
| Editor Menu Bar | ✅ Completed | [02. current/editor.md](02.%20current/editor.md) |
| vibe-ui Advanced Layout | 🔄 In Progress | [02. current/ui-framework.md](02.%20current/ui-framework.md) |
| Visual Editor | 🔄 In Progress | [02. current/editor.md](02.%20current/editor.md) |
| **Rendering State** | 📊 Overview | [02. current/rendering-state.md](02.%20current/rendering-state.md) |
| **Rendering Roadmap** | 🔄 Phase 1 Complete | [04. roadmap/rendering.md](04.%20roadmap/rendering.md) |
| **Editor Roadmap** | 📋 Planned | [04. roadmap/editor.md](04.%20roadmap/editor.md) |
| **Engine Roadmap** | 📋 Planned | [04. roadmap/engine.md](04.%20roadmap/engine.md) |

---

## Directory Structure

```
planning/
├── README.md                    # This file - overview and index
├── code-quality.md              # Code style guidelines and metrics
│
├── 01. ideas/                   # Feature ideas and proposals
│
├── 02. current/                 # Active development
│   ├── editor.md                # Editor features and status
│   ├── ui-framework.md          # vibe-ui widget completion
│   ├── rendering-state.md       # Current rendering capabilities (inc. TAA AAA upgrade)
│   └── phase-f-docking.md       # UI docking widgets
│
├── 03. completed/               # Archive of finished work
│   ├── foundation.md            # Phases 0-4: setup, core, rendering, input, assets
│   ├── physics.md               # Phase P: Rapier integration
│   ├── editor-foundation.md     # Basic editor shell + vibe-ui core widgets
│   ├── renderer-pbr.md          # Phase R: PBR, lighting, shadows
│   ├── rendering-foundation.md  # Full rendering pipeline documentation
│   ├── ibl-gpu-migration.md     # IBL GPU compute migration (97% faster)
│   ├── post-processing-integration.md  # HDR, Bloom, Tonemapping, FXAA
│   ├── taa-implementation.md    # TAA implementation and debugging notes
│   └── api-redesign.md          # API encapsulation and high-level API
│
└── 04. roadmap/                 # Future plans
    ├── editor.md                # Editor phases and features
    ├── engine.md                # Engine features (audio, scripting, etc.)
    └── rendering.md             # AAA rendering roadmap (SSR, GI, etc.)
```

---

## How to Use These Documents

### For AI Agents

1. **Read first:** Check relevant `02. current/` files before starting work
2. **Update status:** Mark tasks in-progress/completed as you work
3. **Move to completed:** When a phase finishes, move content to `03. completed/`
4. **Stay in scope:** Only modify files related to your assigned task

### For Developers

1. **Quick status:** Check the table above or specific `02. current/` files
2. **Historical reference:** Look in `03. completed/` for implementation details
3. **Future planning:** Update `04. roadmap/` files when planning new features

---

## Legend

- ✅ Completed - Work finished and tested
- 🔄 In Progress - Active development
- 📋 Planned - In roadmap, not yet started
- 📊 Overview - Status summary document
- ⏸️ Blocked - Waiting on dependency

---

*Last Updated: January 2026*
