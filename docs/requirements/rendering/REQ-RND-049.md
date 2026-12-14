# REQ-RND-049: A picture of the sky is set by the illuminance it gives without its sun

| Field | Value |
|---|---|
| ID | REQ-RND-049 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #658; `docs/decisions/ADR-0040-light-in-physical-units.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A `Skybox` with a picture and an `illuminance` greater than 0 SHALL be scaled so that, with the texels of its sun cut off, it gives a horizontal surface that illuminance in lux, and the texels of its sun SHALL be cut off in the light that it gives and in the background, so that the scene's directional light is the only sun.

## Rationale

Pictures of the sky are seldom calibrated: their values are relative, about 1, and their sun is a few texels with most of their light. With physical units (REQ-RND-047), the picture of the demo was 40,000 times too dark at EV100 15. The sky was black, and the shadows had no light from the sky (issue #658). Its own sun gave three times the light of the rest of the picture, so a picture scaled by its sun would light the scene with the sun twice, once from the picture and once from the directional light.

## Acceptance criteria

1. With a picture whose sun alone would give 60 times the light of the rest of it, an `illuminance` of 15,000 lux and a sun of 100,000 lux at 60 degrees, the floor in a shadow has the luminance that 15,000 lux give it, within 10 %. The floor in the sun has the luminance of the sun's illuminance on top, within 10 %. So the sky adds 0.11 to 0.28 of the sun's light, the range of REQ-RND-048.
2. Without `illuminance`, a value of 1 in the picture is 1 cd/m² times `intensity`, and the picture's sun is kept.
3. A texel counts as the sun when its luminance is more than 64 times the median of the texels above the horizon. It is cut off to that.
4. The illuminance of the picture is measured once, when it is loaded.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_rnd_049_a_picture_of_the_sky_gives_its_illuminance_without_its_sun` in `crates/vibe-engine/tests/render_features/daylight_picture.rs` |
| 2 | `req_rnd_049_without_an_illuminance_the_values_of_a_picture_are_luminances` in the same file |
| 3 | `a_uniform_sky_gives_pi_times_its_luminance` and `the_sun_of_a_picture_is_cut_off` in `crates/vibe-renderer/src/sky/maps/picture_light.rs` |
| 4 | Review: `measure` is called by `SkyPicture::new` |

## Notes

The picture of the demo (`kloofendal_48d_partly_cloudy_puresky_2k.hdr`) gives 4.8 in its own values, 1.53 of which without its sun. Its median above the horizon is 0.34. Its sun stands at 48 degrees, where the scenes of the demo have their directional light.
