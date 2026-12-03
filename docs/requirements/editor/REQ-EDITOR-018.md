# REQ-EDITOR-018: Assets are selected with a click and scenes opened with a double click

| Field | Value |
|---|---|
| ID | REQ-EDITOR-018 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #70; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

A click on a file in the grid of the Assets pane SHALL make it the selected asset and clear the entity selection, and a double click on a scene file SHALL open that scene.

## Rationale

The Inspector shows the selected asset, so the editor has one selection: an asset or entities, not both. In the old interface the rule is kept by the window code around the panel rather than by the editor's state, and any second click on the same file counts as a double click, however long after the first (issue #47).

## Acceptance criteria

1. A click on a file makes its full path the session's selected asset, clears the entity selection of the active scene, and shows the tile selected.
2. Selecting entities clears the selected asset (REQ-EDITOR-001); selecting an asset through the session clears the selected entities.
3. A click on the empty space of the grid leaves no asset selected. A click on a folder changes no selection.
4. A double click on a scene file opens the scene, or makes it the active one if it is open already.
5. A double click on a file that is neither a scene nor a folder opens nothing, and leaves it selected.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets.rs` and `req_editor_018_selecting_an_asset_clears_the_entity_selection` in `crates/vibe-editor/tests/session.rs`, all named `req_editor_018_*`. A double click is two clicks within egui's double-click time.

## Notes

Dragging a file into the Viewport to open a scene or to add a model as an entity is not part of this pane; it is ported with the Viewport by issue #72. Every `.json` file counts as a scene, as in the old interface; opening one that is not a scene reports the error in the Console.
