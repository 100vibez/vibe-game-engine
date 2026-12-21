# REQ-EDITOR-158: The Gizmos menu shows or hides each group of markers and sets their size

| Field | Value |
|---|---|
| ID | REQ-EDITOR-158 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #850 (second user review of the editor) |
| Crates | `vibe-editor` |

## Requirement

The controls of the viewport SHALL have a Gizmos menu that shows or hides the markers of each group of entities (lights, cameras, audio, triggers, probes, other) and sets the size of their icons, and the editor SHALL keep these choices in its preferences.

## Rationale

There was no way to switch a kind of marker off: a user placing lights could not clear the cameras and triggers away, nor make the icons larger on a large screen. The editors of shipped engines have such a menu in the toolbar of the viewport.

## Acceptance criteria

1. The right group of the controls (REQ-EDITOR-140) has, before the grid and the statistics, a button with the markers' icon and a small caret, named "Gizmos", 32 points wide; it opens the menu. Its icon is `text.secondary` when every group is hidden.
2. The menu has the heading "Markers" and a row for each group in the order Lights, Cameras, Audio, Triggers, Probes, Other: a check box of the theme, the icon of the group's kind in the kind's colour (a light bulb, a video camera, a speaker, a door, a sphere, the crosshair) and the group's name, which turns the box over too. Under a line, the heading "Icon size" and the choices Small, Medium and Large.
3. Lights are the lights and the sky, Cameras the cameras, Audio the sources and listeners of sound, Triggers the sensors (also of a kind that a game names), Probes the reflection probes, and Other every other entity with a marker (REQ-EDITOR-149).
4. A hidden group contributes no disc, stack member or list entry (REQ-EDITOR-286). Its markers cannot be hit.
5. Small is three quarters of the medium size (REQ-EDITOR-157), and Large four thirds.
6. A choice is written to the preferences file at once and is read back by the next session. A file without the choices gives every group shown at medium size.
7. When the pane is narrow and the right group is folded into the View menu (REQ-EDITOR-140, criterion 5), the View menu holds the same choices.
8. The right group of the controls stays in one row in the default layout of a window 1280 points wide, with the view mode Overdraw.

## Verification

Unit tests `req_editor_158_*` in `crates/vibe-editor/src/preferences/markers.rs` (criterion 6, the defaults and the file) and in `crates/vibe-editor/src/shell/viewport/markers/rule.rs` (criterion 3). Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/markers.rs`: `req_editor_158_the_gizmos_menu_hides_a_group_and_the_choice_is_kept` (criteria 4 to 6) and `req_editor_158_the_gizmos_menu_is_in_the_view_menu_of_a_narrow_pane` (criterion 7); criterion 8 by `req_editor_145_the_view_mode_is_chosen_in_its_menu` in `crates/vibe-editor/tests/viewport_tools/controls.rs`. Criteria 1 and 2: the snapshot `tests/snapshots/viewport_gizmos_menu.png` of `req_editor_158_the_gizmos_menu_matches_the_snapshot`, checked by eye.
