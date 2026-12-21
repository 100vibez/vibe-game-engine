# REQ-EDITOR-140: The controls of the viewport float over its picture in two groups that fold when the pane is narrow

| Field | Value |
|---|---|
| ID | REQ-EDITOR-140 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

The Viewport pane SHALL show its picture over the whole pane, with its controls floating over the picture: the tools and the choices of the gizmo in rounded groups at the top left, the choices of the view at the top right, and the messages about the picture at the bottom centre. When the pane is too narrow for both groups side by side, the view's choices SHALL fold into one View menu before anything overlaps.

## Rationale

The viewport had a row of text buttons above its picture (Select, Move, Rotate, Scale, Local, Focus, Grid), drawn as egui's default buttons, and its message about what the picture leaves out sat in its top left corner. The design gives the scene the whole pane and puts the controls over it, as the editors of shipped engines do, in groups of the theme that can be read on any picture.

## Acceptance criteria

1. The picture fills the pane: the rectangle of the picture is that of the pane below its tab strip, and no row of buttons is above it. The play controls are in the top bar (REQ-EDITOR-101).
2. Top left, 8 points from the edges: Select, Move, Rotate and Scale as one segmented group of icons, the active tool filled with `accent.fill`; beside it a group with the space of the gizmo (one button whose icon is the world or the entity), snapping (REQ-EDITOR-141), surface alignment (REQ-EDITOR-279) and Focus (REQ-EDITOR-028).
3. Top right, 8 points from the edges: the view mode (REQ-EDITOR-145), the projection (REQ-EDITOR-144), the camera speed (REQ-EDITOR-142), the Gizmos menu (REQ-EDITOR-158), and toggles of the grid and of the statistics (REQ-EDITOR-146); under them the axis gizmo (REQ-EDITOR-143).
4. The groups are `bg.raised` at 92% with a border of `line.subtle` and corners of 6 points; a button is 26 points square with a 16 point icon, `bg.hover` under the pointer and `bg.active` while pressed; every button has a tooltip with its name and its key, and keeps an accessible name.
5. When the left group, the right group and the margins do not fit in the width of the pane, the right group is replaced by one View button whose menu has the same choices; nothing of the two groups overlaps at any width.
6. Marker clearance uses the actual rectangles of the controls, including the folded View button. A gap can hold a target if it fits with the clearance of REQ-EDITOR-286. A click on a control does not select, and a drag that starts on a control does not move the camera or a gizmo.
7. Messages about the picture (what it leaves out, REQ-EDITOR-070, and the render settings it is drawn with, REQ-EDITOR-095 when it exists) are one pill of `bg.raised` at the bottom centre.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/controls.rs`, named `req_editor_140_*`, find every control by its accessible name, check where it is in the pane, that the right group folds into the View menu in a narrow pane and unfolds in a wide one, that a click on a control keeps the selection, and where the message of the viewport is. The look (criterion 4) is in the snapshots `viewport_move_gizmo` and `default_layout` and is judged by eye on screenshots of the real editor at 1x and 2x.
