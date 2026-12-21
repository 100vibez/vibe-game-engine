# ADR-0147: A game that starts with a world

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1204) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-SCENE-053](../requirements/scene/REQ-SCENE-053.md), issue #715 |

## Context

REQ-SCENE-053, as the maintainer accepted it, names two new parts of the public API of `vibe-engine`: `Game::world` and `Worlds::initial`. It also settles what startup systems see: the request is waiting, with no entity of the world. That changes a public API (sdlc.md, section 4.3). The requirement leaves open how `Game` keeps its choice and where the failure becomes `InitialSceneError`.

## Options considered

1. **The request in `Worlds` when the game is put together.** `Game::into_app` gives the path to the `Worlds` resource that it makes, which opens it as `Worlds::open` does and keeps the request as `initial`. The request is there from the first startup system on. The engine comes to it in the first frame, as it comes to a request of the first startup system. A failure of that request inserts `InitialSceneError`, where `Worlds` notes the failure, in the phase `Input` and before the systems of the game.
2. **A pre-startup system of the engine.** It calls `Worlds::open`, as `load_initial_scene` loads the initial scene before the startup systems. It meets criterion 2 too. It adds a system to every such game for a value that is already known when the app is put together.
3. **A separate system that watches the request.** Once in a frame, it looks at the initial request and inserts `InitialSceneError` when it failed. It has to run after the world requests and before the systems of the game, and it keeps a mark so that it does not insert the resource again after the game removed it.

## Decision

Option 1, with the failure noted where `Worlds` fails a request.

- `Game` keeps one choice of start: the last of `scene`, `scene_embedded`, `scene_document`, `world`, and `project` with a start scene. `VIBE_START_SCENE` makes it a scene.
- `Worlds::initial(&self) -> Option<WorldRequest>`. The request is the first one of the resource.
- Both places where a request fails go through one function. It also inserts `InitialSceneError` with the same `Arc<SceneError>` when the request is the initial one. The error is logged once, as before.
- The methods that set the start of a game move from `game.rs` to `game/start.rs`, so that `game.rs` stays under the length limit of a file.

## Consequences

- A game that names no world is unchanged: `Worlds::initial()` is `None`, and its first scene loads before the startup systems as before.
- A game that starts with a world has no initial scene. `InitialSceneError` covers both kinds of start, and its documentation says so.
- A game that removes `InitialSceneError` does not get it again: the request fails once.
- A project file still names a scene, not a world. Starting a project on a world is later work.
