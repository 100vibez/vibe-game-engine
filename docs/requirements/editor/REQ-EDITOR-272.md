# REQ-EDITOR-272: Dragging a number changes it at a rate that suits its size and unit

| Field | Value |
|---|---|
| ID | REQ-EDITOR-272 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #996, found in #970 (pull request #994); ADR-0128; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

A drag on a number field of the Inspector, on the letter of its axis or on the name of its row SHALL change a real number by a hundredth of its size per point, with a least size for a number near zero, and an angle, an exposure value and a number with a known range by a fixed amount per point; Shift SHALL make the drag ten times slower and Ctrl (⌘ on macOS) ten times faster.

## Rationale

Every number field dragged by a fixed amount, 0.1 per point for the numbers of a component. Since the light is in physical units (ADR-0040) the values of one pane span ten orders of magnitude: a fog density of 0.01 jumped past every useful value in a point, and a sun of 100 000 lux took 10 000 points to halve. Shipped editors scale the speed with the value, or drag across a declared range (ADR-0128).

## Acceptance criteria

1. A real number changes by a hundredth of its size per point, its size taken at each move of the pointer: dragged 50 points to the right, a fog density of 0.01 becomes about 0.016 and a sun of 100 000 lux about 160 000; 50 points to the left, the sun becomes about 60 000.
2. Below its least size a real number drags as at that size. The least size is the size at the start of the drag, at most 1; for a drag that starts at zero, the size of the default that the component's type gives, at most 1; and else 1. A position at the origin drags by 0.01 m per point, a fog density at zero whose default is 0.01 by 0.0001 per point, and a number that passes zero keeps the speed with which its drag started.
3. A negative number drags by the size of its value: a position of -5 m moves by 0.05 m per point, more away from zero and less towards it.
4. A whole number changes by a hundredth of its size per point and by a quarter at least, and stays whole.
5. A field whose unit is degrees changes by 0.5° per point (the rotation of the transform too), one in radians by as much, and one in EV100 by 0.05 per point. A part of a colour and a restitution, from 0 to 1, change by 0.01 per point.
6. The fields of a vector or of a list of numbers drag by the size of their largest number: Y of a position of (100, 0, 0) changes by 1 m per point. The letter of an axis and the name of a row drag their number as its field does.
7. While Shift alone is held a drag is ten times slower; while Ctrl alone (⌘ on macOS) is held, ten times faster; with both, as with neither.
8. Typing and display precision follow REQ-EDITOR-216 and REQ-EDITOR-281. A drag starts at the stored value regardless of the rounded display.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 4, 5, 7 | `req_editor_272_a_real_number_drags_by_a_share_of_its_size`, `req_editor_272_whole_numbers_angles_and_ranges` and `req_editor_272_modifiers` in `crates/vibe-editor/src/shell/inspector/drag.rs` |
| 1 | `req_editor_272_a_small_value_drags_finely` and `req_editor_272_a_large_value_drags_by_its_size` in `crates/vibe-editor/tests/inspector/drag_speed.rs`, with `egui_kittest` drags |
| 2, 3 | `req_editor_272_zero_and_negative_values` |
| 6, 7 | `req_editor_272_the_fields_of_a_vector_drag_by_the_largest` and `req_editor_272_shift_is_slower_and_ctrl_faster` |
| 4 | `req_editor_121_dragging_the_name_drags_the_number` in `crates/vibe-editor/tests/inspector/grid.rs` |
| 8 | The tests of REQ-EDITOR-013, REQ-EDITOR-216 and REQ-EDITOR-281 |

## Notes

Project Settings has no number field (its settings are choices and switches); the Environment pane of pull request #994 draws its rows with the Inspector's fields and takes the rule with them. The component types declare no ranges (ADR-0128, option 4); a field whose values are small and whose default is zero starts its first drag from zero at 0.01 per point.
