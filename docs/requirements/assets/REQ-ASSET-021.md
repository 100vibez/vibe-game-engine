# REQ-ASSET-021: A game started on a project runs its start scene with the project's asset root

| Field | Value |
|---|---|
| ID | REQ-ASSET-021 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #561; `docs/decisions/ADR-0023-demo-and-game-projects.md`; G2 of `devlog/roadmap/demo-game.md`; criterion 6 amended for the title scene of REQ-DEMO-004 (issue #909) |
| Crates | `vibe-engine` |

## Requirement

A game that is started on a project SHALL load the start scene of the project as its initial scene and SHALL read the paths of assets against the folder of the project.

## Rationale

A game was given a scene by its path, and an asset root if it named one (REQ-ASSET-001). The editor writes the paths of models against the folder of the project (REQ-SCENE-011) and reads them there. A game had to repeat both by hand, and a mistake showed only as a missing model.

## Acceptance criteria

1. A game started on a project with a start scene has the entities of that scene in the world when its startup systems run, and has no `InitialSceneError`.
2. The asset root of the game is the folder of the project, as an absolute path.
3. The title of the window is the name of the project, unless the game names another title after it. The project is a resource of the world.
4. A project without a start scene leaves the initial scene of the game as it was: none, or the one that the game gave before.
5. A start scene that does not exist is a failure of the initial scene (`InitialSceneError`), as for `Game::scene` (REQ-SCENE-002).
6. The demo game, started on `demo/project` without a window, has the entities of the start scene of the project (its title scene, REQ-DEMO-004) in its first frame, and the folder of the project as its asset root.

## Verification

Tests named `req_asset_021_*`:

- `crates/vibe-engine/tests/project.rs`: criteria 1 to 5, on projects in the temporary folder, with `Game::into_app` and `App::update`, so no window and no GPU are needed.
- `demo/game/tests/start.rs`: criterion 6.

## Notes

`Game::project` sets these when it is called. A later call of `Game::scene`, `Game::title`, or `Game::resource` with an `AssetRoot` changes what it set, as the last of the calls counts for each of them.

A scene of the project in a pack of scenes is named by its file, which is absolute. Packs for a project are G9 of `devlog/roadmap/demo-game.md`.

**As built (issue #561).** `Game::project` in `crates/vibe-engine/src/game/project.rs`.
