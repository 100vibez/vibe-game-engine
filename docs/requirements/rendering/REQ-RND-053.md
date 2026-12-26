# REQ-RND-053: A scene renderer says when its picture has settled

| Field | Value |
|---|---|
| ID | REQ-RND-053 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #681; ADR-0045; issue #791 |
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
8. With probes, a scene without surfaces, shown while the probes still measure the scene before it, has settled within 64 pictures, and stays settled: a scene without surfaces has no probes, so nothing is left to measure.

## Verification

Tests on a GPU or a software driver in `crates/vibe-engine/tests/render_features/settling.rs`:

| Criterion | Test |
|---|---|
| 1, 2, 6 | `req_rnd_053_a_change_makes_the_picture_unsettled` |
| 3, 7 | `req_rnd_053_temporal_smoothing_settles_after_32_pictures` |
| 4 | `req_rnd_053_the_probes_keep_it_unsettled_while_they_measure` |
| 5 | `req_rnd_053_adapting_exposure_settles_after_its_time` |
| 8 | `req_rnd_053_a_scene_without_surfaces_settles_while_the_probes_measured` |

Criterion 7, that the loaded models and pictures stay, is checked by inspection of `SceneRenderer::configure` in `crates/vibe-engine/src/render/scene_renderer/settle.rs`: it changes the configuration of the render state and keeps the world and its stores.

## Notes

The editor's use of it is REQ-EDITOR-095.

Things of half a pixel need about 100 pictures until they are calm, and thinner ones several hundred ([ADR-0186](../../decisions/ADR-0186-thin-things-under-temporal-smoothing.md)). Criterion 3 does not wait for them: a picture that is no longer drawn anew does not flicker.

Criterion 8 came from issue #791: after File > New Scene while the probes of the scene before still measured, the probes kept the rest of that work, and a scene without surfaces has no grid of probes to measure it on, so the picture never settled and an idle editor kept the GPU busy. Measured with the editor drawn offscreen, the demo's courtyard open and File > New Scene right after: more than 3,000 pictures in 60 seconds without settling.
