# Editor Refactoring Implementation Plan

> **Historical record.** These phases address the [January 2026 review](editor-refactor-review.md) of the former editor.
> Check [editor status](../status/editor.md) for remaining work. [Archive index](README.md)

**Date**: 2026-01-09
**Based on**: editor-refactor-review.md
**Status**: Phase 2 Complete

## Completion Status

### Phase 1: COMPLETED (2026-01-09)
- [x] Task 1.1: Removed `untitled_scene_counter` from EditorApp
- [x] Task 1.2: Removed unused ConfirmSaveDialog (293 lines deleted)
- [x] Task 1.3: Fixed 7 bare `.unwrap()` calls with `.expect("reason")`
- [x] Task 1.4: Removed unused imports from commands/mod.rs and dialogs/mod.rs
- [x] Fixed accidental removal of `scene_manager` field and bridge methods

### Phase 2: COMPLETED (2026-01-09)
- [x] Task 2.1: Removed blanket `#![allow(dead_code)]` from 5 files, applied selective allows with justification
- [x] Task 2.2: Split gizmo.rs (1446 lines) into 4 modules:
  - `gizmo/mod.rs` (199 lines) - Enums and re-exports
  - `gizmo/drag_state.rs` (218 lines) - Drag state management
  - `gizmo/picking.rs` (440 lines) - Ray picking
  - `gizmo/renderer.rs` (666 lines) - GPU rendering
- [x] Task 2.3: Split panel_sync.rs (1342 lines) into 4 modules:
  - `panel_sync/mod.rs` (628 lines) - Common utilities
  - `panel_sync/hierarchy.rs` (141 lines) - Tree sync
  - `panel_sync/inspector.rs` (331 lines) - Property grid
  - `panel_sync/asset_browser.rs` (296 lines) - Asset events

### Phase 3: OPTIONAL (Quality Improvements)
- [ ] Task 3.1: Refactor `render()` method (270 lines) into focused submethods
- [ ] Task 3.2: Standardize scene access patterns with deprecation warnings
- [ ] Task 3.3: Add FrameRenderData struct to eliminate scene cloning

---

## Overview

This plan addresses the technical debt identified in the code review. Tasks are organized by priority and can be executed in parallel where dependencies allow.

---

## Phase 1: Immediate Fixes (Critical)

### Task 1.1: Remove Dead Code - `untitled_scene_counter`
- **File**: `crates/vibe-editor/src/app/mod.rs`
- **Action**: Remove `untitled_scene_counter` field (line ~249) and its initialization
- **Reason**: SceneManager has its own counter, this field is never used

### Task 1.2: Remove Unused ConfirmSaveDialog
- **Files**:
  - `crates/vibe-editor/src/dialogs/confirm_save.rs` (remove or defer)
  - `crates/vibe-editor/src/dialogs/mod.rs` (update exports)
  - `crates/vibe-editor/src/app/mod.rs` (remove field and initialization)
- **Action**: Remove unused dialog code since it's not wired up
- **Reason**: All variants/fields are unused, causing compiler warnings

### Task 1.3: Fix Bare `.unwrap()` Calls
- **Files**: Multiple
  - `app/mod.rs:401` - surface creation
  - `app/tools.rs:42-43` - color parsing
  - `app/playmode.rs:80-97` - color parsing
  - `app/ui_builder.rs` - color parsing
  - `picking.rs` - result unpacking
  - `gizmo.rs` - tuple unpacking
- **Action**: Replace with `.expect("descriptive reason")`
- **Reason**: CONTRIBUTING.md mandates no bare `.unwrap()` in library code

### Task 1.4: Remove Unused Imports
- **Files**:
  - `crates/vibe-editor/src/commands/mod.rs:54` - `AddComponentCommand`, `RemoveComponentCommand`
  - `crates/vibe-editor/src/dialogs/mod.rs:7` - `ConfirmSaveResult`, `PendingAction`
- **Action**: Remove unused pub use statements
- **Reason**: Compiler warnings for unused imports

---

## Phase 2: Code Organization (Short-Term)

### Task 2.1: Remove Blanket `#![allow(dead_code)]`
- **Files**:
  - `app/mod.rs:12`
  - `app/ui_builder.rs:8`
  - `dialogs/project_browser.rs:3`
  - `panels/asset_browser/browser.rs:11`
  - `panels/asset_browser/types.rs:9`
- **Action**: Remove blanket allows, apply selectively with justification
- **Reason**: Masks genuine dead code

### Task 2.2: Split `gizmo.rs` (1446 lines)
- **Current**: `crates/vibe-editor/src/gizmo.rs`
- **Target Structure**:
  ```
  gizmo/
    mod.rs          # Re-exports, GizmoMode, GizmoAxis enums
    renderer.rs     # GizmoRenderer, GPU resources
    drag_state.rs   # DragState, transform calculations
    picking.rs      # pick_axis, ray intersection
  ```
- **Reason**: File is 3x the 500-line guideline

### Task 2.3: Split `panel_sync.rs` (1342 lines)
- **Current**: `crates/vibe-editor/src/app/panel_sync.rs`
- **Target Structure**:
  ```
  panel_sync/
    mod.rs          # Re-exports, common sync logic
    hierarchy.rs    # Hierarchy tree sync
    inspector.rs    # Inspector/property grid sync
    asset_browser.rs # Asset browser events
  ```
- **Reason**: File is 2.5x the 500-line guideline

---

## Phase 3: Quality Improvements (Medium-Term)

### Task 3.1: Refactor `render()` Method
- **File**: `crates/vibe-editor/src/app/renderer.rs`
- **Action**: Extract 270-line render() into focused submethods
- **Target**:
  ```rust
  fn render(&mut self) {
      self.process_frame_events();
      self.update_ui_state();
      self.layout_and_draw_ui();
      self.draw_overlays();
      self.render_3d_viewport();
      self.submit_gpu_commands();
  }
  ```

### Task 3.2: Standardize Scene Access Patterns
- **Action**: Add `#[deprecated]` to direct state access methods
- **Files**: `crates/vibe-editor/src/state/mod.rs`

### Task 3.3: Add FrameRenderData Struct
- **Action**: Eliminate scene cloning in render loop
- **File**: `crates/vibe-editor/src/app/renderer.rs`

---

## Execution Order

```
Phase 1 (Parallel):
  ├── Task 1.1: Remove untitled_scene_counter
  ├── Task 1.2: Remove ConfirmSaveDialog
  ├── Task 1.3: Fix .unwrap() calls
  └── Task 1.4: Remove unused imports

Phase 2 (After Phase 1):
  ├── Task 2.1: Remove blanket #![allow(dead_code)]
  ├── Task 2.2: Split gizmo.rs
  └── Task 2.3: Split panel_sync.rs

Phase 3 (After Phase 2):
  └── Tasks 3.1-3.3: Quality improvements
```

---

## Verification

After each phase:
```bash
cargo fmt --all
cargo clippy --all-targets
cargo test --package vibe-editor
cargo build --package vibe-editor
```

---

*Plan created by Claude Code (Opus 4.5)*
