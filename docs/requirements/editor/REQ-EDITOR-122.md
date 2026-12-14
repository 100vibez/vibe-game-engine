# REQ-EDITOR-122: Each component of the Inspector is a section with a header and a menu

| Field | Value |
|---|---|
| ID | REQ-EDITOR-122 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show each component, and the transform, as a section with a header bar that opens and closes it and a menu that resets the component, copies and pastes its values and removes it; a value changed from the default of its type SHALL be marked and SHALL be reset from the menu of its name.

## Rationale

Components were egui's collapsing headers with the name of the type and a Remove button at the end of the values; nothing showed which values differ from the default, and nothing put one back.

## Acceptance criteria

1. The header is a bar over the width of the pane with a caret, the icon of the component in the colour of its kind, and its name in the style of sections. A click opens or closes the section.
2. The menu, from the button at the right of the bar or a right click on it, has Reset (for a component whose type the editor knows: its default), Copy Values, Paste Values (for a component of the same name copied before) and Remove Component. Each is one undo step. The transform's menu has Reset: no move, no turn, a scale of one.
3. A value that differs from the default of the type has a dot in the accent colour at the left of its name; the transform marks a position, rotation or scale that is not the default.
4. The menu of the name of a changed value has Reset to Default, which puts that value back and leaves the others.
5. The fields of each section have ids of their own, so that two components with a field of one name do not clash.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_122_a_click_on_the_header_closes_the_section` in `crates/vibe-editor/tests/inspector/grid.rs` |
| 2 | `req_editor_122_the_menu_of_a_section_resets_copies_pastes_and_removes`; `req_editor_067_*` in `crates/vibe-editor/tests/inspector_components.rs` |
| 4 | `req_editor_122_a_value_is_reset_from_the_menu_of_its_name` |
| 5 | `req_editor_067_the_menu_lists_only_the_components_the_entity_lacks`, which shows every component at once |
| 3 | Inspection of screenshots of the editor with the demo project |

## Notes

The design also asks for Move Up and Move Down. A scene keeps the components of an entity by name, without an order, and the sections are in alphabetical order; an order is a change of the scene format and is left for later. A component has no Enabled flag of its own in a scene, so the header has none either.
