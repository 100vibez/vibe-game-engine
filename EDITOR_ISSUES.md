# Vibe Editor - Issues & Improvements Tracker

This document tracks bugs, UI issues, and improvements needed for the Vibe Editor.

---

## Issue Categories

- **BUG** - Something is broken or not working as expected
- **UI** - Visual/styling issues
- **UX** - User experience improvements
- **FEATURE** - Missing or incomplete features

---

## High Priority

### E-001: Inspector "*No Selection" styling [UI]
**Status:** Fixed
**Description:** The Inspector panel shows "*No Selection" with an unnecessary asterisk and a blue highlight bar that looks like an active selection rather than an empty state.
**Expected:** Should show grayed-out placeholder text like "No Selection" or "Select an entity to inspect"
**Files:** `crates/vibe-editor/src/app.rs` (sync_inspector_panel)

### E-002: Play Mode indicator not visible [BUG]
**Status:** Fixed
**Description:** The "[Edit Mode]" status text that was implemented isn't visible in the toolbar area.
**Expected:** Should display current mode (Edit/Playing/Paused) clearly in the toolbar
**Files:** `crates/vibe-editor/src/app.rs` (toolbar rendering)

### E-003: Asset Browser "+" icon in search box [BUG]
**Status:** Fixed
**Description:** There's a confusing "+" icon appearing in/near the search box. Search boxes shouldn't have plus icons.
**Expected:** Clean search box with placeholder text and optional search icon
**Files:** `crates/vibe-editor/src/panels/asset_browser.rs`

### E-004: Console Panel not visible in layout [FEATURE]
**Status:** Fixed
**Description:** The Console/Log panel was implemented but isn't shown in the default editor layout.
**Expected:** Console should be visible (perhaps as a tab or bottom panel) with View menu toggle
**Files:** `crates/vibe-editor/src/app.rs` (layout), `crates/vibe-editor/src/panels/console.rs`

---

## Medium Priority

### E-005: Asset filter button labels too short [UI]
**Status:** Fixed
**Description:** Filter buttons show "All", "Mesh", "Tex", "Scene", "Other" - "Tex" is unclear.
**Expected:** Use clearer labels or tooltips. Consider icons with tooltips instead.
**Files:** `crates/vibe-editor/src/panels/asset_browser.rs`

### E-006: Asset thumbnails not displaying [BUG]
**Status:** Fixed
**Description:** Asset browser shows colored squares as icons instead of actual texture thumbnails. The thumbnail system was implemented but isn't being used.
**Expected:** Image files should show preview thumbnails
**Files:** `crates/vibe-editor/src/thumbnails.rs`, `crates/vibe-editor/src/app.rs`

### E-007: No viewport tool mode indicator [UX]
**Status:** Fixed
**Description:** No indication of current tool mode (Select/Translate/Rotate/Scale) in viewport or toolbar.
**Expected:** Show active gizmo mode with keyboard shortcut hints (W/E/R)
**Files:** `crates/vibe-editor/src/app.rs`, `crates/vibe-editor/src/viewport/`

### E-008: Hierarchy panel width too narrow [UI]
**Status:** Fixed
**Description:** Hierarchy panel appears narrow, entity names may get truncated without indication.
**Expected:** Show ellipsis for truncated names, tooltip on hover with full name, or horizontal scroll
**Files:** `crates/vibe-editor/src/app.rs` (layout)

---

## Low Priority

### E-009: Toolbar button styling inconsistent [UI]
**Status:** Fixed
**Description:** New/Open/Save buttons have different styling than Play/Pause/Stop buttons.
**Expected:** Consistent button appearance across toolbar, with color accents only for state indication
**Files:** `crates/vibe-editor/src/app.rs` (toolbar)

### E-010: Missing status bar [FEATURE]
**Status:** Fixed
**Description:** No status bar at the bottom of the editor window.
**Expected:** Status bar showing: selection info, cursor/world position, frame time/FPS, scene stats
**Files:** `crates/vibe-editor/src/app.rs`

### E-011: Grid edge rendering artifacts [BUG]
**Status:** Fixed
**Description:** The viewport grid extends slightly beyond the floor plane at edges, creating visual artifacts.
**Expected:** Grid should clip cleanly at defined bounds
**Files:** `crates/vibe-editor/src/viewport/grid.rs`

### E-012: Menu bar styling plain [UI]
**Status:** Fixed
**Description:** File/Edit/View menus look plain and don't match the dark theme well.
**Expected:** Better styling with hover states, consistent with overall dark theme
**Files:** `crates/vibe-ui/src/widgets/menu.rs`, theme integration

---

## Completed

### E-013: HiDPI scale factor not updated when moving between displays [BUG]
**Status:** Fixed
**Description:** When moving the editor window from a non-Retina to Retina display (or vice versa), fonts and UI elements appeared shrunk/wrong size.
**Root Cause:** Missing handler for `WindowEvent::ScaleFactorChanged` event - scale factor was only set once at window creation.
**Fix:** Added `ScaleFactorChanged` event handler to update `self.scale_factor` and trigger resize.
**Files:** `crates/vibe-editor/src/app.rs`

### E-014: Transform gizmo not rendering when entity selected [BUG]
**Status:** Fixed
**Description:** When selecting an entity in the scene, the transform gizmo (translate/rotate/scale handles) was not appearing.
**Root Cause:** `GizmoRenderer` was created but `prepare()` and `render()` methods were never called.
**Fix:** Added gizmo preparation (set mode, transform, visibility) and rendering calls in the viewport render pass.
**Files:** `crates/vibe-editor/src/app.rs`

*Move resolved issues here with resolution notes*

---

## Notes

### Testing Checklist
When fixing editor issues, verify:
- [ ] Visual appearance matches expected behavior
- [ ] No regression in existing functionality
- [ ] Works with both light and dark themes (if applicable)
- [ ] Keyboard navigation still works
- [ ] All tests pass (`cargo test --all`)

### Screenshot Reference
Issues identified from editor screenshot taken December 2025 showing:
- Test scene with colored cubes
- Hierarchy with nested entities (Parent Entity > Child Cube 1, Child Cube 2)
- Asset browser with textures folder expanded

---

*Last Updated: December 2025*
