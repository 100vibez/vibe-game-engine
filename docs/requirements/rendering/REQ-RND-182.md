# REQ-RND-182: A reflection probe is as fine as its scene asks and the level of quality allows

| Field | Value |
|---|---|
| ID | REQ-RND-182 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1415; the amendment of `docs/decisions/ADR-0095-reflection-probes.md` of 2027-01-02 |
| Crates | `vibe-renderer`, `vibe-editor`, `vibe-engine` |

## Requirement

A scene SHALL be able to ask for more than 128 texels along a side of its reflection probes, the level of quality SHALL set the most that it gets, and a texel of such a side SHALL be the mean of four samples. No scene and no level SHALL get fewer texels than 128.

## Rationale

A texel of a side of 128 is 0.7 degrees wide on average. A polished thing near the camera shows its room through fewer texels than the picture has pixels, and bars that are narrower than a texel are there whole or not at all: they show as broken steps (#1415). The size was a constant for all scenes and all hardware.

## Acceptance criteria

1. `ReflectionProbe::texels` says how many texels a side shall have, 128 when a file or a program says nothing. In a closed room with upright bars of 3.5 cm on a wall 3 m from the probe, a mirror tells the bars from the gaps by at least 0.7 of their light with 512 texels, and by less than half as much with 128.
2. `RenderConfig::probe_detail` sets the most: 128 at level Low, 256 at Medium, 512 at High, 1,024 at Ultra. It is a setting of a project. At Low a scene that asks for more, and at every level a scene that asks for nothing, is drawn with the same bytes as with 128 texels and one sample.
3. Where a scene gets more than 128 texels at a level above Low, each texel is the mean of four samples: bars of 1 cm, thinner than a texel, differ in the light that a mirror shows of them by less than 0.6 of what they do with one sample.
4. Twice the texels take four times the memory: a probe takes 4.2 MB with 256 texels, 16.8 MB with 512 and 67.1 MB with 1,024, and the drawing 7.4, 29.4 and 117.5 MB once for all probes.

## Verification

| Criterion | Check |
|---|---|
| 1 | `req_rnd_182_a_mirror_shows_bars_that_128_texels_do_not_hold` in `crates/vibe-engine/tests/render_features/reflection_probes/fine.rs`, and `req_rnd_182_a_probe_of_an_older_file_asks_for_128_texels` in `crates/vibe-renderer/src/reflection_probes/mod.rs` |
| 2 | `req_rnd_182_the_level_of_quality_has_the_last_word` and `req_rnd_182_a_scene_that_asks_for_nothing_is_the_same_at_every_level` in `fine.rs`; `req_rnd_182_a_probe_has_what_is_asked_within_the_level` in `crates/vibe-renderer/src/slots.rs`; `req_rnd_182_the_setting_gives_the_level` in `crates/vibe-renderer/src/render_choices/tests.rs` |
| 3 | `req_rnd_182_bars_thinner_than_a_texel_are_equally_bright` in `fine.rs` |
| 4 | `req_rnd_182_four_times_the_texels_take_four_times_the_memory` in `crates/vibe-renderer/src/reflection_probes/mod.rs` |

## Notes

- All probes of a scene share one array of cubes, so all have the most texels that one of them asks for.
- The limits of memory of REQ-RND-062 are those of a probe of 128 texels, which a scene has that asks for nothing.
- Measured on a desktop card of 2019 with a test build, not yet with the release build: one probe, eight lamps that change in every frame, medians of four rounds up and down the sizes (`time_of_a_probe_of_each_size`). A probe is drawn over seven frames, six sides and the filter, while something in its room changes:

  | Texels | A side | The filter | All seven frames |
  | --- | --- | --- | --- |
  | 128 | 0.02 ms | 0.32 ms | 0.45 ms |
  | 256 | 0.04 ms | 0.68 ms | 0.94 ms |
  | 256, four samples | 0.10 to 0.13 ms | 0.68 ms | 1.4 ms |
  | 512, four samples | 0.34 to 0.46 ms | 2.1 ms | 4.5 ms |
  | 1,024, four samples | 1.0 to 1.4 ms | 6.2 ms | 13.8 ms |

  The frame of the filter is the dear one. It is to be spread over more frames.
- A probe that stands costs nothing that was seen to read: with an eye that turns 25° a second at 1920 × 1080 all passes of a plain room take 0.52 to 0.53 ms with 128, 256 and 512 texels. With 1,024 they read 0.45 ms, which is not explained, so that size is not yet measured.
