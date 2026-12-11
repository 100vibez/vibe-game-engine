# REQ-EDITOR-014: Component values are changed in the Inspector

| Field | Value |
|---|---|
| ID | REQ-EDITOR-014 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #69; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL let the user change the values of the selected entity's components that are a flag, a number, a text or a list of numbers, each drag or typed value as one step that can be undone.

## Rationale

In the old interface component values are shown but cannot be changed; a checkbox in a component section changes on screen and the change is not stored (`docs/editor/user-interface.md`).

## Acceptance criteria

1. A flag (`true` or `false`) is a checkbox; a click turns it over.
2. A number is a field that is dragged or typed into, as for the transform (REQ-EDITOR-013): one drag or one typed number is one undo step. A whole number stays a whole number.
3. A text is a text field; Enter or moving the focus elsewhere applies it as one undo step, Escape leaves it unchanged.
4. A list of numbers is a row of number fields, one per element.
5. Any other value (an object, a list that holds something other than numbers, `null`) is shown as text and cannot be changed.
6. A change replaces that one value of the component; the other values and the other components stay as they are.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/inspector/` and a test of the operation in `crates/vibe-editor/tests/session/inspector.rs`, all named `req_editor_014_*`.

That other values are shown as text and cannot be changed (criterion 5) is checked by `req_editor_014_other_values_are_shown_as_text_that_cannot_be_changed`.

**Not met yet (#490):** criterion 3: a text typed in a component field is lost when a text field above it, such as Name, gets the focus. A number field below it does apply it.

## Notes

Adding and removing components is REQ-EDITOR-067. `RigidBody` and `Collider` have fields of their own (REQ-EDITOR-072).
