# REQ-EDITOR-104: Settings in the top bar opens the settings of the editor

| Field | Value |
|---|---|
| ID | REQ-EDITOR-104 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #664; `docs/editor/design.md`, "Top bar and play controls" |
| Crates | `vibe-editor` |

## Requirement

The top bar SHALL have a Settings button at its right end that opens a menu of the settings of the editor.

## Rationale

Settings sit at the right end of the top bar in the design, where they are looked for. Autosave was found only in the Edit menu.

## Acceptance criteria

1. The button is the gear icon, 26 by 24 points, with the accessible name and tooltip "Settings"; it takes `bg.hover` under the pointer and `bg.active` while its menu is open.
2. A click opens a menu under the button, aligned with its right edge, with the items Project Settings..., Autosave and Autosave Every of the Edit menu, which act as they do there (REQ-EDITOR-096, REQ-EDITOR-052, REQ-EDITOR-065).

## Verification

`req_editor_104_*` in `crates/vibe-editor/tests/top_bar.rs` opens the menu, turns autosave on from it and checks the session, and opens the Project Settings window from it.

## Notes

Project Settings... is the item of the Edit menu (REQ-EDITOR-096), disabled while no project is open.
