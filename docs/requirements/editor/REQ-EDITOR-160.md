# REQ-EDITOR-160: The scene tabs are tabs of the theme, on a strip that shows only while a scene is open

| Field | Value |
|---|---|
| ID | REQ-EDITOR-160 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #743; `docs/editor/design.md`, "Layout", item 2 |
| Crates | `vibe-editor` |

## Requirement

The tabs of the open scenes (REQ-EDITOR-036) SHALL be drawn as tabs of the same family as the panes' tabs (REQ-EDITOR-094): the scene's icon and its name on a strip of the base colour, the active scene in the colour of a pane with a line of the accent along its top, each state of a tab visible. The strip SHALL take no space while no scene is open.

## Rationale

The scene tabs were egui's own buttons: the active scene a blue filled button with a separate ×, the other scenes plain text, all divided by separators, and an empty row above the panes when no scene was open. Next to the panes' tabs of the theme they looked like another program. The editors of shipped engines draw the open documents as tabs with a marked active tab, and give their space back when nothing is open.

## Acceptance criteria

1. The strip is 30 points high, `bg.base`, between the top bar and the panes, with no line under it. Its first tab starts in line with the panes below it.
2. A tab is 26 points high, with corners of 6 points at its top: 12 points, the scene icon of 16 points, 6 points, the name in body text, then the place of the close button (REQ-EDITOR-161) and 6 points. Tabs touch; nothing divides them.
3. The active tab is `bg.panel` under a line of `accent` 2 points high along its top that follows its rounded corners; its icon and name are `text.primary`.
4. Another tab has no fill and its icon and name in `text.secondary`; under the pointer it is `bg.hover` with `text.primary`, and `bg.active` while the pointer presses it. Nothing moves or changes size on hover.
5. A tab that has the keyboard's focus has a 2 point ring of `accent`.
6. In play mode the tabs fade as disabled controls do (REQ-EDITOR-036, criterion 5), and the tooltip of a tab and of its close button says "Stop the game to switch or close scenes".
7. While no scene is open the strip is not drawn and the panes start under the top bar; it comes back with the first scene.
8. The look of each state matches the stored snapshot `scene_tab_states`, drawn at 2 pixels per point.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/scene_tab_look.rs`, named `req_editor_160_*`: the strip takes 30 points only while a scene is open (criteria 1 and 7), the first tab is in line with the Hierarchy's tab and 26 points high (criteria 1 and 2), and the snapshot `scene_tab_states` shows, one strip under the other, the strip at rest, the pointer on an unsaved tab, on a close button, pressing a tab, the active scene with unsaved changes, and play mode (criteria 2 to 4, 6 and 8). The tooltip of play mode is checked by `req_editor_162_in_play_mode_the_tooltip_says_why_the_tabs_are_disabled`. The focus ring (criterion 5) is checked by inspection of `crates/vibe-editor/src/shell/scene_tabs/paint.rs`. The whole is judged by eye on screenshots of the real editor with the demo project at 1x and 2x.

## Notes

The design page leaves open that a later step may put the scene tabs into the Viewport's tab strip to save the 30 points.
