# REQ-RND-057: Seen from afar, the highlight of a normal map keeps its brightness and does not sparkle

| Field | Value |
|---|---|
| ID | REQ-RND-057 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #759; `devlog/research/study-normal-spread.md`; `docs/decisions/ADR-0098-highlights-of-normal-maps-as-commercial-renderers-do.md` |
| Crates | `vibe-assets`, `vibe-renderer`, `vibe-engine` |

## Requirement

Where a pixel covers more than one texel of a normal map, the highlight of the lamps SHALL be widened by how much the directions of the map differ inside the pixel, so that the surface is about as bright as it would be with all its directions, and does not sparkle. Where a texel covers a pixel or more, the highlight SHALL stay as it is.

## Rationale

A pixel far away reads a small size of the normal map and gets one direction: the mean of the directions under it. The highlight is then as narrow as that of one flat texel. Directions that differ make a wide highlight, and one narrow direction cannot. On the panels of the study a surface with roughness 0.1 was up to 1.67 times as bright as it should be, its brightest pixel up to 56 times, and it flickered up to 5.3 times as much as the reference when the camera moved by a pixel.

## Acceptance criteria

Measured with `vibe-reference -- highlights` on the engine, against the reference of the tool. The panels: roughness 0.1 with slope 0.05, 0.1 with slope 0.2, 0.2 with slope 0.1 and 0.3 with slope 0.2, each at 1, 2, 4, 8 and 16 texels per pixel: 20 panels. "Today" is the engine before this requirement. These are the limits of the study, accepted with #772 before anything was measured.

1. The brightness of each panel is 0.90 to 1.10 of the reference.
2. The brightest pixel of each panel is at most 1.5 times that of the reference.
3. FLIP against the reference is at most half of today's at 4, 8 and 16 texels, and at most 0.01 above today's at 1 and 2.
4. The flicker of each panel is at most 1.25 times that of the reference.
5. Close by, at 0.25 texels per pixel, FLIP against today's picture is at most 0.01 on each of the four surfaces.
6. The base scene of Sponza at 1920 × 1080 on an RTX 2080 Super takes at most 0.1 ms longer for a frame than today.
7. A flat surface without a normal map gives the same picture as today, bit for bit.
8. Deferred and forward drawing give the same roughness, within one step of 8 bits.
9. REQ-RND-025 stays met.

## Verification

- Criteria 1 to 5: `cargo run --release -p vibe-reference -- highlights limits` on the RTX 2080 Super. It draws each panel with a roughness texture, which gets the spread, and with the roughness of the material as today. Results in the last section of `devlog/research/study-normal-spread.md`. On 2026-12-15: A missed on 2 panels, B on 1, C on 13, D on 2, E on none.
- Criterion 6: `vibe-benchmark sponza`, against the commit before, five runs of each in turn after one that does not count. On 2026-12-15 on the RTX 2080 Super: median 5.58 ms before and 5.43 ms after. Met.
- Criterion 7: `req_rnd_057_curvature_leaves_a_flat_surface_as_it_is` in `crates/vibe-engine/tests/render_features/highlights.rs`, with deferred and forward drawing; and `scripts/same_pictures.sh`, in which only pictures with a normal map and a roughness texture change. On 2026-12-15, 29 of the 32 pictures were equal byte for byte; Sponza and the two `materials` scenes changed. Met.
- Criterion 8: `req_rnd_057_deferred_and_forward_widen_alike` in the same file. Met.
- Criterion 9: `vibe-reference -- textures` and `vibe-benchmark sponza --first-start`. On 2026-12-15: the textures of Sponza take 1,678 MB, as before; roughness 43.34 dB on average and 39.36 dB at worst; both pictures within 1% and FLIP 0.02. The first start on this machine took 76.9 s and 75.6 s for the textures before, and 82.0 s and 71.5 s after: within what varies from run to run. Criterion 8 of REQ-RND-025 is set on an Apple M5, which is not measured here.
- The spread itself: the tests of `crates/vibe-assets/src/gpu_texture/spread/tests.rs` and the tests marked REQ-RND-057 in `crates/vibe-assets/src/gpu_texture/importer/tests.rs`.

## Notes

The way that is built is that of the large commercial renderers (ADR-0098): the spread of the normal map is added to the roughness texture as it is built, and the curvature of the geometry widens the highlight from one pixel to the next where the material turns that on (`curvature_widens_highlights`, off by default, as in the commercial renderers). The maintainer chose it after candidate 5 of the study could not be stored within REQ-RND-025 (ADR-0075, superseded). It was chosen knowing that it misses criteria. Criterion 7 says "flat" because the curvature changes curved surfaces on purpose; the plan of the study said the same ("without a normal map and without curvature").

The panels are flat, so they show the texture side alone, which is candidate 1 of the study. In its model, which draws the engine within 2.4%:

- Criterion 1 is missed on 2 panels, criterion 2 on 1 and criterion 4 on 2. The misses of 2 and 4 are at 1 texel per pixel, where the full map is read and nothing is added.
- Criterion 3 is missed on 13 panels. On smooth surfaces the highlight gets a haze, and FLIP is worse than today's on 8 of the 20 panels.
- Criterion 5 is met.

So this requirement is not expected to reach `Verified` with this way. It stays open, with what is missed, until the maintainer decides otherwise.
