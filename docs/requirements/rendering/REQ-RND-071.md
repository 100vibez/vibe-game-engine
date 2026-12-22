# REQ-RND-071: The light of the probes of a scene at rest does not depend on when its content arrived

| Field | Value |
|---|---|
| ID | REQ-RND-071 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #892, found in #854 (pull request #891); REQ-RND-020; `docs/decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md` |
| Crates | `vibe-renderer` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, once the probes rest, the picture of a scene SHALL be the same whether its still objects were there from the first frame or arrived in later frames, in any order and after any number of frames.

## Rationale

A game loads the models and textures of a level on other threads, so they arrive in the first frames in an order and at times that change from run to run. Each arrival changes the scene that the rays of the probes go through. Before this requirement, a probe was moved out of walls in its first five measurements only, in whatever scene the rays saw then, and kept that place after the scene changed; after a change it went on from the light it had measured, and the rays were turned by the number of the frame. The resting light therefore depended on when the content arrived. In the demo's Room, two runs of the same program differed by up to 15 of 255 along the cornice at frame 900, and the probes of the scene of the test differed by up to 10 of 255 over 3 % of the picture when three objects arrived after 11 frames.

Issue #892 suspected that the leak of sky light along the Room's cornice depended on how the program was built, with or without `vibe-editor`. It did not: the features of every crate that draws are the same in both builds, and the build that showed no leak was a copy of the demo built while an experiment of #854 left the upper layer of probes out (`used && probe.y < 4.0` in `probes.wgsl`). The differences between runs were this requirement's cause.

## Acceptance criteria

1. A room under an even sky, 11 × 3.4 × 11 m, with a ceiling 20 cm thick and a window, on a street of 40 × 40 m, so that the probes are about 2 m apart: drawn until the probes rest, with a crate, a bench and a beam there from the first frame, and with the same three objects added after 11 frames. At most 0.5 % of the pixels of the two pictures differ by more than one step of 8 bits.
2. A change of the light alone (a lamp, the sun, the sky) keeps what the probes measured: they go on from it and follow the new light within a few frames (REQ-RND-020).

## Verification

| Criterion | Test |
|---|---|
| 1 | Picture test `req_rnd_071_the_probes_end_the_same_whenever_the_content_arrived` in `crates/vibe-engine/tests/render_features/probe_history.rs`, on the GPU |
| 2 | Picture test `indirect_light_follows_the_lamps` in `crates/vibe-engine/tests/render_features/indirect_light.rs`, on the GPU |

Before the change, criterion 1 fails on an Apple M5: 3.1 % of the pixels differ by more than one step, by up to 10. After it, no pixel does, and the test passed in five runs out of five.

## Notes

A still object may be up to 2 cm from its place in the scene of the rays, if it moved there from that place ([amendment of ADR-0138](../../decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md#amendment-of-2026-12-22-an-object-that-hardly-moves-stays)).

The pictures are not equal to the byte: while a probe measures anew, the rays that hit a surface take the light that bounced from the probes around it, which still hold what they measured before. That part fades as the probe goes on measuring; at rest it is at most one step of 8 bits in the test, with single pixels up to 4 when the content arrives after 23 frames.
