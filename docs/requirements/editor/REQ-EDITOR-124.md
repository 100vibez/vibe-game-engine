# REQ-EDITOR-124: The Inspector changes several selected entities together

| Field | Value |
|---|---|
| ID | REQ-EDITOR-124 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

With several entities selected, the Inspector SHALL show their Enabled flag, their transform and the components that they all have, a value in which they differ SHALL be shown as mixed, and a value set there SHALL be set on each of them, as one undo step, leaving the values in which they differ as they are.

## Rationale

The eight walls of the demo's courtyard share one material; each had to be changed alone, field by field, because the Inspector showed only "8 entities selected" (#672, closed as part of #666). See ADR-0066.

## Acceptance criteria

1. The header says how many entities are selected and how many components they share. A component that one of them lacks is not shown.
2. Each field shows the value of the first entity. A value in which they differ shows "—": a number, a text, a choice, a part of a vector or a colour, the Enabled box (a bar, neither on nor off).
3. A value typed, dragged or chosen is set on each entity; the other values of each, also those of the same component, stay. A part of a vector or a colour is one value: setting X leaves Y of each.
4. Setting one axis of the position, rotation or scale sets that axis of each, and leaves its other axes.
5. Reset, Paste Values and Remove Component of a section, and Reset to Default of a value, go to each entity.
6. Each change is one undo step for all of them; one drag is one step.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_124_the_shared_components_are_shown_with_mixed_values` in `crates/vibe-editor/tests/inspector/several.rs` |
| 3, 6 | `req_editor_124_a_value_set_goes_to_each_entity_as_one_step`; `req_editor_124_*` in `crates/vibe-editor/src/shell/inspector/patch.rs` and `several.rs` |
| 4 | `req_editor_124_one_axis_of_the_transform_is_set_on_each` |
| 5 | `req_editor_124_enabled_and_remove_go_to_each` |

## Notes

Names and tags are changed one entity at a time, and Add Component adds to one entity. Copy Values copies from one entity.
