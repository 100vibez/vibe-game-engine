# REQ-RND-057: Seen from afar, the highlight of a normal map keeps its brightness and does not sparkle

| Field | Value |
|---|---|
| ID | REQ-RND-057 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #759; `devlog/research/study-normal-spread.md`; `docs/decisions/ADR-0075-highlights-of-two-parts-for-normal-maps.md` |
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
7. A surface without a normal map gives the same picture as today, bit for bit.
8. Deferred and forward drawing give the same roughness, within one step of 8 bits.
9. REQ-RND-025 stays met.

## Verification

To be written with the implementation. The panels of criteria 1 to 5 are drawn by `tools/reference` on the RTX 2080 Super; criteria 7 and 8 become tests in `crates/vibe-engine/tests/render_features/`; criterion 6 is measured with `vibe-benchmark`.

## Notes

The way that is built is candidate 5 of the study, chosen by the maintainer after the second round (#797): two parts, one with the tail of the material and one without (ADR-0075). It was chosen knowing that it misses two criteria. In the model of the study, which draws the engine within 2.4%:

- Criterion 1 is missed on 5 panels, by up to 1.18.
- Criterion 3 is missed on 9 panels, all at 4 to 16 texels. The exact shape of the widened highlight misses it on the same 9 panels: no single number for the spread meets it.
- Criteria 2 and 4 are missed at 1 texel per pixel only, on the smoothest surfaces. There the full map is read and nothing is added, so they are as today.

So this requirement is not expected to reach `Verified` with this way. It stays open, with what is missed, until the maintainer decides otherwise.
