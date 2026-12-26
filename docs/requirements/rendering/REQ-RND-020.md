# REQ-RND-020: Indirect light reaches only what it can reach

| Field | Value |
|---|---|
| ID | REQ-RND-020 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Comparison with a path tracer (REQ-RND-019), issue #116; `docs/decisions/ADR-0006-light-and-frame.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, the light of the sky SHALL reach a surface only as far as the still objects of the scene leave a way for it, and the light of all sources SHALL reach surfaces again after it was reflected by still objects.

## Rationale

Without it, the sky lights every surface as if it stood in the open. In Intel Sponza, with the sun and an evenly bright sky, the picture is 15 times as bright as that of a path tracer. Light that bounces is missing, so places that no lamp reaches have no light of their own.

## Acceptance criteria

1. The sky does not light a closed room.
2. An open place gets the same light from the sky as without the feature, within 3%.
3. Light that bounces has the colour of what it touched.
4. When a lamp is switched on, the probes know at least 40% of its indirect light after 15 frames. With `SceneBouncedLight::largest_step` at 0, the picture shows it then. By default the picture goes there in small steps, and shows 90% of it within 120 frames ([REQ-RND-105](REQ-RND-105.md), criterion 12).
5. The brightness of the Sponza scene with sun and sky differs from the reference by at most 10%.
6. When nothing changes, the feature takes at most 1 ms of a frame on an Apple M5.
7. It works on every platform that the engine supports, without hardware for ray tracing.

## Verification

Built in #156. Picture tests are in `crates/vibe-engine/tests/render_features/indirect_light.rs`.

| Criterion | Test |
|---|---|
| 1 | `the_sky_does_not_light_a_closed_room` |
| 2 | `an_open_place_gets_the_whole_sky` |
| 3 | `light_bounces_and_takes_the_colour_of_what_it_touches` |
| 4 | `indirect_light_follows_the_lamps`, and `a_panel_that_begins_to_glow_lights_the_scene` in `changes.rs`, with `largest_step` at 0. The default: `req_rnd_105_by_default_light_arrives_within_two_seconds` in `light_over_time.rs` |
| 5 | `vibe-reference -- sponza-full`. Measured on 2026-12-04: 106.7% of the reference |
| 6 | `vibe-benchmark -- sponza`, pass `indirect_light`. Measured on an Apple M5: 0.2 ms, including the time for measuring the pass on its own |
| 7 | By inspection: compute shaders and storage buffers only. The tests run in CI on a software driver |

## Notes

Objects that move receive indirect light. They do not block or reflect it. An object that stays within 2 cm of where it was at rest goes on blocking and reflecting it from there ([amendment of ADR-0138](../../decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md#amendment-of-2026-12-22-an-object-that-hardly-moves-stays)).

The mean difference of the Sponza scene is still 16%. The next technique was compared in `devlog/research/study-rays-and-indirect-light.md`. The limits that REQ-RND-028 proposed for it were withdrawn on 2026-12-05 (pull request #202); the lower limit stays open. The second round of the study (#201) was closed on 2026-12-25 without new limits; its state is in section 9 of the study.

Accepted by the maintainer on 2026-12-12 (#471). Criterion 4 was changed with #1330: until then it spoke of the picture, which has shown the light of the probes in small steps since.
