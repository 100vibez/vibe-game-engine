# Code Health: Large File Refactoring Plan

**Status:** Actionable Plan
**Last Updated:** January 4, 2026

This document provides a concrete plan for refactoring oversized Rust modules in the Vibe Engine repository. The goal is to improve code quality, maintainability, testability, and clarity by breaking down monolithic files into smaller, single-responsibility modules.

This plan is based on an audit of the codebase and supersedes the initial draft in `devlog/research/large-rust-files.md`. It has been updated to reflect the current status of the project, including the completion of the render graph and TAA implementations.

---

## Summary of Files to Refactor

The following files exceed the project's target of <1,000 LOC and are prioritized for refactoring.

| Rank | File | LOC | Area | Status |
|------|------|-----|------|--------|
| 1 | `crates/vibe-editor/src/app/mod.rs` | 2,552 | Editor Core | **Ready to Refactor** |
| 2 | `crates/vibe-editor/src/panels/asset_browser/browser.rs`| 2,537 | Editor Panels | **Ready to Refactor** |
| 3 | `crates/vibe-renderer/src/taa.rs` | 2,316 | Rendering (Post-FX) | **Ready to Refactor** |
| 4 | `crates/vibe-ui/src/widgets/menu.rs` | 2,194 | UI Widgets | **Ready to Refactor** |
| 5 | `crates/vibe-renderer/src/pbr_pipeline.rs` | 2,054 | Rendering (Core) | **Ready to Refactor** |
| 6 | `crates/vibe-engine/src/auto_render.rs` | 2,008 | Engine Runtime | **Ready to Refactor** |
| 7 | `crates/vibe-editor/src/gizmo.rs` | 1,444 | Editor Panels | **Ready to Refactor** |
| 8 | `crates/vibe-renderer/src/ssr.rs` | 1,282 | Rendering (Post-FX) | **Ready to Refactor** |
| 9 | `crates/vibe-editor/src/panels/console.rs` | 1,277 | Editor Panels | **Ready to Refactor** |
| 10 | `crates/vibe-ui/src/widgets/list_view.rs` | 1,206 | UI Widgets | **Ready to Refactor** |
| 11 | `crates/vibe-renderer/src/post_process.rs` | 1,180 | Rendering (Post-FX) | **Ready to Refactor** |
| 12 | `crates/vibe-renderer/src/ssao.rs` | 1,161 | Rendering (Post-FX) | **Ready to Refactor** |
| 13 | `crates/vibe-editor/src/app/panel_sync.rs` | 1,154 | Editor Core | **Ready to Refactor** |
| 14 | `crates/vibe-ui/src/widgets/tab_control.rs` | 1,143 | UI Widgets | **Ready to Refactor** |
| 15 | `crates/vibe-renderer/src/graph/pass.rs` | 1,113 | Rendering (Graph) | **Ready to Refactor** |
| 16 | `crates/vibe-renderer/src/prefilter.rs` | 1,074 | Rendering (IBL) | **Ready to Refactor** |
| 17 | `crates/vibe-renderer/src/irradiance.rs` | 1,073 | Rendering (IBL) | **Ready to Refactor** |
| 18 | `crates/vibe-renderer/src/graph/resource.rs` | 1,062 | Rendering (Graph) | **Ready to Refactor** |
| 19 | `crates/vibe-ui/src/widgets/propertygrid.rs` | 1,013 | UI Widgets | **Ready to Refactor** |
| 20 | `crates/vibe-editor/src/thumbnails.rs` | 1,011 | Editor Core | **Ready to Refactor** |

---

## Detailed Refactoring Plans

### 1. `crates/vibe-editor/src/app/mod.rs`
- **LOC**: 2,552
- **Role**: The main `EditorApp`, winit event loop, windowing, UI state, input routing, command history, and panel management.
- **Issues**: God object. A single struct holds dozens of fields for every editor subsystem. The `impl` block is massive, mixing window lifecycle, input handling, UI updates, and command execution. It's difficult to test and understand any single feature in isolation.
- **Refactoring Plan**:
    1.  **Extract Subsystems**: Decompose the `EditorApp` struct. Create dedicated structs/modules for distinct responsibilities and use composition.
        -   `windowing.rs`: `ApplicationHandler` implementation, window creation, and lifecycle events.
        -   `input.rs`: Raw input event conversion (`Winit -> vibe-ui`), modifier tracking, and routing to UI or camera/gizmo controllers.
        -   `panels.rs`: Panel management, including handles to `hierarchy_tree`, `property_grid`, `asset_browser`, etc.
        -   `tools.rs`: State for the current tool (`GizmoMode`, tool buttons, etc.).
    2.  **Isolate UI Building**: The `build_ui` logic is already in `ui_builder.rs`, which is good. Ensure no UI construction logic remains in `app/mod.rs`.
    3.  **Command Execution**: Centralize `command_history` interaction. `EditorApp` should delegate command creation to subsystems but be the central point for `command_history.execute()`.
    4.  **State Management**: `EditorState` is well-defined. Keep `app/mod.rs` as the orchestrator that wires `EditorState` changes to panel sync logic, but move the sync implementation to `panel_sync.rs`.

### 2. `crates/vibe-editor/src/panels/asset_browser/browser.rs`
- **LOC**: 2,537
- **Role**: A complete UI widget for browsing files, including filesystem scanning, search/filter logic, tree and grid views, custom drawing, and input handling for selection, scrolling, and drag-and-drop.
- **Issues**: Monolithic widget mixing data (filesystem I/O), view (drawing), and controller (input state machines) logic. Scrolling and drag-and-drop logic is bespoke and not reusable.
- **Refactoring Plan**:
    1.  **Split MVC**: Decompose the `AssetBrowser` struct.
        -   `model.rs`: Create an `AssetBrowserModel` responsible for filesystem scanning, caching entries, filtering, and searching. This should be UI-agnostic and testable.
        -   `view.rs`: The `AssetBrowser` widget itself should focus only on drawing the state provided by the model. Sub-views for the tree and grid can be further separated.
        -   `interaction.rs`: An `AssetBrowserController` can manage input state (hover, selection, drag state, scroll state).
    2.  **Extract Reusable Components**:
        -   The custom scrollbar logic should be extracted into a reusable `Scrollbar` widget or a `ScrollState` helper struct that other widgets (`ListView`, `ConsolePanel`) can use.
        -   The drag-and-drop detection logic (`distance >= DRAG_THRESHOLD`) can be generalized.
    3.  **Delegate Thumbnailing**: The widget should not manage thumbnail data directly. It should request thumbnails via an event or trait and receive texture handles for rendering, fully decoupling it from the `ThumbnailCache`.

### 3. `crates/vibe-renderer/src/taa.rs`
- **LOC**: 2,316
- **Role**: Implements the entire AAA-grade Temporal Anti-Aliasing pipeline.
- **Issues**: While functionally complete and well-documented, the file is extremely large. It mixes public-facing configuration (`TaaSettings`), GPU data structures (`TaaParams`), the main pipeline class (`TaaPipeline`), texture management, and mathematical utilities (`halton`).
- **Refactoring Plan**:
    1.  **Create Submodules**: Break the file into a `taa` module with the following files:
        -   `settings.rs`: Move `TaaSettings` struct, its presets (`quality()`, `performance()`), and builder methods here. This becomes the public configuration API.
        -   `pipeline.rs`: The `TaaPipeline` struct and its core `render()` and `resize()` methods.
        -   `resources.rs`: Texture creation helpers (`create_history_texture`, etc.) and the logic for managing ping-pong history buffers. Can be generalized into `TemporalResources`.
        -   `jitter.rs`: Move `halton`, `get_jitter_offset`, and `apply_jitter_to_projection` here.
        -   `uniforms.rs`: Move `TaaParams` and `TaaCameraUniform` GPU data structures here.

### 4. `crates/vibe-ui/src/widgets/menu.rs`
- **LOC**: 2,194
- **Role**: Implements menu bars, dropdowns, submenus, and context menus.
- **Issues**: A single large file handles layout logic, drawing for all menu variants, state management for hover/selection, keyboard navigation, and overlay placement.
- **Refactoring Plan**:
    1.  **Separate Concerns**: Split into `menu_bar.rs`, `dropdown.rs`, and a shared `menu_item.rs`.
    2.  **Extract Controller**: Create a `MenuController` to handle the state machine for which menu is open, keyboard navigation, and focus management.
    3.  **Extract Layout Logic**: A `MenuLayout` helper can be responsible for calculating menu and submenu positions and sizes, decluttering the main widget struct.
    4.  **Declarative API**: The `MenuItem` structure can be made `serde`-serializable to allow defining menus from data files, separating UI definition from implementation.

### 5. Render Graph (`graph/pass.rs` & `graph/resource.rs`)
- **LOC**: 1,113 & 1,062
- **Role**: Defines the core components of the render graph system.
- **Status Note**: The render graph is **complete and functional** as per `devlog/status/rendering.md`. The original refactoring plan to *create* these files is obsolete. The new plan is to refactor the *existing* large files.
- **Issues**: The files are large and mix builder patterns, compiled graph structures, and runtime execution logic.
- **Refactoring Plan**:
    1.  **Clarify Lifecycles**: Ensure a clearer separation between the graph *building* phase (defining passes and resources), the *compilation* phase (resolving dependencies, scheduling), and the *execution* phase.
    2.  **Builder Pattern**: Encapsulate pass and resource creation logic into dedicated builder structs to improve the API ergonomics.
    3.  **Reduce Boilerplate**: Use macros or other code generation techniques to reduce the repetitive code in pass and resource definitions.
    4.  **Add Validation**: Implement a `GraphValidator` to run tests on the compiled graph, checking for cycles, resource lifetime errors, and barrier correctness. This moves validation logic out of the core runtime structs.
