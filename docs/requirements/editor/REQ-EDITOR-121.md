# REQ-EDITOR-121: The Inspector lays out properties in a grid with one row per value

| Field | Value |
|---|---|
| ID | REQ-EDITOR-121 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show each value of a section in a row with its name in a column of the same width in every section and its field in the rest of the row, a vector or a colour in one row.

## Rationale

The fields of each section were placed by a grid of their own, so they started at another place in each section; a long name was cut at 100 points; a colour with four parts went on in a second line and a vector had three bare fields without the names of the axes.

## Acceptance criteria

1. The fields of every section start at one place. The column of names is 40% of the row, from 72 to 160 points, until the user drags its edge; then it has the width the user set in every section, and leaves the fields at least 90 points, including the unit column and its gap.
2. A name that does not fit is cut with an ellipsis, and shown whole in its tooltip.
3. A vector (the transform, a field that the type calls a vector, a list of two to four numbers) is one row of number fields of one width, each with the letter of its axis (X, Y, Z in the axis colours, W) on a strip at its left. Dragging the strip drags the number.
4. A colour is one row: a swatch that opens a picker, then its parts as number fields.
5. Dragging the name of a row whose value is a number drags the number, as a drag on its field: one undo step. A whole number stays whole.
6. Units (REQ-EDITOR-088) start in a fixed column after the number fields. Single numbers leave this column blank if they have no unit or the name already includes it (“EV100”). Unitless vectors, lists and colours keep the full width (REQ-EDITOR-281).
7. A value with fields of its own (the look of a text, the projection of a camera) is a row with its name and then a row for each field, indented.
8. Number fields are inset like text fields; drop-downs have the caret icon; check boxes are drawn in the colours of the theme; an asset field shows the icon of its kind and the name of the file, with the path in its tooltip.
9. No field reaches out of the pane; in a narrow pane the numbers of a vector or a colour take the small type.

## Verification

| Criterion | Test |
|---|---|
| 1, 3, 9 | `req_editor_121_labels_are_one_column_and_vectors_one_row`, `req_editor_121_dragging_the_edge_of_the_names_moves_every_field` in `crates/vibe-editor/tests/inspector/grid.rs` |
| 4, 6 | `req_editor_121_a_colour_is_one_row`; `req_editor_088_the_inspector_shows_the_unit_next_to_the_field` |
| 5 | `req_editor_121_dragging_the_name_drags_the_number` |
| 7 | `req_editor_074_a_field_with_fields_shows_each_of_them`, `req_rnd_039_the_height_of_an_orthographic_camera_is_a_number_field` |
| 2, 8 | Inspection of the snapshot `tests/snapshots/inspector_entity.png` and of screenshots of the editor with the demo project |

## Notes

The design page asks for a column of 114 points. In the default layout the Inspector is 250 to 350 points wide, where 114 points leaves a vector too little room in the narrow case and cuts "Base Color Texture" in the wide one; 40% of the row is 114 points at a row of 285.
