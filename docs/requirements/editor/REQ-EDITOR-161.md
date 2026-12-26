# REQ-EDITOR-161: An unsaved scene's dot becomes the close button on hover, and the middle button closes a tab

| Field | Value |
|---|---|
| ID | REQ-EDITOR-161 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #743; `docs/editor/design.md`, "Layout", item 2 |
| Crates | `vibe-editor` |

## Requirement

Each scene tab SHALL have a close button at its right end, shown on the active tab and on a tab under the pointer; a scene that would lose changes SHALL show a dot in its place, which becomes the close button while the pointer is on the tab. A click with the middle button anywhere on a tab SHALL close its scene. Closing keeps the rules of REQ-EDITOR-039.

## Rationale

The old tabs showed a × beside every tab and a dot after the name of an unsaved scene, two marks side by side. The design puts the dot in the place of the close button, so a tab says either "can be closed" or "has changes", and the close button appears where the pointer is. Closing with the middle button is what users of tabbed programs expect.

## Acceptance criteria

1. The close button is an 18 point square, 6 points from the right end of the tab, with the close icon of 14 points in `text.secondary`; under the pointer the square is `bg.active` and the icon `text.primary`, and a step lighter while pressed. With the keyboard's focus it has a ring of `accent`.
2. The active tab shows its close button, unless its scene would lose changes; another tab shows it only while the pointer is on the tab.
3. A scene that would lose changes (REQ-EDITOR-036, criterion 4) shows a dot of 7 points in the place of the close button, in the colour of the tab's name; while the pointer is on the tab, the close button replaces the dot.
4. The close button is there and can be clicked on every tab, also where it is not drawn; its accessible name is "Close \<scene>". Its tooltip is "Close Scene", with the shortcut of File > Close Scene on the active tab.
5. A click of the middle button on a tab or on its close button closes the scene, without making it active, and asks about unsaved changes as REQ-EDITOR-039 does.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/scene_tab_look.rs`, named `req_editor_161_*`: every tab has its close button at its right end and a click on it closes the scene (criterion 4), and the middle button closes a tab at once, or asks about unsaved changes, without activating it (criterion 5). The states of criteria 1 to 3 are in the snapshot `scene_tab_states` (REQ-EDITOR-160). The question about unsaved changes is checked by the tests of REQ-EDITOR-039 in `crates/vibe-editor/tests/scene_tabs.rs`.
