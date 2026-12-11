# REQ-RND-036: A program draws a scene into a texture of its own

| Field | Value |
|---|---|
| ID | REQ-RND-036 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #321; REQ-EDITOR-068, Notes; ADR-0018 |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

`vibe-engine` SHALL let a program draw a `SceneDocument` into a texture of that program, on the GPU device of that program, from a camera that is not in the scene, with the picture that a game draws of the same scene.

## Rationale

`Game` draws into a window that it opens itself, and `HeadlessRenderer` on a device and into a texture of its own. A program that has a window already, such as the editor, can show only a texture of its own device. It also looks at the scene from a place that is not in the scene, and the scene changes while it is looked at.

## Acceptance criteria

1. `SceneRenderer` draws on the device, and into the texture, that the caller gives. The picture equals that of `HeadlessRenderer` in every byte, for the same scene, size, configuration and number of pictures, with the camera of the caller at the place of the scene's camera. This holds for a scene with primitives, a child of a turned parent, a model with a texture, a sky, a directional light and a point light; with the default configuration, and with shadows, temporal anti-aliasing, light probes and adapting exposure.
2. When the caller gives no camera, the picture is the one from the active camera of the scene.
3. After the caller gives a changed scene, the next picture is that of the changed scene, as a new renderer draws it: for a moved parent, a changed material, a changed light, a disabled entity, an added entity, fog that is added and removed, and another scene.
4. An entity of which only the transform changed stays the same entity of the world, so that effects that compare a picture with the one before see a motion.
5. A scene that cannot be spawned gives an error, and the scene before is still drawn. What the spawner could not read in a scene that is spawned is returned to the caller.
6. The size of the pictures can be changed. A size of zero is ignored.
7. Pictures, models and the scenes of instances are read from the folder that the caller gives.

## Verification

Tests named `req_rnd_036_*`.

| Criterion | How |
|---|---|
| 1, 2, 3, 5, 6, 7 | `crates/vibe-engine/tests/render_features/scene_renderer.rs`, which makes a device and a texture of its own, as a program does |
| 4 | `crates/vibe-engine/src/render/scene_renderer/tests.rs`, without a GPU |

## Notes

`HeadlessRenderer` draws with a `SceneRenderer`, so the two cannot differ in how they read a world or run a frame.

Every file that a scene names for the first time is read before the picture is drawn, so a large model delays that picture. A model or a picture that changed on the disk is not read again.

A change other than that of a transform spawns the whole scene again. The decision and its cost are in `docs/decisions/ADR-0018-scene-renderer.md`.
