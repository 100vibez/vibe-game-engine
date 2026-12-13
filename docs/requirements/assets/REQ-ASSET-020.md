# REQ-ASSET-020: The editor and a game find the start scene of a project by one rule

| Field | Value |
|---|---|
| ID | REQ-ASSET-020 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #561; `docs/decisions/ADR-0023-demo-and-game-projects.md`; G1 and G2 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-assets`, `vibe-editor` |

## Requirement

The start scene of a project SHALL be the file `startup.default_scene` of its project file, in its first content folder, for the editor and for a game alike.

## Rationale

The editor opens `startup.default_scene` in the first content folder (`ProjectState::default_scene_path` in `crates/vibe-editor/src/project.rs`). A game that ran the start scene by another rule would run another file, or none, than the one the editor shows.

## Acceptance criteria

1. With the content folders `Levels` and `Content` and `startup.default_scene = "Scenes/Main.vscene"`, the start scene of the project in `R` is `R/Levels/Scenes/Main.vscene`.
2. A project file without `startup.default_scene`, or a project without a content folder, has no start scene.
3. An absolute path in `startup.default_scene` is the start scene as it is.
4. For the same project, the editor's default scene and the start scene of a game are the same file.
5. The editor opens the project of the demo game (`demo/project`) with its start scene as the active scene.

## Verification

Tests named `req_asset_020_*`:

- `crates/vibe-assets/tests/project_open.rs`: criteria 1 to 3.
- `crates/vibe-editor/tests/session/start_scene.rs`: criterion 4 on a project that the editor made, criterion 5 on a copy of `demo/project` in a temporary folder, so that the editor's `.vibe/` is not made in the repository.

## Notes

The paths of assets are against the folder of the project, not against the content folder (REQ-SCENE-011). ADR-0023, question 3, says why the two rules stay as they are.

**As built (issue #561).** The rule is `start_scene_file` in `crates/vibe-assets/src/project/open.rs`, with `ResolvedPaths::content_file`. `ProjectState::default_scene_path` of the editor and `Project::start_scene` call it. `Project::scene_file` names another scene of the project by the same rule.
