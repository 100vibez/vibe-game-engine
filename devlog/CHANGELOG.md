# Changelog

Timeline of major development milestones for Vibe Game Engine.

---

## January 2026

### Completed
- **GPU-Driven Rendering (Phase 1)** - Render graph, GPU scene buffers, frustum culling, indirect drawing
- **TAA** - AAA-quality temporal anti-aliasing with compute shader, Halton jitter, variance clipping
- **Fog System** - Linear, exponential, exponential squared modes with height fog
- **Contact Shadows** - Screen-space ray marching for fine shadow detail
- **FXAA** - Production-grade implementation with quality presets
- **Editor Context Menus** - Right-click menus with submenus for viewport and hierarchy
- **Editor Copy/Paste** - Multi-selection support with undo/redo
- **SplitPanel Widget** - Resizable split panes with hover states and cursor icons
- **TabControl Widget** - Tabbed containers with closable tabs

### In Progress
- Visual Editor refinements
- UI Framework advanced layout (docking)

---

## December 2025

### Completed
- **Post-Processing Pipeline** - HDR, Bloom, Tonemapping (ACES, Reinhard, etc.), SSAO
- **IBL GPU Migration** - 97% faster startup with GPU compute for irradiance/prefilter maps
- **PBR Rendering** - Cook-Torrance BRDF, metallic-roughness workflow
- **Shadow Mapping** - PCF filtering with configurable quality
- **Multi-Light Support** - Directional (4), Point (64), Spot (32) lights
- **Editor Foundation** - 3D viewport, hierarchy panel, property inspector, asset browser
- **Undo/Redo System** - Command-based history with keyboard shortcuts
- **vibe-ui Core Widgets** - Button, TextBox, Tree, Panel, Menu, PropertyGrid

---

## November 2025

### Completed
- **Physics Integration** - Rapier 3D with rigid bodies, colliders, forces, ray casting
- **Asset Pipeline** - GLTF loading, texture management, HDR environment maps
- **Input System** - Keyboard, mouse, touch support
- **Scene Serialization** - JSON-based scene format with spawner

---

## October 2025

### Completed
- **Core Foundation** - ECS with bevy_ecs, game loop, transform hierarchy
- **Basic Rendering** - wgpu integration, mesh rendering, basic materials
- **Project Setup** - Workspace structure, CI/CD, multi-crate architecture

---

## Key Decisions & Notes

Historical context and architectural decisions made during development:

| Date | Decision | Context |
|------|----------|---------|
| Dec 2025 | **Tauri approach abandoned** | Mixing wgpu native rendering with Tauri webview proved problematic on macOS. Decision made to build custom native UI library (vibe-ui). |
| Dec 2025 | **Native UI library (vibe-ui)** | Using taffy for CSS Flexbox layout, glyphon for text rendering. Retained-mode architecture. |
| Dec 2025 | **Rapier 3D for physics** | Using Rapier 0.29 with feature flags (`default = ["3d"]`). Provides 2D/3D support. |
| Dec 2025 | **bevy_ecs for ECS** | Standalone ECS from Bevy ecosystem, version 0.15. |
| Oct 2025 | **wgpu for graphics** | WebGPU-first approach for cross-platform support (desktop, web, mobile). |

### Platform Notes
- macOS requires wgpu/Metal surface creation on main thread
- Rust toolchain: 1.75+ (updated from 1.44.0 for modern Cargo features)

---

*This changelog tracks major features and milestones. For detailed implementation notes, see the [archive/](archive/) directory.*
