# Vibe Game Engine - Refactoring Progress

This document tracks ongoing refactoring efforts to improve code quality, maintainability, and organization.

---

## Current Status: Phase 1 Complete

**Start Date:** December 2025
**Phase 1 Completed:** December 2025

---

## Phase 1: app.rs Decomposition

**Goal:** Reduce `crates/vibe-editor/src/app.rs` from 2,743 lines to ~400 lines

### Target Structure
```
crates/vibe-editor/src/
├── app.rs                  (~400 lines) - Core EditorApp, main loop
└── app/
    ├── mod.rs              - Module exports
    ├── renderer.rs         (~300 lines) - 3D viewport rendering
    ├── event_handler.rs    (~400 lines) - Window/input event handling
    ├── ui_builder.rs       (~300 lines) - UI construction and layout
    └── panel_sync.rs       (~200 lines) - Panel state synchronization
```

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Create `app/` module structure | **Done** | Created app/ directory with submodules |
| Extract RenderState → `render_state.rs` | **Done** | 110 lines |
| Extract convert_key_code → `event_handler.rs` | **Done** | 61 lines |
| Create renderer.rs helper functions | **Done** | 135 lines (clear, viewport, ui rendering) |
| Extract `render()` → `renderer.rs` | **Done** | 332 lines total with impl block |
| Extract `window_event()` → `event_handler.rs` | **N/A** | Trait impl cannot be split (see notes) |
| Extract UI building code → `ui_builder.rs` | **Done** | 581 lines (full build_ui method) |
| Extract panel sync functions → `panel_sync.rs` | **Done** | 476 lines (sync + event handlers) |
| Update imports and references | **Done** | Using submodule functions |
| Verify build passes | **Done** | Compiles successfully, 175 tests pass |

### Final State
- `mod.rs`: **1,361 lines** (down from 2,743 - removed **1,382 lines, 50%**)
- `render_state.rs`: 110 lines (RenderState struct + helpers)
- `event_handler.rs`: 61 lines (key code conversion)
- `renderer.rs`: 332 lines (render pass helpers + render() method)
- `panel_sync.rs`: 476 lines (sync methods + event handlers)
- `ui_builder.rs`: 581 lines (complete build_ui impl)
- **Total app/ module**: 2,921 lines (well organized across 6 files)

### Progress
- [x] Module structure created
- [x] build_ui extracted to ui_builder.rs (581 lines)
- [x] sync_hierarchy_tree, sync_inspector_panel extracted
- [x] handle_tree_events, handle_property_events, handle_tool_button_events, handle_console_events extracted
- [x] render() method extracted to renderer.rs
- [x] **Phase 1 Complete** (50% reduction achieved)

### Note on window_event()
The `window_event()` method is part of `impl ApplicationHandler for EditorApp` - a trait implementation that **cannot be split across files in Rust**. The method is already well-factored, delegating to helper methods like `handle_camera_input()`, `handle_gizmo_drag()`, etc. Further extraction is not possible without major refactoring.

---

## Phase 2: Test Organization

**Goal:** Move integration tests to `tests/` directories per Rust best practices

### Rust Test Organization Best Practices
- **Unit tests** (`#[cfg(test)]` inline): Test private functions, small units
- **Integration tests** (`tests/` directory): Test public API, cross-module behavior
- **Doc tests** (in `///` comments): Test examples in documentation

### Target Structure
```
crates/vibe-editor/
├── src/
│   └── ... (keep small unit tests inline)
└── tests/
    ├── integration/
    │   ├── app_tests.rs
    │   ├── asset_browser_tests.rs
    │   ├── gizmo_tests.rs
    │   └── thumbnail_tests.rs
    └── common/
        └── mod.rs          - Shared test utilities

crates/vibe-ui/
├── src/
│   └── ...
└── tests/
    ├── widget_tests.rs
    ├── menu_tests.rs
    └── layout_tests.rs
```

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Create `crates/vibe-editor/tests/` | Not Started | |
| Migrate thumbnail integration tests | Not Started | ~27 tests |
| Migrate asset_browser tests | Not Started | |
| Create `crates/vibe-ui/tests/` | Not Started | |
| Migrate widget tests | Not Started | |
| Create shared test utilities | Not Started | |
| Update CI configuration | Not Started | |

### Progress
- [ ] Phase 2 Complete

---

## Phase 3: Asset Browser Refactoring

**Goal:** Split `asset_browser.rs` (2,285 lines) into focused modules

### Target Structure
```
crates/vibe-editor/src/panels/
└── asset_browser/
    ├── mod.rs              (~150 lines) - Public API, AssetBrowser struct
    ├── browser.rs          (~400 lines) - Core widget implementation
    ├── scanner.rs          (~200 lines) - File system scanning
    ├── filter.rs           (~150 lines) - Search and filter logic
    ├── tree_view.rs        (~300 lines) - Tree rendering mode
    ├── flat_view.rs        (~250 lines) - Flat list rendering mode
    ├── drag_drop.rs        (~150 lines) - Drag and drop handling
    └── events.rs           (~100 lines) - Event types and handling
```

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Create `asset_browser/` module | Not Started | |
| Extract file scanning logic | Not Started | |
| Extract filter/search logic | Not Started | |
| Extract tree view rendering | Not Started | |
| Extract flat view rendering | Not Started | |
| Extract drag & drop | Not Started | |
| Extract event types | Not Started | |
| Update panel imports | Not Started | |

### Progress
- [ ] Phase 3 Complete

---

## Phase 4: Command Types Split

**Goal:** Split `commands/types.rs` (1,353 lines) by domain

### Target Structure
```
crates/vibe-editor/src/commands/
├── mod.rs                  - Re-exports
├── history.rs              - CommandHistory (existing)
├── traits.rs               (~50 lines) - Command trait
├── transform.rs            (~200 lines) - TransformChangeCommand
├── entity.rs               (~300 lines) - Create/Delete/Rename
├── component.rs            (~200 lines) - Add/Remove component
├── hierarchy.rs            (~150 lines) - Reparent, reorder
├── asset.rs                (~200 lines) - Asset commands
└── clipboard.rs            (~150 lines) - Copy/Paste
```

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Create command submodules | Not Started | |
| Extract Command trait | Not Started | |
| Move TransformChangeCommand | Not Started | |
| Move entity commands | Not Started | |
| Move component commands | Not Started | |
| Move hierarchy commands | Not Started | |
| Move asset commands | Not Started | |
| Move clipboard commands | Not Started | |
| Update mod.rs exports | Not Started | |

### Progress
- [ ] Phase 4 Complete

---

## Phase 5: Error Handling Cleanup

**Goal:** Replace inappropriate `unwrap()` with proper error handling

### Priority Files
| File | Unwraps | Priority | Notes |
|------|---------|----------|-------|
| `theme.rs` | 30 | HIGH | Use const colors |
| `app.rs` | 21 | MEDIUM | Mix of valid/invalid |
| `commands/types.rs` | 17 | MEDIUM | Command processing |
| `transform.rs` | 11 | LOW | Hierarchy traversal |
| `spawner.rs` | 11 | LOW | Entity spawning |
| `document.rs` | 10 | LOW | Scene loading |

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Fix `theme.rs` - use const colors | Not Started | 30 unwraps |
| Audit `app.rs` unwraps | Not Started | Keep valid, fix others |
| Audit `commands/types.rs` | Not Started | |
| Add `.expect()` messages | Not Started | For intentional unwraps |
| Document error handling policy | Not Started | |

### Progress
- [ ] Phase 5 Complete

---

## Phase 6: Documentation

**Goal:** Document all public items and add architecture docs

### Missing Documentation
| File | Items | Status |
|------|-------|--------|
| `menu.rs` | MenuItemKind, MenuItem, MenuEvent | Not Started |
| `tab_control.rs` | Tab, TabChangedEvent, TabClosedEvent | Not Started |
| `app.rs` | Module architecture | Not Started |
| `widgets/mod.rs` | Widget trait explanation | Not Started |

### Tasks
| Task | Status | Notes |
|------|--------|-------|
| Document menu.rs public items | Not Started | |
| Document tab_control.rs items | Not Started | |
| Add app.rs architecture docs | Not Started | |
| Add widget system docs | Not Started | |
| Run `cargo doc` and fix warnings | Not Started | |

### Progress
- [ ] Phase 6 Complete

---

## Metrics Tracking

| Metric | Baseline | Current | Target |
|--------|----------|---------|--------|
| Largest file (LOC) | 2,743 | 1,361 | < 600 |
| Files > 1000 LOC | 9 | 7 | 0 |
| Files > 500 LOC | 17 | 16 | < 5 |
| Unwrap() (non-test) | 68 | 68 | < 20 |
| Avg function length | ~45 | ~45 | < 30 |

---

## Completed Refactoring

### December 2025 - Phase 1 Complete: app.rs Decomposition

**Extracted modules:**
- `render_state.rs` (110 lines) - RenderState struct and depth texture helpers
- `event_handler.rs` (61 lines) - Key code conversion
- `renderer.rs` (332 lines) - render() method + render pass helpers
- `ui_builder.rs` (581 lines) - Complete build_ui() implementation
- `panel_sync.rs` (476 lines) - Panel sync and event handlers

**Results:**
- mod.rs reduced from 2,743 to **1,361 lines** (-1,382 lines, **-50%**)
- Build passes with warnings only
- All 175 tests pass

**Limitation discovered:**
- `window_event()` is part of `impl ApplicationHandler for EditorApp` trait
- Rust trait implementations cannot be split across files
- The method is already well-factored with helper method delegation

---

## Notes & Decisions

### Test Organization Decision
**Decision:** Use hybrid approach
- Keep small unit tests inline
- Move integration tests to `tests/` directory
- Use `tests/common/mod.rs` for shared fixtures

### Error Handling Policy
**Decision:** TBD
- Use `.expect("reason")` for programmer errors
- Use `Result<T, E>` for recoverable errors
- Use `thiserror` for custom error types

---

## References

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Rust Book - Testing](https://doc.rust-lang.org/book/ch11-00-testing.html)
- [Rust Book - Modules](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html)

---

*Last Updated: December 2025*
