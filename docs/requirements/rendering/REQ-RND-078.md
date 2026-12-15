# REQ-RND-078: The sky is seen through the fog, so the fogged ground meets it without a step

| Field | Value |
|---|---|
| ID | REQ-RND-078 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #995, found in #970 (pull request #994); `docs/decisions/ADR-0128-fog-lit-by-the-sun-and-the-sky.md` |
| Crates | `vibe-renderer` |

## Requirement

The background SHALL be drawn through the fog of the scene as a place at the far plane along each ray would be, with the fog of a height falloff measured along the whole way, so that the fogged ground and the sky meet at the horizon without a step and the fog thins upwards into the sky.

## Rationale

The background pass did not read the fog. On a new scene's floor of 2 km with fog, the far floor took the fog's colour and the sky above it began with its own: a hard white line across the picture at the horizon (issue #995). The fog's height falloff was a factor of the height of the place alone, so even a fogged sky could only be fogged in the direction of the horizon, within a fraction of a pixel.

## Acceptance criteria

1. Seen level from 2 m above a floor of 2 km under a sun at 45 degrees, with exponential fog of density 0.01 and the default height falloff, along the middle column of a picture with 0.074 degrees per row: neighbouring rows within 2 rows of the horizon differ by less than 0.5 % in luminance, and all rows within 20 rows of it by less than 3 %. (Without fog, the floor and the sky differ there by more than 100 %.)
2. The sky just above the horizon differs from the sky without fog by more than 5 %, and the top of the picture, 10 degrees up, less than that.
3. With a height falloff of 0, the fog of a place is that of the distance as before; with one, the way through the fog is the integral of its density along the ray (Wenzel 2006), held at its base value below the base height.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_078_the_fogged_floor_meets_the_sky_without_a_step` in `crates/vibe-engine/tests/render_features/lit_fog.rs` |
| 3 | Inspection of `fog_mean_density` and `fog_amount` in `crates/vibe-renderer/src/shaders/fog.wgsl`; `fog_hides_distant_objects` in `crates/vibe-engine/tests/render_features/lighting.rs` still passes |

## Notes

The sky is fogged over the distance to the far plane: with no height falloff, fog that hides a place at the far plane hides the sky too. The air of the sky (REQ-RND-055) stays behind the fog, as it does for surfaces.
