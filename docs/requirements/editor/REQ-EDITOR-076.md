# REQ-EDITOR-076: The path of an asset is chosen from the files of the project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-076 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #573; ADR-0027 |
| Crates | `vibe-editor` |

## Requirement

For a field that a described type gives the kind `Asset`, the Inspector SHALL show a list of the files of the content folders of the open project with one of the endings of the field, and store the path of the file chosen against the folder of the project, as a scene names an asset.

## Rationale

A game reads an asset by its path against the folder of the project (REQ-SCENE-011). A path typed by hand is easy to get wrong, and the Inspector showed a path that is `null` as text that cannot be changed.

## Acceptance criteria

1. The list has the files of the content folders, and of their folders, whose ending is one of those of the field, in upper or lower case, sorted. It shows the path that the field has, or `None` for `null`. A `.vmeta` file is never listed.
2. A click on a file stores its path against the folder of the project, with `/` between its parts. A game that spawns the scene reads that path, and reports no problem.
3. Without a project the list is empty.
4. Each choice is one undo step.

## Verification

Tests in `crates/vibe-editor/tests/game_components/assets.rs`, named `req_editor_076_*`, with `egui_kittest`, the field `model` of the type `Door` of the test (endings `glb`) and files made in the test.

## Notes

The files are found when the list is opened, so a file that was added since is listed. The list has no item that sets a path back to `null`. The built-in `Material`, `Skybox` and text components describe their pictures and fonts as assets.
