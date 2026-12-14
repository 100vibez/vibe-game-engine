# REQ-RND-045: A sky without a picture is lit by the sun of the scene

| Field | Value |
|---|---|
| ID | REQ-RND-045 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #658; `docs/decisions/ADR-0040-light-in-physical-units.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A `Skybox` without a picture SHALL be the sky of a clear day lit by the first directional light of the scene, which gives a horizontal surface the part of the light of that sun that a clear sky gives, and the background SHALL show the disc of that sun.

## Rationale

The sky without a picture was a fixed gradient that did not depend on the sun. With the sun of the demo, it gave a horizontal surface 1.6 times the light of the sun, where a clear sky gives about a sixth. Shadows were faint and the whole courtyard was pale (issue #658).

The physical reference is the clear-sky model of the European Solar Radiation Atlas (Rigollier et al. 2000), tabulated in the annex to CIBSE Guide A (2015): with the sun at 60 degrees and a Linke turbidity of 2.5 to 4.5, the diffuse irradiance of the sky on a horizontal surface is 0.10 to 0.25 of the beam irradiance on it (table 8, figure 8). With 1.1 times the luminous efficacy for the light of the sky (section 5.3), that is 0.11 to 0.28 in illuminance.

## Acceptance criteria

1. With a sun at 60 degrees, the luminance of a matt floor in a shadow is 0.11 to 0.28 of the luminance that the sun adds to the floor beside the shadow.
2. In a courtyard of grey walls under a sun of 100,000 lux and a camera of EV100 15, the floor in the sun is 4.6 to 19 times as bright as the floor in the shadow of a wall (at most 0.28 of the sun in the open, at least half of the sky next to a wall), the top of a box is brighter than its side that faces away from the sun, and the floor in the sun is brighter than the sky.
3. The picture of that courtyard is compared with a stored one: at most 1 % of the pixels differ by more than 24 of 255 in a channel.
4. The sky is the same for any illuminance of the sun, multiplied by it.
5. Without a directional light, the sky without a picture gives no light. A sky with a picture is not changed by the sun.

## Verification

Tests in `crates/vibe-engine/tests/render_features/daylight.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_045_the_sky_adds_to_the_sun_what_a_clear_sky_adds` |
| 2, 3 | `req_rnd_045_the_courtyard_is_lit_by_its_sun`; the stored picture is `crates/vibe-engine/tests/render_features/pictures/courtyard.png` |
| 4 | `req_rnd_044_the_exposure_of_the_camera_scales_all_light`: ten times the sun with an exposure 3.32 stops higher gives the same picture |
| 5 | Review of `fs_sky` in `crates/vibe-renderer/src/shaders/sky_maps.wgsl` |

## Notes

The model is that of Hillaire (2020), with the aerosols of a clear day (ADR-0040). The test of criterion 1 measures 0.18.
