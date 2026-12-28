# REQ-RND-151: Exponential fog leaves a chosen distance from the camera clear

| Field | Value |
|---|---|
| ID | REQ-RND-151 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1658, found in the first drive of the mountain road (#1589) |
| Crates | `vibe-renderer`, `vibe-scene`, `vibe-editor` |

## Requirement

The fog of a scene SHALL have a clear distance for its two exponential modes: what is nearer to the camera than that distance keeps its light as it is, and the way through the fog of what is farther is counted from there. With the default of 0 the fog begins at the camera, as before.

## Rationale

Exponential fog began at the camera. A scene could not say "the air is clear for the first 80 m and hazes from there": a density that hazes far hills also greyed the car, the road around it and the first trees a little. The design of the first drive of the mountain road asks for a haze of `1 - exp(-(distance - 80) / 1650)`, and the example had to choose its density by eye (issue #1658). Linear fog has had a start distance from the beginning.

## Acceptance criteria

1. A wall that fills the view 20 m from the camera, with a lamp between them, in exponential fog of density 0.05 with a clear distance of 40 m: every pixel of the picture before tone mapping equals that of the same scene without fog, exactly. This holds in both exponential modes, for unlit fog, for lit fog, and for lit fog with its lamps and shadows drawn in the air. (With a clear distance of 0 the same fog changes the wall by more than 0.05.)
2. The same wall 60 m away: the middle of the picture is the wall seen through the fog of 20 m, within 1 %, in both exponential modes.
3. With a height falloff of 0.1 /m and the camera 5 m above the base height, looking level: the middle of the picture is the wall seen through 20 m of fog as thick as it is at that height, within 1 %.
4. Linear fog draws the same picture, exactly, whatever the clear distance.
5. The mirror image of a glowing wall in still level water, read where the water is 15.5 m from the camera and the way on to the wall is 20.7 m, with a clear distance of 25 m: the image is that of the wall seen through the fog of the 11.2 m beyond the clear distance, within 3 %. The distance counts once along the whole way of the light.
6. With the default clear distance, every picture is the same as before.
7. A scene file names the distance as `clear_distance`, in metres, and the editor shows it with the density for the exponential modes.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_151_what_is_nearer_than_the_clear_distance_keeps_its_light` in `crates/vibe-engine/tests/render_features/clear_air.rs` |
| 2 | `req_rnd_151_beyond_the_clear_distance_the_fog_counts_from_there` |
| 3 | `req_rnd_151_the_clear_distance_holds_in_fog_that_thins_with_height` |
| 4 | `req_rnd_151_linear_fog_ignores_the_clear_distance` |
| 5 | `req_rnd_151_a_mirror_image_in_level_water_counts_the_whole_way` |
| 6 | `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 7 | `the_clear_distance_reaches_the_shader_in_the_exponential_modes_only` in `crates/vibe-renderer/src/fog/tests.rs`; inspection of the fog's entry in `crates/vibe-scene/src/registry/described.rs` and of its rows in `crates/vibe-editor/src/shell/inspector/environment/parts.rs` |

## Notes

The distance is measured along the ray of the camera, so the clear air is a ball around the camera and moves with it. It is the same at every level of hardware: the fog has no levels. A negative distance is read as 0.
