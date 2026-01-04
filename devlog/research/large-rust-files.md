# Large Rust File Cleanup Plan

_Status: Draft_  
_Scope: Rust source files exceeding ~1,000 LOC as of current audit_

This document catalogs the oversized Rust modules in the repository, describes their responsibilities, and outlines concrete refactoring steps to improve clarity, reusability, and maintainability. The intent is to tackle them iteratively, extracting reusable components, shedding dead code, and bringing structure aligned with the engine’s modular philosophy.

---

## Summary Table

| Area | File | LOC (approx.) | Primary Responsibility |
|------|------|---------------|------------------------|
| Editor Core | `crates/vibe-editor/src/app/mod.rs` | 2,552 | Main editor application, event loop, window lifecycle, UI wiring |
| Editor Panels | `crates/vibe-editor/src/panels/asset_browser/browser.rs` | 2,537 | Asset browser widget (tree/files/search/drag-drop) |
| Rendering | `crates/vibe-renderer/src/taa.rs` | 2,316 | Temporal Anti-Aliasing pipeline |
| UI Widgets | `crates/vibe-ui/src/widgets/menu.rs` | 2,194 | Menu bar, dropdown, context menu widgets |
| Rendering | `crates/vibe-renderer/src/pbr_pipeline.rs` | 2,055 | Forward + indirect PBR pipelines and draw batching |
| Engine Runtime | `crates/vibe-engine/src/auto_render.rs` | 2,008 | Scene-driven rendering bridge (camera/lights/culling) |
| Editor Panels | `crates/vibe-editor/src/gizmo.rs` | 1,444 | Transform gizmo rendering & input handling |
| Editor Panels | `crates/vibe-editor/src/panels/console.rs` | 1,277 | Console panel widget (logging, filtering) |
| UI Widgets | `crates/vibe-ui/src/widgets/list_view.rs` | 1,206 | Virtualized list view widget |
| Rendering | `crates/vibe-renderer/src/ssao.rs` | 1,161 | SSAO pipeline (kernels, blur, passes) |
| Editor Core | `crates/vibe-editor/src/app/panel_sync.rs` | 1,154 | Sync logic between editor state and panels |
| UI Widgets | `crates/vibe-ui/src/widgets/tab_control.rs` | 1,143 | Tab control widget with overflow/close |
| Rendering Graph | `crates/vibe-renderer/src/graph/pass.rs` | 1,113 | Render graph pass definitions & scheduling |
| Rendering | `crates/vibe-renderer/src/prefilter.rs` | 1,074 | Environment map prefiltering |
| Rendering | `crates/vibe-renderer/src/irradiance.rs` | 1,073 | Irradiance map convolution |
| Rendering Graph | `crates/vibe-renderer/src/graph/resource.rs` | 1,062 | Graph resource lifetime and aliasing |
| UI Widgets | `crates/vibe-ui/src/widgets/propertygrid.rs` | 1,013 | Inspector-style property grid |
| Editor Panels | `crates/vibe-editor/src/thumbnails.rs` | 1,011 | Thumbnail generation/caching pipeline |

---

## Refactor Plans by File

### 1. `crates/vibe-editor/src/app/mod.rs`
- **Role**: Hosts `EditorApp`, winit event loop glue, GPU init, UI builder, command history, panel handles, gizmo state, menu overlays, context menus.
- **Issues**: Enormous struct with dozens of fields, mixed responsibilities (window lifecycle, UI updates, event interpretation, command execution). Hard to test and reason about.
- **Plan**:
  1. Extract subsystems (`WindowLifecycle`, `InputRouter`, `ToolbarState`, `PanelHandles`) into dedicated structs/modules. Use composition instead of one mega-struct to isolate responsibilities.
  2. Move winit event plumbing (`ApplicationHandler` impl) into separate file to keep `EditorApp` focused on domain logic.
  3. Introduce traits for panel registration/rendering so `EditorApp` simply iterates registries rather than holding each widget handle.
  4. Create a `ToolState` struct encapsulating gizmo mode, button handles, and viewport overlay text instead of raw `Option<WidgetHandle>` fields.
  5. Add targeted unit tests for new helper modules (e.g., verifying `ToolState::set_mode` updates buttons) to lock behavior before moving more logic.

### 2. `crates/vibe-editor/src/panels/asset_browser/browser.rs`
- **Role**: All-in-one widget for file tree scanning, filtering, search, drag/drop, scrollbars, thumbnails.
- **Issues**: UI, data, and filesystem IO tangled; manual state machine for mouse/scroll is hard to follow; no separation between tree view and grid view logic.
- **Plan**:
  1. Split into `model` (filesystem crawling, filtering), `view` (layout + drawing), and `interaction` (input state machines). Model should be pure and testable without UI dependencies.
  2. Move thumbnail-related concerns into a trait that pulls from `ThumbnailCache` so widget only renders already-prepared textures/data.
  3. Replace ad-hoc drag math with reusable `ScrollState`/`Scrollbar` helpers (shared with list/tab widgets).
  4. Introduce `AssetBrowserProps` struct for configuration (row height, colors, show_hidden) to reduce parameter clutter and encourage reuse elsewhere (e.g., standalone asset picker dialogs).

### 3. `crates/vibe-renderer/src/taa.rs`
- **Role**: Implements AAA-grade TAA pipeline (settings structs, texture management, compute dispatch, jitter helpers).
- **Issues**: Single file mixes parameter definitions, GPU resource lifetime, shader binding layout, and math utilities; minimal reuse for similar post-process passes.
- **Plan**:
  1. Create submodules: `settings.rs`, `history.rs`, `pipeline.rs`, `jitter.rs`. Settings/hyper-parameters can move to serde-friendly struct for config.
  2. Extract shared resource helpers (history ping-pong textures, sampler creation) into a generic `TemporalResources` utility usable by SSR or motion blur.
  3. Document binding layout via strongly typed structs/enums instead of raw integers; enforce with `wgpu::util::DeviceExt` wrappers.
  4. Add property-based/unit tests for deterministic jitter sequences and clamp math (no GPU needed).

### 4. `crates/vibe-ui/src/widgets/menu.rs`
- **Role**: Implements `MenuItem`, dropdown/menu logic, keyboard navigation, drawing, overlay interactions.
- **Issues**: Large enum-driven logic with repeated calculations for layout, hover, submenu placement; little separation of menu bar vs popup vs context menu.
- **Plan**:
  1. Factor out `MenuLayout` (responsible for measuring entries) and `MenuController` (state machine) so widget structs remain light.
  2. Share hit-testing helpers with other widgets (list, tab) via a `widget::interaction` module.
  3. Parameterize styling through `MenuStyle` struct (colors, paddings, icons) to cut down on magic numbers.
  4. Provide snapshot/serialization of menu tree to allow building menus declaratively (useful for editor + runtime UI).

### 5. `crates/vibe-renderer/src/pbr_pipeline.rs`
- **Role**: Houses forward/indirect PBR pipeline creation, bind groups, draw submission, model uniforms.
- **Issues**: Handles everything from shader compilation to batching; complex `RenderPass` building repeated between direct/indirect modes; no layering between CPU scene extraction and GPU draw encoding.
- **Plan**:
  1. Introduce `PbrPass` trait with `prepare`, `record`, `finish` phases; implement for forward + indirect to reduce duplication.
  2. Separate shader module definitions (WGSL constants) from Rust pipeline builder to keep file size manageable.
  3. Add builder structs for bind group layouts to avoid copy/pasting descriptor arrays.
  4. Document GPU resources with Rustdoc tables and link to `graph` resources; include tests for uniform struct packing (align with WGSL).

### 6. `crates/vibe-engine/src/auto_render.rs`
- **Role**: Glue between ECS data and renderer (camera extraction, lights, GPU setup, fallback asset creation, and UI overlay text; duplicates logic from `vibe-renderer` (lighting uniforms, shadow prep).
- **Plan**:
  1. Export `RenderExtraction` traits from `vibe-renderer` so this file can call into shared code; remove custom uniform structs duplicated from renderer.
  2. Split into `extraction.rs` (queries/time), `gpu_init.rs`, and `render_loop.rs`.
  3. Provide config struct for toggling features (fog, contact shadows, TAA) to reduce conditionals.
  4. Write integration tests (headless) verifying extraction populates `RenderWorld` correctly using synthetic worlds.

### 7. `crates/vibe-editor/src/gizmo.rs`
- **Role**: Transform gizmo rendering, hit-testing, interaction.
- **Issues**: Rendering math + input state + snapping rules interwoven, making future gizmo modes (bounds, UV) difficult.
- **Plan**:
  1. Decompose into `Renderer` (GPU buffers & draw), `Controller` (state machine), `Math` (axis/plane calculations).
  2. Use enums w/ data (`GizmoAxis`, `GizmoPlane`) to replace raw indices/strings.
  3. Abstract camera data behind trait so gizmo can be reused in runtime levels.
  4. Add regression tests for ray-axis intersection math.

### 8. `crates/vibe-editor/src/panels/console.rs`
- **Role**: Console UI, log storage/filtering, search, scroll.
- **Issues**: Logging backend entangled with widget; manual scroll/selection duplicated from list widget.
- **Plan**:
  1. Extract `ConsoleBuffer` (ring buffer, filtering, severity toggles) separate from UI widget.
  2. Reuse `ListView` widget for log entries or convert `ConsolePanel` to compose existing widgets (text input, list).
  3. Introduce commands/events for clear/export rather than direct button wiring.

### 9. `crates/vibe-ui/src/widgets/list_view.rs`
- **Role**: Virtualized list (scrolling, selection, multi-select, drag) used by asset browser/console.
- **Issues**: Generic but monolithic; lacks adapter pattern for data sources; duplicates scroll math seen elsewhere.
- **Plan**:
  1. Create `ListAdapter` trait with callbacks for measure/draw/activate; move implementation-specific logic out of widget core.
  2. Share `ScrollState` struct with other scrollable widgets to unify wheel/drag behavior.
  3. Provide `ListViewBuilder` to configure multi-select, virtualization thresholds, and colors.
  4. Add tests for selection range logic and virtualization window calculations.

### 10. `crates/vibe-renderer/src/ssao.rs`
- **Role**: SSAO kernel generation, pipeline, blur.
- **Issues**: Setup maths, kernel generation, and GPU code combined; limited reuse for other screen-space effects.
- **Plan**:
  1. Extract shared SSAO math utilities (kernel sampling, noise textures) into `screen_space` module.
  2. Parameterize blur pipeline via struct to support reuse for SSR/SSGI.
  3. Document resource transitions and move to render graph nodes.

### 11. `crates/vibe-editor/src/app/panel_sync.rs`
- **Role**: Syncs editor state with UI panels (hierarchy, inspector, asset browser, console, context menus).
- **Issues**: Methods extremely long; handles conversions, UI state, command dispatch all at once.
- **Plan**:
  1. Create `HierarchySync`, `InspectorSync`, `AssetBrowserSync` structs each implementing a `PanelSync` trait.
  2. Use data mappers (e.g., convert scene entities → tree nodes) separated from UI-specific logic to allow reuse in tests.
  3. Replace direct widget manipulations with event bus or declarative diff (similar to React) to minimize state drift.

### 12. `crates/vibe-ui/src/widgets/tab_control.rs`
- **Role**: Tab widget with closable tabs, overflow scrolling, events.
- **Issues**: Combined layout, interaction, and animation logic; no virtualization for many tabs; repeated code for hover detection.
- **Plan**:
  1. Extract `TabStrip` (btn layout/scroll) from `TabContent`.
  2. Provide `TabModel` trait so data (title, icon, closable) can come from elsewhere.
  3. Reuse interaction helpers for hover/drag to reduce duplication with menu/list view.

### 13. `crates/vibe-renderer/src/graph/pass.rs` & `graph/resource.rs`
- **Role**: Render graph pass definitions, resource creation/aliasing.
- **Issues**: Graph builder & runtime in same files; resource lifetime tracking verbose; lacks clear separation between compile-time graph description and runtime execution.
- **Plan**:
  1. Split into `builder`, `compiler`, `runtime` modules; define typed resource handles (`TextureHandle`, `BufferHandle`) separate from descriptors.
  2. Generate pass/resource enums via macros or codegen to reduce boilerplate.
  3. Add validation tests ensuring graph catches cycles, lifetime errors.

### 14. `crates/vibe-renderer/src/prefilter.rs` & `irradiance.rs`
- **Role**: Cube map prefilter/irradiance computation for IBL.
- **Issues**: Both modules replicate GPU setup (pipelines, uniforms); math helpers inline; no shared environment processing framework.
- **Plan**:
  1. Create `environment` module with shared shader constants, sample distributions, and `CubeConvolution` trait.
  2. Provide builder for render targets/resolution to avoid duplicated texture creation.
  3. Add CPU reference implementation for validation (low-res) to test output energy conservation.

### 15. `crates/vibe-ui/src/widgets/propertygrid.rs`
- **Role**: Inspector widget for editing typed properties (sections, editors, events).
- **Issues**: Hard-coded editors per type, large match statements; no plugin system for custom property types; extends `Widget` directly making reuse hard.
- **Plan**:
  1. Introduce `PropertyEditor` trait with registry, enabling custom editors via plugins (e.g., color picker, asset handle).
  2. Break into `model` (property definitions), `view` (layout), `editors` (component editors).
  3. Implement virtualization for long property lists using `ListView`.

### 16. `crates/vibe-editor/src/thumbnails.rs`
- **Role**: Manages thumbnail cache (disk + memory), background threads, hash tracking.
- **Issues**: File IO, hashing, channel management, and cache eviction all in one file; manual thread lifecycle; limited configurability.
- **Plan**:
  1. Extract `ThumbnailCache` trait + implementations (`InMemoryCache`, `PersistentCache`).
  2. Wrap worker threads in `ThumbnailWorkerPool` with graceful shutdown + structured logging.
  3. Move hashing logic to separate utility module (reuse for asset pipeline).
  4. Add tests for cache hit/miss logic using temp dirs.

---

## Cross-Cutting Actions

1. **Establish Component Libraries**: Create shared modules for scrollbars, selection models, and interaction states consumed by asset browser, console, list view, and tab control.
2. **Adopt Builders/Configs**: For GPU pipelines and widgets, prefer builder patterns with explicit config structs to reduce optional arguments and magic constants.
3. **Testing Framework**: Add targeted unit/integration tests (math-heavy code can leverage CPU fallbacks). For GPU code, at least validate buffer sizes, layout compatibility, and deterministic sequences.
4. **Documentation & Ownership**: Each extracted module should gain a short `README.md` or module docs summarizing responsibilities and dependencies. Track progress in devlog/status as phases land.

---

_Prepared for @devlog_  
Next steps: prioritize editor core split (`app/mod.rs`) and asset browser modularization, as they have the highest coupling with in-progress features.
