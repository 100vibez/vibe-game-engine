# REQ-RND-043: Lights and the exposure of the camera have physical units

| Field | Value |
|---|---|
| ID | REQ-RND-043 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #658; `docs/decisions/ADR-0037-light-in-physical-units.md` |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

The renderer SHALL take the light of a directional light as an illuminance in lux, that of a point or spot light as a luminous intensity in candela, the glow of a material and the ambient light as a luminance in cd/m², and the exposure of a camera as an exposure value at ISO 100 (EV100), and SHALL show a luminance L with the exposure `L / (1.2 · 2^EV100)` of Lagarde and de Rousiers (2014).

## Rationale

The fields were "brightness multipliers" without a unit. A person could not choose values from a table of real light, and the sun of the demo, the sky and the exposure did not fit together (issue #658). A sunny day, 100,000 lux, needs an exposure of about EV100 15; a lamp of 1,700 lumens, 140 cd, needs about 7.

## Acceptance criteria

1. A sun of 100,000 lux at an elevation of 60 degrees gives a matt floor of albedo 0.5 the luminance `0.5 · 100,000 · sin 60° / π`, within 10 %, measured with a camera of EV100 15 and the light of the sky taken away.
2. `CameraExposure { ev100 }` on the entity of the active camera multiplies all light of the frame by `1 / (1.2 · 2^ev100)`: the lights, the sky, the ambient light and the glow of materials and of texts.
3. Without `CameraExposure` on the active camera, the factor is 1, and the picture of a scene is the one it was before.
4. The editor draws a scene with the exposure of the scene's active camera.
5. The documentation gives the unit of every field of light and a table of values of real light.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_044_the_sky_adds_to_the_sun_what_a_clear_sky_adds` in `crates/vibe-engine/tests/render_features/daylight.rs` |
| 2 | `req_rnd_043_the_exposure_of_the_camera_scales_all_light` in `crates/vibe-engine/tests/render_features/daylight.rs` |
| 3 | The render tests, whose scenes have no `CameraExposure`, and which pass unchanged except those named in the pull request of issue #658 |
| 4 | Review: the editor's viewport draws through `SceneRenderer`, which reads the exposure from the world like a game (`exposure_of_active_camera` in `crates/vibe-engine/src/render/extraction/active_camera.rs`) |
| 5 | Review of `docs/rendering/light-units.md` |
