# Vibe Game Engine - Technical Debt Tracker

This document tracks technical debt and refactoring priorities.

---

## Summary

| Category | Count | Severity |
|----------|-------|----------|
| Files >1000 LOC | 9 | CRITICAL |
| Files 500-1000 LOC | 8 | HIGH |
| Functions >100 LOC | 8 | HIGH |
| Unwrap() calls (non-test) | 68 | MEDIUM |
| Missing public docs | 6+ | LOW |

---

## Critical Files (>1000 LOC)

| File | Lines | Primary Issue |
|------|-------|---------------|
| `crates/vibe-editor/src/app.rs` | 2,743 | God object - handles everything |
| `crates/vibe-editor/src/panels/asset_browser.rs` | 2,285 | Mega widget - too many responsibilities |
| `crates/vibe-editor/src/gizmo.rs` | 1,445 | Geometry + interaction + rendering mixed |
| `crates/vibe-editor/src/commands/types.rs` | 1,353 | All command types in one file |
| `crates/vibe-ui/src/widgets/menu.rs` | 1,346 | Complex widget, missing docs |
| `crates/vibe-editor/src/panels/console.rs` | 1,277 | Large widget implementation |
| `crates/vibe-ui/src/widgets/list_view.rs` | 1,207 | Complex scrolling logic |
| `crates/vibe-ui/src/widgets/tab_control.rs` | 1,116 | Missing documentation |
| `crates/vibe-editor/src/thumbnails.rs` | 1,006 | Tests bloat file size |

---

## Refactoring Plan

### Phase 1: app.rs Decomposition (Priority: CRITICAL)

**Current state:** 2,743 lines handling:
- Window/event loop management
- UI building and layout
- 3D viewport rendering
- Event handling for all panels
- State synchronization

**Target structure:**
```
crates/vibe-editor/src/
├── app.rs              (~400 lines) - Core loop, orchestration
├── app/
│   ├── mod.rs
│   ├── ui_builder.rs   (~300 lines) - UI construction
│   ├── event_handler.rs (~400 lines) - Event dispatching
│   ├── renderer.rs     (~300 lines) - 3D rendering
│   └── panel_sync.rs   (~200 lines) - Panel synchronization
```

**Key extractions:**
1. `render()` (294 lines) → `renderer.rs`
2. `window_event()` (207 lines) → `event_handler.rs`
3. `sync_inspector_panel()` (152 lines) → `panel_sync.rs`
4. `handle_property_events()` (119 lines) → `event_handler.rs`
5. UI building code → `ui_builder.rs`

### Phase 2: Test Organization (Priority: HIGH)

**Current:** All 321+ tests inline with `#[cfg(test)]`

**Rust best practices:**
- **Unit tests**: Keep inline in source files (test private functions)
- **Integration tests**: Move to `tests/` directory
- **Doc tests**: Keep in documentation

**New structure:**
```
crates/vibe-editor/
├── src/
│   └── ... (unit tests stay inline, but minimal)
└── tests/
    ├── app_integration.rs
    ├── asset_browser_tests.rs
    ├── gizmo_tests.rs
    └── thumbnails_tests.rs

crates/vibe-ui/
├── src/
│   └── ...
└── tests/
    ├── widget_tests.rs
    ├── menu_tests.rs
    └── layout_tests.rs
```

**Benefits:**
- Source files shrink 20-30%
- Clear separation of concerns
- Easier to find and run integration tests
- `cargo test --test <name>` for specific test files

### Phase 3: Widget Refactoring (Priority: MEDIUM)

**asset_browser.rs (2,285 lines):**
```
panels/
├── asset_browser/
│   ├── mod.rs          (~200 lines) - Public API
│   ├── browser.rs      (~400 lines) - Main widget
│   ├── scanner.rs      (~200 lines) - File system scanning
│   ├── filter.rs       (~150 lines) - Search/filter logic
│   ├── tree_view.rs    (~300 lines) - Tree rendering
│   ├── flat_view.rs    (~250 lines) - Flat list rendering
│   └── events.rs       (~100 lines) - Event types
```

### Phase 4: Command Types Split (Priority: MEDIUM)

**commands/types.rs (1,353 lines):**
```
commands/
├── mod.rs
├── history.rs
├── transform.rs    - TransformChangeCommand
├── entity.rs       - Create/Delete/Rename entity commands
├── component.rs    - Add/Remove component commands
├── asset.rs        - Asset-related commands
└── clipboard.rs    - Copy/Paste commands
```

### Phase 5: Error Handling (Priority: MEDIUM)

**Replace unwrap() with proper handling:**

1. **theme.rs (30 unwraps)** - Use const colors:
```rust
// Before
background: Color::from_hex("#1e1e1e").unwrap(),

// After
const BACKGROUND: Color = Color::from_rgb(0x1e, 0x1e, 0x1e);
```

2. **General pattern:**
```rust
// Before
let value = something.unwrap();

// After (for fallible operations)
let value = something.expect("context: why this should never fail");
// Or
let value = something?;  // propagate error
// Or
let value = something.unwrap_or_default();
```

### Phase 6: Documentation (Priority: LOW)

**Missing docs on public items:**
- `crates/vibe-ui/src/widgets/menu.rs`: MenuItemKind, MenuItem, MenuEvent
- `crates/vibe-ui/src/widgets/tab_control.rs`: Tab, TabChangedEvent, TabClosedEvent

**Add module-level documentation:**
- `crates/vibe-editor/src/app.rs` - Architecture overview
- `crates/vibe-ui/src/widgets/mod.rs` - Widget trait explanation

---

## Code Style Guidelines

### Function Length
- **Target:** < 50 lines per function
- **Maximum:** 100 lines (requires justification)
- **Action:** Extract helper functions, use early returns

### Nesting Depth
- **Target:** ≤ 4 levels
- **Action:** Use early returns, extract to helper functions
```rust
// Before (6 levels)
if condition {
    if another {
        for item in items {
            if check {
                match value {
                    Some(v) => { /* depth 6 */ }
                }
            }
        }
    }
}

// After (3 levels)
if !condition || !another {
    return;
}
for item in items {
    let Some(v) = check_and_get(item) else { continue };
    process(v);
}
```

### Match Statement Organization
- Keep match arms short (< 5 lines)
- Extract complex logic to helper functions
- Group related patterns

### Clone Reduction
- Prefer references where possible
- Use `Cow<str>` for strings that may or may not need cloning
- Transfer ownership instead of clone + use

---

## Progress Tracking

### Phase 1: app.rs Decomposition
- [ ] Create `crates/vibe-editor/src/app/` module structure
- [ ] Extract renderer.rs
- [ ] Extract event_handler.rs
- [ ] Extract ui_builder.rs
- [ ] Extract panel_sync.rs
- [ ] Update app.rs to use new modules
- [ ] Verify all tests pass

### Phase 2: Test Organization
- [ ] Create `crates/vibe-editor/tests/` directory
- [ ] Migrate integration tests from thumbnails.rs
- [ ] Migrate integration tests from asset_browser.rs
- [ ] Create `crates/vibe-ui/tests/` directory
- [ ] Migrate widget integration tests
- [ ] Update CI to run integration tests

### Phase 3: Widget Refactoring
- [ ] Split asset_browser.rs into submodules
- [ ] Split console.rs if needed
- [ ] Review and simplify menu.rs

### Phase 4: Command Types Split
- [ ] Create command submodules
- [ ] Move TransformChangeCommand
- [ ] Move entity commands
- [ ] Move component commands
- [ ] Move asset commands

### Phase 5: Error Handling
- [ ] Fix theme.rs unwraps (use const colors)
- [ ] Audit app.rs unwraps
- [ ] Audit commands/types.rs unwraps
- [ ] Add .expect() messages where unwrap is intentional

### Phase 6: Documentation
- [ ] Document menu.rs public items
- [ ] Document tab_control.rs public items
- [ ] Add architecture docs to app.rs
- [ ] Add widget trait docs

---

## Metrics

Track these metrics over time:

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | 2,743 | < 600 |
| Files > 1000 LOC | 9 | 0 |
| Files > 500 LOC | 17 | < 5 |
| Unwrap() (non-test) | 68 | < 20 |
| Avg function length | ~45 | < 30 |
| Test coverage | ? | > 80% |

---

*Last Updated: December 2025*
