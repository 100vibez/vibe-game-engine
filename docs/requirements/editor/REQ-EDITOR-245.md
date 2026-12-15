# REQ-EDITOR-245: The editor's window has a dark title bar

| Field | Value |
|---|---|
| ID | REQ-EDITOR-245 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #852 (second user review); `docs/decisions/ADR-0099-the-theme-of-the-window.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL open its window with a dark title bar and borders, whatever theme the system is set to.

## Rationale

The editor is dark. With macOS in the light mode, its window had a white title bar above the dark interface, because `crates/vibe-editor/src/window/gpu.rs` asked for no theme.

## Acceptance criteria

1. The window is asked for the dark theme, with the editor's first title and size.
2. On macOS in the light mode, the editor's window has a dark title bar.

## Verification

| Criterion | Verification |
|---|---|
| 1 | `req_editor_245_the_window_asks_for_a_dark_title_bar` in `crates/vibe-editor/src/window/gpu.rs` |
| 2 | By hand: a picture of the editor's window with macOS in the light mode |

Criterion 2 needs a real window and a person, so the status is `Implemented`.
