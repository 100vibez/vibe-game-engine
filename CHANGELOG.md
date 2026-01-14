# Changelog

Timeline of major development milestones for Vibe Game Engine.

---

## January 2026

### Completed

- **Asset Pack System v1** - Complete binary asset packaging system with 291 tests passing. New modules: pack, index, project, registry, packer, store, vmeta, guid, uri. Key features: binary pack format (.vpack/.vidx), zstd/lz4 compression, deterministic builds, GUID-based asset identity, asset:// URI scheme, project descriptor support.
- **Code Refactoring (Phase 2)** - Refactored app/mod.rs from 1408 → 981 lines, extracted 9 focused modules: window_events, context_menus, input, menus, playmode, prefs, scene_ops, tools. Fixed all clippy warnings in vibe-editor.
- **Code Refactoring (Phase 1)** - Split 6 large modules (>2000 LOC) into 40 focused files: asset_browser, auto_render, pbr, taa, menu, mod.rs
- **GPU-Driven Rendering (Phase 1)** - Render graph, GPU scene buffers, frustum culling, indirect drawing
- **TAA** - AAA-quality temporal anti-aliasing with compute shader, Halton jitter, variance clipping
- **Fog System** - Linear, exponential, exponential squared modes with height fog
- **Contact Shadows** - Screen-space ray marching for fine shadow detail
- **FXAA** - Production-grade implementation with quality presets
- **Editor Context Menus** - Right-click menus with submenus for viewport and hierarchy
- **Editor Copy/Paste** - Multi-selection support with undo/redo
- **SplitPanel Widget** - Resizable split panes with hover states and cursor icons
- **TabControl Widget** - Tabbed containers with closable tabs
- **DockContainer Widget** - Flexible docking layout with binary split tree, splitter drag, panel management
- **Editor Layout System** - Panel registry, layout presets (Standard, Wide, Debug), layout switching via menu
- **Dialog System** - Modal dialogs with backdrop, draggable title bar, keyboard shortcuts (Escape/Enter)
- **DialogManager** - Dialog lifecycle management, event routing, stack support for nested dialogs
- **Dropdown Widget** - Selection widget with expandable options list, keyboard navigation (Up/Down/Enter)
- **Create Project Dialog** - Editor dialog with text inputs for project name and location
- **Renderer Overhaul (Phase 2)** - Render graph pipeline builder, modular pass system with resource declarations, debug visualization passes (depth/HiZ/overdraw/shadow cascades), HiZ pyramid generation fix (per-mip uniform buffers), improved CSM/PBR integration, frame capture system, and runtime configuration hooks

### In Progress

- Layout persistence to preferences
- Drag-and-drop panel rearrangement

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
