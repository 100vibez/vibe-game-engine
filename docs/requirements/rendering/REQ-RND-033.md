# REQ-RND-033: The frame is drawn from an active camera

| Field | Value |
|---|---|
| ID | REQ-RND-033 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #51; `collect_camera_data` in `crates/vibe-engine/src/render/extraction.rs`; `camera_update_system` in `vibe-renderer` (removed by #319) |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

The renderer SHALL draw the frame from a camera whose `is_active` is true, and SHALL never draw it from a camera whose `is_active` is false.

## Rationale

`Camera` has the field `is_active` (default `true`), and a scene can set it, but `collect_camera_data` takes the first entity with a `Camera` that its query returns, whatever the value. A scene with a camera for a cut scene that is switched off, next to the camera of the player, may therefore be drawn from the wrong one, and switching cameras by setting `is_active` has no effect. `docs/architecture/scene-format.md` says so: "`is_active` (default `true`) is read but has no effect: the renderer uses the first camera it finds."

The only code that reads `is_active` is `camera_update_system`, which `RenderPlugin` adds. It skips inactive cameras, computes a view-projection matrix and discards it. It has no effect on the frame. `FlyCameraPlugin` orders its system before it, and `fly_camera_system` moves the first entity with a `Camera`, again whatever its `is_active` (see the Notes of REQ-INPUT-007). So three places choose a camera, and only one of them affects what is drawn.

## Acceptance criteria

1. A world with two cameras that look at objects of different colors, where only the second is active, draws the frame from the second camera, whatever order the cameras were spawned in.
2. Setting `is_active` of the drawing camera to false and of the other to true makes the next frame be drawn from the other camera.
3. A world whose cameras are all inactive gives the same frame as a world without a camera.
4. When more than one camera is active, the frame is drawn from one of them, the same one in every frame as long as the set of active cameras does not change, and this is reported once as a warning.
5. `FlyCameraPlugin` moves the camera that the frame is drawn from.
6. No system of the engine computes a camera matrix that nothing uses.

## Verification

| Criterion | How |
|---|---|
| 1 to 4 | Picture tests named `req_rnd_033_*` with the headless renderer in `crates/vibe-engine/tests/render_features/active_camera.rs`, which read the color at the centre of the frame |
| 4 (the warning) | `the_warning_is_due_once_for_each_set_of_active_cameras` in `crates/vibe-engine/src/render/extraction/active_camera.rs` |
| 5 | `req_rnd_033_the_fly_camera_moves_the_active_camera` in `crates/vibe-engine/src/render/camera_controls.rs`, with an inactive camera spawned before the active one |
| 6 | Review: `camera_update_system` is removed, and `RenderPlugin` adds no system |

## Notes

Drawing several cameras into one frame, or into several targets, is not part of this requirement. Neither is an order or priority between active cameras: criterion 4 asks only that the choice is stable and reported.

`HeadlessRenderer::move_camera` moves every camera, so it is not affected.

The camera is chosen by `active_camera` in `crates/vibe-engine/src/render/extraction/active_camera.rs`, which both `collect_camera_data` and `fly_camera_system` call: of the active cameras with a `Transform`, the first in the order of entities. `camera_update_system` was removed rather than made the source of the choice: it ran in the frame's systems, while the renderer reads the world after them and the headless renderer runs no systems at all, so a shared function is the one place both can use. The sentence of `docs/architecture/scene-format.md` quoted above was changed with it. `RenderPlugin`, left with no system, was then removed (#374).
