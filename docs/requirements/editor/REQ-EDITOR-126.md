# REQ-EDITOR-126: Add Component is a button over the pane with a searchable list

| Field | Value |
|---|---|
| ID | REQ-EDITOR-126 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL end the sections of one entity with an Add Component button over the width of the pane, which opens a list of the components that the entity lacks with a search field, the components of the engine and then those of the game, each with its icon and its name in words.

## Rationale

Add Component was a small menu button with the type names, one long column without search.

## Acceptance criteria

1. The button has the add icon and "Add Component", and is disabled when there is nothing to add.
2. The list opens under the button, or over it at the bottom of the pane, with the focus in its search field.
3. Its items are in two groups, "Engine" and "Game", and only those whose name has every word searched are shown; with none, it says "No component matches".
4. A click on an item adds the component with its default values, as one undo step, and closes the list.

## Verification

| Criterion | Test |
|---|---|
| 2 to 4 | `req_editor_126_add_component_searches_its_list` in `crates/vibe-editor/tests/inspector/grid.rs`; `req_editor_073_*` in `crates/vibe-editor/tests/game_components/offered.rs` |
| 1 | `req_editor_067_*` in `crates/vibe-editor/tests/inspector_components.rs` |
