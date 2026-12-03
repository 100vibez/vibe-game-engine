# REQ-EDITOR-047: A status bar shows the selection, the number of entities and the camera

| Field | Value |
|---|---|
| ID | REQ-EDITOR-047 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #141; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL show, in a bar at the bottom of its window, what is selected, how many entities the active scene has, and the position of the viewport's camera.

## Rationale

The old interface has this bar. It answers at a glance what the Inspector and the Hierarchy need a pane for, and it is the only place that shows where the camera is.

## Acceptance criteria

1. The bar is at the bottom of the window, under the panes, whichever panes are shown.
2. It says `Selection: none`, `Selection: <name>` for one entity, or `Selection: <n> entities` for several.
3. It says `Entities: <n>` for the active scene, and 0 when no scene is open.
4. It says `Camera: (x, y, z)` with one decimal each, and follows the camera.

## Verification

`req_editor_047_the_status_bar_names_the_selection_and_counts_the_entities` and `req_editor_047_the_status_bar_follows_the_camera` in `crates/vibe-editor/tests/status.rs`. The bar is in the snapshots of the whole window, for example `tests/snapshots/default_layout.png`.

## Notes

The frame time and the frames per second of the old bar are not ported: the egui editor draws a frame only when something changes, so the numbers would say nothing, and they would differ in every snapshot.
