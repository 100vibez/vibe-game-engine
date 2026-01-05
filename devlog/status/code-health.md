# Code Health Metrics

Track these metrics to monitor code quality and technical debt.

---

## Current Metrics

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | ~1,581 | < 600 |
| Files > 2000 LOC | 0 | 0 |
| Files > 1000 LOC | 13 | 0 |
| Files > 500 LOC | ~59 | < 5 |
| Clippy warnings (vibe-editor) | 0 | 0 |

**Phase 1 Complete:** Split 6 modules (>2000 LOC) into 40 focused files.
**Phase 2 Complete:** app/mod.rs refactored from 1408 → 981 lines with 9 new modules.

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
| Jan 2026 | ~1,581 | 13 | Phase 2 complete: app module refactored, clippy clean |
| Jan 2026 | ~1,600 | 16 | Phase 1 complete: 6 modules → 40 files |
| Jan 2026 | ~2,647 | 20+ | Baseline after TAA/Fog implementation |

---

## Remaining Large Files

Files > 1000 LOC that could be refactored in future phases:

| File | LOC | Notes |
|------|-----|-------|
| dock_container.rs | 1,581 | Complex layout logic - consider splitting |
| gizmo.rs | 1,446 | GPU buffers + interaction - stable |
| console.rs | 1,298 | Rendering heavy - consider splitting |
| panel_sync.rs | 1,252 | Event handling - could extract more |
| list_view.rs | 1,206 | Rendering + events - stable |
| ssao.rs | 1,161 | GPU shader pipeline - stable |
| tab_control.rs | 1,143 | Widget logic - stable |

---

*Last Updated: January 2026*
