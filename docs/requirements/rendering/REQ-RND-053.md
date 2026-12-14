# REQ-RND-053: A scene renderer says when its picture has settled

| Field | Value |
|---|---|
| ID | REQ-RND-053 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #681; ADR-0045 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

`SceneRenderer` SHALL say whether its last picture is the one that it keeps drawing while nothing changes, or whether its effects that go on over several pictures still change it.

## Rationale

The editor draws a picture only when something changed (REQ-EDITOR-005). Light that bounces in probes is measured over up to some hundred pictures, temporal smoothing mixes up to 32, and adapting exposure follows the brightness over seconds. One picture of them is noisy and dark. To draw them, the viewport has to go on drawing until they are done, and to stop then, so that an editor that is left alone does not use the GPU.

## Acceptance criteria

1. Before the first picture the renderer has not settled.
2. With a configuration without such effects, it has settled after one picture.
3. With temporal smoothing, it settles after 32 pictures without a change, and not before.
4. With probes, it has not settled while the probes still measure or a newer scene for their rays is being prepared.
5. With adapting exposure, it settles when the pictures since the last change cover the time that the exposure needs at the slower of its two speeds.
6. A change of the camera, of the scene, of the size or of the configuration makes it unsettled again; a call that changes none of them does not.
7. `SceneRenderer::configure` changes the configuration of the next pictures, and keeps the loaded models and pictures.

## Verification

Tests on a GPU or a software driver, `req_rnd_053_*` in `crates/vibe-engine/src/render/scene_renderer/tests.rs`.

## Notes

The editor's use of it is REQ-EDITOR-095.
