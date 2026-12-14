# REQ-ASSET-025: A game on a build reads its scenes and assets from the packs of the build

| Field | Value |
|---|---|
| ID | REQ-ASSET-025 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A game started on a project whose folder holds the four packs of a build SHALL read every scene and every asset from those packs, and SHALL find a scene that it names by a path in the folder of the project under that path against the folder.

## Rationale

A build of a project has no content folders: its scenes and assets are in packs (REQ-ASSET-024). A game on a project names its start scene and the next level by absolute paths in the folder of the project (`Project::start_scene`, `Project::scene_file`), and the pack of scenes was looked up by the path as it was given, so a pack would only have worked in the folder where it was built (ADR-0023, "Consequences").

## Acceptance criteria

1. `Project::packs` gives the four files `Scenes.vpack`, `Scenes.vidx`, `Assets.vpack` and `Assets.vidx` in the folder of the project when all four are there, and `None` otherwise.
2. `Game::project` on such a project makes the game read its scenes from the pack of scenes and its assets from the pack of assets; the start scene is in the world after the first update, with the components of the game, and no file of a content folder is needed.
3. A scene that the game changes to by a path in the folder of its asset root is found in the pack by its path against that folder; a scene named by a relative path is found by that path, as before.
4. A project without the packs is read from its files, as before (REQ-ASSET-021).

## Verification

`req_asset_025_a_project_has_packs_only_with_all_four_files` in `crates/vibe-assets/src/project/packs.rs` checks criterion 1. `req_asset_025_a_build_runs_from_its_packs` and `req_asset_025_a_project_without_packs_reads_its_files` in `crates/vibe-engine/tests/project_packs.rs` check criteria 2 to 4 with `Game::into_app` and `App::update`, without a window, on a build whose folder has no content folder. The editor's test of Run (REQ-EDITOR-083) starts a program on a build after the content folders of the project are removed.

## Notes

The rule of criterion 3 is in `Scenes::read`; open worlds keep looking up their packs by the path as it is (ADR-0034).
