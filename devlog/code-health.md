# Code Health Metrics

> Historical snapshot from January 2026. For current limits see [Contributing](../CONTRIBUTING.md) and run `python3 scripts/code_standards.py` from the repository root.

These measurements document the early refactoring work.

---

## January measurements

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | ~1,446 | < 600 |
| Files > 2000 LOC | 0 | 0 |
| Files > 1000 LOC | 12 | 0 |
| Files > 500 LOC | ~58 | < 5 |
| Clippy warnings (vibe-editor) | 0 | 0 |

**Phase 1 Complete:** Split 6 modules (>2000 LOC) into 40 focused files.
**Phase 2 Complete:** app/mod.rs refactored from 1408 → 981 lines with 9 new modules.
**Phase 3 Complete:** dock_container.rs refactored from 1581 → 6 focused modules (largest: 398 lines).

---

## Refactoring Summary

### Phase 1 - Large Module Splits (Jan 2026)
Split 6 modules with >2000 LOC into 40 focused files:
- `asset_browser/` - Split into browser, types, model, interaction, events, grid_view, tree_view
- `auto_render/` - Split into mod, pipeline, textures, uniforms
- `pbr/` - Split into mod, pipeline, material, bindings
- `taa/` - Split into mod, pipeline, jitter, history
- `menu/` - Split into mod, dropdown, layout, metrics, bar

### Phase 2 - Editor App Refactoring (Jan 2026)
Refactored `app/mod.rs` by extracting focused modules:
- `window_events.rs` - ApplicationHandler impl (~430 lines)
- `context_menus.rs` - Context menu handling
- `input.rs` - Camera/cursor input helpers
- `menus.rs` - Menu bar event handling
- `playmode.rs` - Play mode transitions
- `prefs.rs` - Preferences persistence
- `scene_ops.rs` - Scene file operations
- `tools.rs` - Gizmo tool mode handling

Also fixed all clippy warnings with automatic fixes and targeted allows.

### Phase 3 - DockContainer Widget Refactoring (Jan 2026)
Refactored `dock_container.rs` (1,581 lines) into 6 focused modules:
- `types.rs` (398 lines) - Data structures (DockNode, DockLayout, etc.)
- `layout.rs` (312 lines) - Layout computation logic
- `drawing.rs` (253 lines) - Rendering routines
- `interaction.rs` (187 lines) - Splitter hit testing and dragging
- `mod.rs` (394 lines) - DockContainer widget and Widget impl
- `tests.rs` (305 lines) - Unit tests

---

## How to Check

```bash
# Find largest files
find crates -name "*.rs" -exec wc -l {} \; | sort -rn | head -20

# Run clippy
cargo clippy --package vibe-editor
```

---

## History

| Date | Largest File | Files > 1000 | Notes |
|------|-------------|--------------|-------|
| Jan 2026 | ~1,446 | 12 | Phase 3 complete: dock_container → 6 modules |
| Jan 2026 | ~1,581 | 13 | Phase 2 complete: app module refactored, clippy clean |
| Jan 2026 | ~1,600 | 16 | Phase 1 complete: 6 modules → 40 files |
| Jan 2026 | ~2,647 | 20+ | Baseline after TAA/Fog implementation |

---

## Remaining Large Files

Files > 1000 LOC that could be refactored in future phases:

| File | LOC | Notes |
|------|-----|-------|
| gizmo.rs | 1,446 | GPU buffers + interaction - stable |
| console.rs | 1,298 | Rendering heavy - consider splitting |
| panel_sync.rs | 1,252 | Event handling - could extract more |
| list_view.rs | 1,206 | Rendering + events - stable |
| ssao.rs | 1,161 | GPU shader pipeline - stable |
| tab_control.rs | 1,143 | Widget logic - stable |
| pass.rs | 1,113 | Render graph - stable |
| prefilter.rs | 1,074 | GPU pipeline - stable |
| irradiance.rs | 1,073 | GPU pipeline - stable |
| resource.rs | 1,062 | Render graph - stable |
| propertygrid.rs | 1,024 | Widget logic - stable |
| thumbnails.rs | 1,011 | Could separate cache from generation |

---

*Last Updated: January 2026*
