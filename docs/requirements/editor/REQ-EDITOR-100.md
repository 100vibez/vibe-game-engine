# REQ-EDITOR-100: One top bar holds the menus, the play controls, the project, Build and Settings

| Field | Value |
|---|---|
| ID | REQ-EDITOR-100 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #664; `docs/editor/design.md`, "Layout" and "Top bar and play controls" |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL have one top bar of 36 points in `bg.base` that holds, from the left, the editor's mark and the menus, the play controls centred on the window, and, at the right, the name of the open project, Build and Settings.

## Rationale

The menus had a bar of their own and the play controls sat in the Viewport's toolbar among the tools, where they moved with the pane and were hidden with it (issue #664). The play controls are the commands of the whole editor that are used most; in the middle of a bar of their own they are found at once and never move. The name of the project tells which project the window shows.

## Acceptance criteria

1. The top bar is 36 points high, `bg.base`, over the whole width of the window, above the scene tabs.
2. Its left side shows the editor's mark and the menus File, Edit, Entity, Window and Help, each a button of 24 points without a frame that opens its menu.
3. The play controls (REQ-EDITOR-101) are centred on the window: the middle of their group is within one point of the middle of the bar.
4. Its right side shows, from the right, Settings (REQ-EDITOR-104), Build (REQ-EDITOR-103) and the name of the open project, or "No project" when none is open; a name too long for its room is cut with an ellipsis, and the folder of the project shows when the pointer rests on it.
5. The play controls, Build and Settings are inside the bar and do not overlap one another at the window's default size of 1280 by 720 points.

## Verification

`req_editor_100_*` in `crates/vibe-editor/tests/top_bar.rs` checks the height of the bar, the menus, the place of the play controls, the name of the project and the order of the right side. The look is in the snapshots `default_layout` (REQ-EDITOR-002) and `top_bar_play_mode` and is judged by eye with screenshots of the real editor.
