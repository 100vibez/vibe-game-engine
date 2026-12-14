# REQ-EDITOR-043: Keys choose the tool and move the camera in the viewport

| Field | Value |
|---|---|
| ID | REQ-EDITOR-043 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #47; issue #73; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

While the pointer is over the viewport, the keys Q, W, E and R SHALL choose the Select, Move, Rotate and Scale tool, F SHALL move the camera to the selection, and Home SHALL put the camera back where it starts.

## Rationale

These are the keys of the old interface, documented in `docs/editor/keyboard-shortcuts.md`. They are single letters, so they work only over the viewport and never while text is typed.

## Acceptance criteria

1. With the pointer over the viewport, Q, W, E and R choose the Select, Move, Rotate and Scale tool; the controls of the viewport show the tool chosen (REQ-EDITOR-025). While the right button flies the camera (REQ-EDITOR-142), Q, W and E move it and choose no tool.
2. With the pointer over another pane the keys do nothing.
3. F does what the Focus button does (REQ-EDITOR-028). Home resets the camera to its position and target at start.
4. The keys do nothing while a text field has the keyboard or a dialog is open.
5. A letter pressed with Ctrl is not a tool key: Ctrl+W is Close Scene.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/menus.rs`, named `req_editor_043_*`.

`req_editor_043_the_keys_do_nothing_while_typing_or_in_a_dialog` checks criterion 4.

## Notes

With nothing selected F does nothing; the old interface moves the camera to the origin.
