# REQ-RND-028: Indirect light is gathered at the pixel, without visible noise

| Field | Value |
|---|---|
| ID | REQ-RND-028 |
| Area | Rendering |
| Priority | High |
| Status | Rejected |
| Source | Issue #178; `devlog/research/study-rays-and-indirect-light.md`; `docs/decisions/ADR-0009-rays-and-indirect-light.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With indirect light set to `Rays`, the renderer SHALL gather the indirect light of each surface with rays from the pixels, and SHALL remove their noise, within the limits below.

## Rationale

The probes of REQ-RND-020 are 0.5 to 2.5 m apart. Shadows of indirect light that are smaller than that are missing, and Sponza differs from the path tracer by 16.3%. In the study, published techniques at the pixel reach less than half of the difference of probes.

## Acceptance criteria

The views are those of the study: Sponza from the first and from the third camera of its file, and the closed room with one door. The third camera and the room are never used for tuning. The reference is the path tracer of the study with 16,384 paths for each pixel. "Difference" is the mean difference of the indirect light alone, as a part of the light.

Quality with a still camera, after 64 frames, in each of the three views:

1. The difference is at most 8%.
2. FLIP of the whole picture is at most 0.10.
3. The brightness of the indirect light is within 3% of the reference.
4. A pixel changes by at most 0.5% of the light from one frame to the next, on average.

Quality in motion and change:

5. After the camera moved for one second, at 2 m/s sideways and 15° per second, the difference is at most 10% in each view.
6. After the sun jumped to another direction, the difference in Sponza is at most 15% after 16 frames, and at most 10% after 32.
7. An object that moves blocks and reflects indirect light at its new place within 16 frames.

Against the independent path tracer:

8. `vibe-reference -- sponza-full` has a mean difference of at most 12%, and a brightness within 5%.

Time, at 1920×1080 with Sponza:

9. On an Apple M5, a frame takes at most 4 ms longer than without indirect light.
10. On an RTX 2080 Super, the same. This limit is confirmed or lowered when issue #184 has measured the rays there.

Behaviour:

11. The sky does not light a closed room, and light that bounces has the colour of what it touched, as in REQ-RND-020.
12. On a device where rays are too slow for criterion 9, the setting `Probes` is the default and draws what it draws today.

## Verification

Nothing is built. The study program, which is not tuned and not optimised, reaches on an Apple M5 with a quarter of the pixels, ReSTIR GI and SVGF:

| Criterion | Sponza | Third camera | Room |
|---|---|---|---|
| 1 | 7.9% | 5.9% | 4.4% |
| 2 | 0.094 | 0.076 | 0.080 |
| 3 | 99% | 99% | 99% |
| 4 | 0.5% | 0.3% | **0.6%** |
| 5 | **12.3%** | **10.4%** | 8.2% |
| 6 | **30.9% and 21.3%** | **29.5% and 19.3%** | |
| 9 | **10.7 ms** | **12.1 ms** | **9.4 ms** |

Bold values miss their limit. Each criterion gets a test or a measurement with the code, in `vibe-reference` and `vibe-benchmark`.

## Notes

**Rejected on 2026-12-09, after it was withdrawn for revision on 2026-12-05.** The maintainer found pictures that pass criteria 1 to 4 not good enough, so these limits do not hold. New limits, which measure patches and shadow edges and take their values from a shipped engine, were to come with the second round of the study of indirect light (#201) as a new requirement. That round was closed on 2026-12-25 without them; they are written when indirect light is taken up again. See section 9 of the study.

Reflections, small bright lamps and glowing surfaces were not part of the study. Skinned meshes are not part of the rays (REQ-RND-027).

It was meant to set the lower limit that REQ-RND-020 leaves open; that limit stays open.
