# REQ-RND-024: A scene can have a thousand lamps

| Field | Value |
|---|---|
| ID | REQ-RND-024 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Finding #43, `devlog/research/engine-review-2026-12-02.md`; step 7 of the Renderer Design |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A scene SHALL be able to have at least 1,000 point and spot lights, and the cost of a pixel SHALL depend on the lamps near it and not on all lamps of the scene.

## Rationale

A scene could have 64 point lights and 32 spot lights. More were ignored without a message. Every pixel calculated the distance to every lamp, so 64 lamps cost 1.5 ms at 1920×1080 on an Apple M5 also where none of them was near.

## Acceptance criteria

1. Each of 1,024 lamps lights its place.
2. A place never misses a lamp that reaches it, for perspective and orthographic cameras.
3. Solid and transparent objects use the same lists.
4. 1,024 lamps that reach 6 objects each cost at most 1 ms more than no lamps, at 1920×1080 on an Apple M5.
5. Indirect light takes all lamps into account.

## Verification

| Criterion | Test |
|---|---|
| 1 | `each_of_a_thousand_lamps_lights_its_place` in `crates/vibe-engine/tests/render_features/lighting.rs` |
| 2 | `every_place_finds_the_lamps_that_reach_it` in `crates/vibe-renderer/src/light_clusters.rs` |
| 3 | `req_rnd_024_solid_and_transparent_objects_get_the_light_of_the_same_lamps` in `crates/vibe-engine/tests/render_features/lamps.rs`, and `req_rnd_024_every_shader_of_a_surface_reads_lamps_only_through_the_lists` in `crates/vibe-renderer/src/pbr/surface_shader.rs` |
| 4 | `req_rnd_024_only_the_lamps_differ_and_each_reaches_six_objects` in `tools/benchmark/src/scenes/lamp_budget.rs` checks the fixture. The [primary M5 measurement](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/measurements/2026-12-m5-lamps/README.md) on battery found 0.736 ms more per frame for 1,024 point lights in deferred rendering, comparing medians of six path means. Nine of 300 views exceeded 1 ms. The separate replay under load gave 0.648 ms with much higher variability. This verifies the path average only. The historical 1.1 ms used a different fixture. |
| 5 | `indirect_light_follows_the_lamps` for one lamp. With more than 64, each ray looks at 64 of them by chance: `req_rnd_024_indirect_light_takes_every_one_of_many_lamps_into_account` in `lamps.rs` compares 192 lamps with one that is as bright |

## Notes

Only 24 shadow maps exist, so at most four point lights or 24 spot lights cast shadows.
