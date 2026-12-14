# REQ-EDITOR-098: File > New Empty Scene makes a scene without entities

| Field | Value |
|---|---|
| ID | REQ-EDITOR-098 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #682 |
| Crates | `vibe-editor` |

## Requirement

The File menu SHALL offer New Empty Scene, which makes a new untitled scene without entities and makes it the active one.

## Rationale

A new scene starts with a sun, a sky and a camera (REQ-EDITOR-097). A user who builds a scene of their own lighting, such as an interior or a 2D scene, would otherwise delete them first.

## Acceptance criteria

1. File has New Empty Scene, after New Scene. It makes a new untitled scene with no entity, in a new tab, and makes it active.
2. It is disabled in play mode, as New Scene is (REQ-EDITOR-036).
3. The scene is not asked about when it is closed unchanged (REQ-EDITOR-034).

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_098_the_file_menu_offers_an_empty_scene` in `crates/vibe-editor/tests/new_scene.rs`; the snapshot `crates/vibe-editor/tests/snapshots/file_menu.png` of `req_editor_040_the_file_menu_matches_the_snapshot` |
| 2 | Review: `Action::NewEmptyScene` is enabled by the rule of `Action::NewScene` in `crates/vibe-editor/src/shell/actions.rs` |
| 3 | `req_editor_034_unsaved_scenes_leave_out_blank_untitled_scenes` in `crates/vibe-editor/tests/session/projects.rs`, with the empty scene of `EditorSession::new_scene` |
