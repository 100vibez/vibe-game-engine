# REQ-EDITOR-117: The Hierarchy says what to do when it has no rows

| Field | Value |
|---|---|
| ID | REQ-EDITOR-117 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

When the Hierarchy has no rows it SHALL say why and what to do next.

## Rationale

An empty pane taught nothing (design page, "An empty pane teaches" and "Empty states").

## Acceptance criteria

1. With no scene open: an icon, "No scene is open", and "Open a scene from Assets, or create one with File > New Scene".
2. With an empty scene: an icon, "This scene is empty", and "Add an entity with + or drop a model from Assets"; the search and the Add button stay, and a right click opens the menu of the space under the rows.
3. With a search that matches nothing: REQ-EDITOR-112, criterion 4.
4. Each is an icon of 28 points in a circle of `bg.raised`, the title in the Heading style and the hint in `text.secondary`, centred.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/header.rs`, named `req_editor_117_*`, and `req_editor_006_without_a_scene_the_pane_says_so`. Criterion 4 by the screenshots of the pull request.
