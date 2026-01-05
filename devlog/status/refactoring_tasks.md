# Large File Refactoring - Task Breakdown

**Status:** Phase 1 Complete
**Created:** 2026-01-05
**Updated:** 2026-01-05
**Target:** Reduce all files to <500 LOC (max 1000 with justification)

---

## Progress Summary

| Phase | Status | Tasks Completed |
|-------|--------|-----------------|
| Phase 1 | ✅ Complete | A1, A2, B1, B2, C1, D1 |
| Phase 2 | 📋 Pending | A3, A4, A5, A6, B3, B6, B7, C2 |
| Phase 3 | 📋 Pending | B4, B5, B8, B9, C3, C4 |

### Metrics Before/After Phase 1

| Metric | Before | After | Change |
|--------|--------|-------|--------|
| Files > 2000 LOC | 6 | 0 | -6 |
| Files > 1000 LOC | 20 | 16 | -4 |
| Largest file | 2,647 | 1,600 | -1,047 |

---

## Overview

This document breaks down the refactoring of 20 oversized files (~30,320 LOC total) into
independent, parallelizable tasks for sub-agents.

### Summary by Crate

| Crate | Files | Original LOC | Status |
|-------|-------|--------------|--------|
| vibe-editor | 6 | 9,106 | ✅ A1, A2 done |
| vibe-renderer | 9 | 12,460 | ✅ B1, B2 done |
| vibe-ui | 4 | 5,634 | ✅ C1 done |
| vibe-engine | 1 | 2,120 | ✅ D1 done |

---

## Workstream A: vibe-editor Refactoring

### Task A1: Split `app/mod.rs` (2,647 LOC → ~8 files) ✅ COMPLETE

**File:** `crates/vibe-editor/src/app/mod.rs`
**Goal:** Decompose the monolithic EditorApp into focused modules
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-editor/src/app/
├── mod.rs              # 313 LOC - EditorApp struct, orchestration
├── windowing.rs        # 466 LOC - ApplicationHandler impl, window lifecycle
├── input.rs            # 268 LOC - Input event conversion, modifier tracking
├── menus.rs            # 184 LOC - Menu bar and actions
├── context_menus.rs    # 284 LOC - Context menu handling
├── tools.rs            # 117 LOC - GizmoMode, tool state
├── playmode.rs         # 74 LOC - Play/pause mode
├── prefs.rs            # 79 LOC - Editor preferences
└── scene_ops.rs        # 302 LOC - Scene operations
```

**Dependencies:** None
**Complexity:** High

---

### Task A2: Split `panels/asset_browser/browser.rs` (2,535 LOC → 7 files) ✅ COMPLETE

**File:** `crates/vibe-editor/src/panels/asset_browser/browser.rs`
**Goal:** Separate data model, view, and interaction logic
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-editor/src/panels/asset_browser/
├── mod.rs              # 29 LOC - Re-exports
├── browser.rs          # 821 LOC - Main AssetBrowser widget
├── events.rs           # 414 LOC - Event handling (mouse, keyboard, drag)
├── model.rs            # 436 LOC - Filesystem scanning, filtering, search
├── tree_view.rs        # 278 LOC - Directory tree rendering
├── grid_view.rs        # 546 LOC - File grid/list rendering
├── interaction.rs      # 560 LOC - Selection, drag-drop, scroll state
├── types.rs            # 278 LOC - AssetEntry, BrowserState, enums
└── tests.rs            # 404 LOC - Unit tests (test-only)
```

**Dependencies:** None
**Complexity:** High

---

### Task A3: Split `gizmo.rs` (1,444 LOC → ~4 files)

**File:** `crates/vibe-editor/src/gizmo.rs`
**Goal:** Separate rendering, math, and interaction

**Deliverables:**
```
crates/vibe-editor/src/gizmo/
├── mod.rs              # ~100 LOC - Re-exports, GizmoMode enum
├── renderer.rs         # ~400 LOC - GPU buffers, draw calls
├── math.rs             # ~300 LOC - Ray-axis intersection, plane math
├── controller.rs       # ~400 LOC - Input state machine, snapping
└── types.rs            # ~150 LOC - GizmoAxis, GizmoPlane, config
```

**Implementation Steps:**
1. Create module directory, move `gizmo.rs` content
2. Extract `types.rs` - GizmoMode, GizmoAxis, configuration structs
3. Extract `math.rs` - all intersection and projection calculations
4. Extract `renderer.rs` - mesh generation, draw commands
5. Extract `controller.rs` - drag state, input handling
6. Update `mod.rs` to compose and re-export

**Dependencies:** None
**Estimated Complexity:** Medium

---

### Task A4: Split `panels/console.rs` (1,295 LOC → ~3 files)

**File:** `crates/vibe-editor/src/panels/console.rs`
**Goal:** Separate log buffer from UI widget

**Deliverables:**
```
crates/vibe-editor/src/panels/console/
├── mod.rs              # ~100 LOC - Re-exports
├── widget.rs           # ~400 LOC - ConsolePanel widget
├── buffer.rs           # ~400 LOC - Ring buffer, filtering, severity
└── search.rs           # ~200 LOC - Search/filter state machine
```

**Implementation Steps:**
1. Extract `buffer.rs` - ConsoleBuffer with log storage, filtering
2. Extract `search.rs` - search input handling, filter state
3. Refactor `widget.rs` to use buffer and search modules
4. Ensure buffer is testable without UI

**Dependencies:** None
**Estimated Complexity:** Low

---

### Task A5: Split `app/panel_sync.rs` (1,162 LOC → ~4 files)

**File:** `crates/vibe-editor/src/app/panel_sync.rs`
**Goal:** Create focused sync modules per panel type

**Deliverables:**
```
crates/vibe-editor/src/app/
├── panel_sync/
│   ├── mod.rs              # ~100 LOC - PanelSync trait, orchestration
│   ├── hierarchy.rs        # ~300 LOC - HierarchySync
│   ├── inspector.rs        # ~300 LOC - InspectorSync
│   └── asset_browser.rs    # ~300 LOC - AssetBrowserSync
```

**Implementation Steps:**
1. Define `PanelSync` trait with common interface
2. Extract sync logic for each panel type
3. Create data mappers (entity → tree node, etc.)
4. Add unit tests for mappers

**Dependencies:** Task A1 (shares app/ directory)
**Estimated Complexity:** Medium

---

### Task A6: Split `thumbnails.rs` (1,023 LOC → ~3 files)

**File:** `crates/vibe-editor/src/thumbnails.rs`
**Goal:** Separate cache logic from worker management

**Deliverables:**
```
crates/vibe-editor/src/thumbnails/
├── mod.rs              # ~100 LOC - Re-exports, ThumbnailCache facade
├── cache.rs            # ~400 LOC - In-memory + disk cache logic
├── worker.rs           # ~300 LOC - Thread pool, job queue
└── hash.rs             # ~150 LOC - Path hashing utilities
```

**Implementation Steps:**
1. Extract `hash.rs` - path hashing, cache key generation
2. Extract `cache.rs` - LRU cache, disk persistence
3. Extract `worker.rs` - background thread management
4. Add tests for cache hit/miss logic

**Dependencies:** None
**Estimated Complexity:** Low

---

## Workstream B: vibe-renderer Refactoring

### Task B1: Split `taa.rs` (2,322 LOC → 6 files) ✅ COMPLETE

**File:** `crates/vibe-renderer/src/taa.rs`
**Goal:** Modularize TAA pipeline components
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-renderer/src/taa/
├── mod.rs              # 44 LOC - Re-exports
├── settings.rs         # 176 LOC - TaaSettings, presets, builder
├── pipeline.rs         # 936 LOC - TaaPipeline core implementation
├── resources.rs        # 361 LOC - History textures, ping-pong buffers
├── jitter.rs           # 166 LOC - Halton sequence, projection jitter
└── uniforms.rs         # 234 LOC - TaaParams, TaaCameraUniform
```

**Dependencies:** None
**Complexity:** Medium

---

### Task B2: Split `pbr_pipeline.rs` (2,094 LOC → 5 files) ✅ COMPLETE

**File:** `crates/vibe-renderer/src/pbr_pipeline.rs`
**Goal:** Separate pipeline creation from draw encoding
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-renderer/src/pbr/
├── mod.rs              # 47 LOC - Re-exports
├── forward.rs          # 617 LOC - Forward rendering pass
├── indirect.rs         # 554 LOC - Indirect/GPU-driven rendering
├── bindings.rs         # 467 LOC - Bind group layouts, builders
└── uniforms.rs         # 285 LOC - ModelUniform, MaterialUniform
```

**Dependencies:** None
**Complexity:** High

---

### Task B3: Split `post_process.rs` (1,297 LOC → ~3 files)

**File:** `crates/vibe-renderer/src/post_process.rs`
**Goal:** Separate effect management from individual effects

**Deliverables:**
```
crates/vibe-renderer/src/post_process/
├── mod.rs              # ~200 LOC - PostProcessStack, effect ordering
├── manager.rs          # ~400 LOC - Resource management, resize handling
├── settings.rs         # ~300 LOC - PostProcessSettings, per-effect configs
└── chain.rs            # ~300 LOC - Effect chaining, ping-pong logic
```

**Implementation Steps:**
1. Extract `settings.rs` - all configuration structs
2. Extract `chain.rs` - effect sequencing logic
3. Extract `manager.rs` - resource lifecycle
4. Keep `mod.rs` as public API facade

**Dependencies:** Tasks B1, B4, B5 (post-process effects)
**Estimated Complexity:** Medium

---

### Task B4: Split `ssr.rs` (1,284 LOC → ~4 files)

**File:** `crates/vibe-renderer/src/ssr.rs`
**Goal:** Modularize SSR pipeline similar to TAA

**Deliverables:**
```
crates/vibe-renderer/src/ssr/
├── mod.rs              # ~100 LOC - Re-exports
├── settings.rs         # ~150 LOC - SsrSettings, quality presets
├── pipeline.rs         # ~500 LOC - SsrPipeline core
├── trace.rs            # ~300 LOC - Ray marching logic
└── resolve.rs          # ~200 LOC - Temporal resolve, filtering
```

**Implementation Steps:**
1. Extract `settings.rs` - configuration with serde
2. Extract `trace.rs` - screen-space ray marching
3. Extract `resolve.rs` - temporal accumulation
4. Refactor `pipeline.rs` as composition

**Dependencies:** None
**Estimated Complexity:** Medium

---

### Task B5: Split `ssao.rs` (1,169 LOC → ~4 files)

**File:** `crates/vibe-renderer/src/ssao.rs`
**Goal:** Separate kernel generation from pipeline

**Deliverables:**
```
crates/vibe-renderer/src/ssao/
├── mod.rs              # ~100 LOC - Re-exports
├── settings.rs         # ~150 LOC - SsaoSettings
├── pipeline.rs         # ~400 LOC - SsaoPipeline core
├── kernel.rs           # ~250 LOC - Sample kernel generation, noise
└── blur.rs             # ~200 LOC - Bilateral blur pass
```

**Implementation Steps:**
1. Extract `kernel.rs` - sample generation, noise texture
2. Extract `blur.rs` - blur pass implementation
3. Extract `settings.rs` - configuration
4. Refactor `pipeline.rs`

**Dependencies:** None
**Estimated Complexity:** Low

---

### Task B6: Split `graph/pass.rs` (1,113 LOC → ~3 files)

**File:** `crates/vibe-renderer/src/graph/pass.rs`
**Goal:** Separate pass definition from scheduling

**Deliverables:**
```
crates/vibe-renderer/src/graph/
├── pass/
│   ├── mod.rs          # ~100 LOC - Re-exports
│   ├── definition.rs   # ~400 LOC - Pass struct, builder
│   ├── scheduling.rs   # ~300 LOC - Dependency resolution
│   └── execution.rs    # ~250 LOC - Runtime pass execution
```

**Implementation Steps:**
1. Extract `definition.rs` - RenderPass struct, PassBuilder
2. Extract `scheduling.rs` - dependency graph, ordering
3. Extract `execution.rs` - command encoding
4. Keep barrier logic centralized

**Dependencies:** Task B7 (shares graph/ directory)
**Estimated Complexity:** Medium

---

### Task B7: Split `graph/resource.rs` (1,044 LOC → ~3 files)

**File:** `crates/vibe-renderer/src/graph/resource.rs`
**Goal:** Separate resource definition from lifetime tracking

**Deliverables:**
```
crates/vibe-renderer/src/graph/
├── resource/
│   ├── mod.rs          # ~100 LOC - Re-exports
│   ├── handles.rs      # ~250 LOC - TextureHandle, BufferHandle
│   ├── descriptors.rs  # ~300 LOC - Resource descriptors, specs
│   └── lifetime.rs     # ~350 LOC - Aliasing, lifetime tracking
```

**Implementation Steps:**
1. Extract `handles.rs` - typed resource handles
2. Extract `descriptors.rs` - resource specifications
3. Extract `lifetime.rs` - aliasing and reuse logic
4. Add validation tests for lifetime errors

**Dependencies:** Task B6 (shares graph/ directory)
**Estimated Complexity:** Medium

---

### Task B8: Split `prefilter.rs` (1,067 LOC → ~3 files)

**File:** `crates/vibe-renderer/src/prefilter.rs`
**Goal:** Extract shared IBL utilities

**Deliverables:**
```
crates/vibe-renderer/src/ibl/
├── mod.rs              # ~100 LOC - Re-exports
├── prefilter.rs        # ~400 LOC - Prefilter pipeline
├── common.rs           # ~300 LOC - Shared cubemap utilities, sampling
└── mipmap.rs           # ~200 LOC - Mip level generation
```

**Implementation Steps:**
1. Create `ibl/` module directory
2. Extract `common.rs` - shared math, sampling functions
3. Extract `mipmap.rs` - roughness mip generation
4. Refactor `prefilter.rs`

**Dependencies:** Task B9 (shares IBL code)
**Estimated Complexity:** Low

---

### Task B9: Split `irradiance.rs` (1,070 LOC → ~2 files)

**File:** `crates/vibe-renderer/src/irradiance.rs`
**Goal:** Share code with prefilter module

**Deliverables:**
```
crates/vibe-renderer/src/ibl/
├── irradiance.rs       # ~400 LOC - Irradiance convolution pipeline
└── (uses common.rs from Task B8)
```

**Implementation Steps:**
1. Move to `ibl/` directory
2. Use shared `common.rs` from Task B8
3. Remove duplicated cubemap utilities
4. Verify output matches original

**Dependencies:** Task B8 (must complete first)
**Estimated Complexity:** Low

---

## Workstream C: vibe-ui Refactoring

### Task C1: Split `widgets/menu.rs` (2,231 LOC → 7 files) ✅ COMPLETE

**File:** `crates/vibe-ui/src/widgets/menu.rs`
**Goal:** Separate menu types and controller logic
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-ui/src/widgets/menu/
├── mod.rs              # 18 LOC - Re-exports
├── item.rs             # 197 LOC - MenuItem, MenuAction
├── bar.rs              # 569 LOC - MenuBar widget
├── dropdown.rs         # 816 LOC - Dropdown/popup menu
├── controller.rs       # 335 LOC - State machine, keyboard nav
├── layout.rs           # 281 LOC - Position/size calculations
└── render.rs           # 301 LOC - Shared rendering utilities
```

**Dependencies:** None
**Complexity:** High

---

### Task C2: Split `widgets/list_view.rs` (1,206 LOC → ~4 files)

**File:** `crates/vibe-ui/src/widgets/list_view.rs`
**Goal:** Create reusable scroll and selection helpers

**Deliverables:**
```
crates/vibe-ui/src/widgets/list_view/
├── mod.rs              # ~100 LOC - Re-exports
├── widget.rs           # ~350 LOC - ListView widget core
├── adapter.rs          # ~200 LOC - ListAdapter trait
├── selection.rs        # ~250 LOC - Selection model, multi-select
└── virtualization.rs   # ~250 LOC - Row recycling, visible range
```

**Implementation Steps:**
1. Extract `adapter.rs` - define ListAdapter trait
2. Extract `selection.rs` - selection state, range ops
3. Extract `virtualization.rs` - visible window calculations
4. Refactor `widget.rs` to use adapters

**Dependencies:** None
**Estimated Complexity:** Medium

---

### Task C3: Split `widgets/tab_control.rs` (1,154 LOC → ~3 files)

**File:** `crates/vibe-ui/src/widgets/tab_control.rs`
**Goal:** Separate strip from content area

**Deliverables:**
```
crates/vibe-ui/src/widgets/tab_control/
├── mod.rs              # ~100 LOC - Re-exports
├── widget.rs           # ~400 LOC - TabControl widget
├── strip.rs            # ~350 LOC - Tab strip, overflow handling
└── model.rs            # ~250 LOC - TabModel trait, Tab struct
```

**Implementation Steps:**
1. Extract `model.rs` - Tab data structure, TabModel trait
2. Extract `strip.rs` - tab button layout, scrolling
3. Refactor `widget.rs` to compose strip + content

**Dependencies:** None
**Estimated Complexity:** Low

---

### Task C4: Split `widgets/propertygrid.rs` (1,043 LOC → ~4 files)

**File:** `crates/vibe-ui/src/widgets/propertygrid.rs`
**Goal:** Create pluggable property editor system

**Deliverables:**
```
crates/vibe-ui/src/widgets/propertygrid/
├── mod.rs              # ~100 LOC - Re-exports
├── widget.rs           # ~300 LOC - PropertyGrid widget
├── model.rs            # ~200 LOC - Property, PropertySection structs
├── editors.rs          # ~300 LOC - Built-in editors (number, text, bool)
└── registry.rs         # ~100 LOC - PropertyEditor trait, registration
```

**Implementation Steps:**
1. Extract `model.rs` - Property, PropertyValue, PropertySection
2. Extract `registry.rs` - PropertyEditor trait
3. Extract `editors.rs` - default editor implementations
4. Refactor `widget.rs` to use registry

**Dependencies:** None
**Estimated Complexity:** Medium

---

## Workstream D: vibe-engine Refactoring

### Task D1: Split `auto_render.rs` (2,120 LOC → 7 files) ✅ COMPLETE

**File:** `crates/vibe-engine/src/auto_render.rs`
**Goal:** Separate ECS extraction from GPU rendering
**Status:** ✅ Completed 2026-01-05

**Result:**
```
crates/vibe-engine/src/auto_render/
├── mod.rs              # 122 LOC - AutoRenderPlugin, system registration
├── state.rs            # 195 LOC - AutoRenderState struct
├── extraction.rs       # 463 LOC - Camera, lights, mesh extraction
├── gpu_init.rs         # 383 LOC - Device/surface creation
├── render_loop.rs      # 652 LOC - Frame rendering, post-process
├── overlay.rs          # 144 LOC - Debug overlay text
└── uniforms.rs         # 99 LOC - GPU uniform structs
```

**Dependencies:** None
**Complexity:** High

---

## Execution Plan

### Phase 1: Independent Tasks ✅ COMPLETE

All Phase 1 tasks have been completed:

| Task | File | Status | Result |
|------|------|--------|--------|
| A1 | app/mod.rs | ✅ Done | 2,647 → 8 files |
| A2 | asset_browser/browser.rs | ✅ Done | 2,535 → 7 files |
| B1 | taa.rs | ✅ Done | 2,322 → 6 files |
| B2 | pbr_pipeline.rs | ✅ Done | 2,094 → 5 files |
| C1 | menu.rs | ✅ Done | 2,231 → 7 files |
| D1 | auto_render.rs | ✅ Done | 2,120 → 7 files |

### Phase 2: Secondary Tasks (Pending)

| Task | File | Dependency | Status |
|------|------|------------|--------|
| A5 | panel_sync.rs | A1 ✅ | 📋 Ready |
| A3 | gizmo.rs | None | 📋 Ready |
| B3 | post_process.rs | B1 ✅ | 📋 Ready |
| B6, B7 | graph/*.rs | None | 📋 Ready |
| C2 | list_view.rs | None | 📋 Ready |
| A4 | console.rs | None | 📋 Ready |

### Phase 3: Remaining Tasks (Pending)

| Task | File | Dependency | Status |
|------|------|------------|--------|
| A6 | thumbnails.rs | None | 📋 Ready |
| B4 | ssr.rs | None | 📋 Ready |
| B5 | ssao.rs | None | 📋 Ready |
| B8, B9 | prefilter.rs, irradiance.rs | B8 first | 📋 Ready |
| C3 | tab_control.rs | None | 📋 Ready |
| C4 | propertygrid.rs | None | 📋 Ready |

---

## Agent Instructions Template

Each agent should follow this process:

```markdown
## Task: [TASK_ID] - Split [FILENAME]

### Before Starting
1. Read CLAUDE.md and CONTRIBUTING.md
2. Run `cargo test -p [CRATE]` to establish baseline
3. Read the entire source file to understand structure

### Implementation
1. Create module directory if needed
2. Extract files one at a time, smallest first
3. After each extraction:
   - Run `cargo check -p [CRATE]`
   - Fix any compilation errors
   - Run `cargo test -p [CRATE]`
4. Update mod.rs with re-exports
5. Run `cargo clippy -p [CRATE]`
6. Run `cargo fmt -p [CRATE]`

### Acceptance Criteria
- [ ] All new files are <500 LOC
- [ ] All tests pass
- [ ] No clippy warnings
- [ ] Code is formatted
- [ ] Public API unchanged (re-exports work)

### Do NOT
- Change public API signatures
- Add new dependencies
- Refactor unrelated code
- Add AI attribution to commits
```

---

## Verification Commands

After all tasks complete:

```bash
# Verify no file exceeds target
find crates -name "*.rs" -exec wc -l {} \; | awk '$1 > 500 {print}'

# Full test suite
cargo test --all

# Clippy clean
cargo clippy --all-targets

# Format check
cargo fmt --all -- --check
```
