# REQ-EDITOR-271: The Environment pane adds a sky, a sun, ambient light, fog or an exposure that the scene lacks

| Field | Value |
|---|---|
| ID | REQ-EDITOR-271 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #970 (found in #922); ADR-0127 |
| Crates | `vibe-editor` |

## Requirement

For each part of the environment that the active scene lacks, the Environment pane SHALL say what the scene does without it and SHALL offer an action that adds it in the place where the game reads it, as one undo step.

## Rationale

The ambient light and the fog are settings of the scene, not components, so the Inspector's Add Component does not offer them, and a scene without them could not get them in the editor. A missing sky or sun leaves a black or flat picture without saying why.

## Acceptance criteria

1. A scene without fog shows "Add Fog"; it adds `FogSettings` that is on, with an exponential falloff of 0.01 per metre and the engine's defaults for the rest, as one undo step, and Undo takes it away again. "Add Bloom" does the same for `SceneBloom`, with the default strength and width, and "Add Color Grading" for `SceneGrade` and "Add Film Grain and Vignette" for `SceneFilm`, with values that change nothing, and "Add Bounced Light" for `SceneBouncedLight`, with the default step, and "Add Smoothing" for `SceneSmoothing`, which keeps thin things.
2. A setting (ambient light, fog, bloom, color grading, film, bounced light or smoothing) is added to the entity that carries another setting of the scene; when none does, to a new entity at the root named "Environment".
3. A scene without a sun shows "Add Sun", which adds "Sun", the directional light of File > New Scene; a scene without a sky shows "Add Sky", which adds "Sky", a `Skybox` without a picture. Each goes beside the other when that one has a parent.
4. An active camera without `CameraExposure` shows "Add Exposure", which adds the exposure of a sunny day to it; a scene without an active camera says that the exposure belongs to the active camera, with no button.
5. Add Component of the Inspector does not offer `AmbientLight`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` or `SceneSmoothing`.

## Verification

| Criterion | Verification |
|---|---|
| 1 to 5 | `req_editor_271_*` in `crates/vibe-editor/tests/environment.rs`; for bloom `req_rnd_097_*` in `crates/vibe-editor/tests/environment/bloom.rs`, for color grading `req_rnd_098_*` in `grade.rs` beside it |
