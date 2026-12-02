# REQ-RND-006: Directional shadows stay still while the camera moves

| Field | Value |
|---|---|
| ID | REQ-RND-006 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Finding #41, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-renderer` |

## Requirement

The edge of a directional shadow on static geometry SHALL stay in the same place in the world while the camera moves or turns within a cascade.

## Rationale

The shadow map of each cascade is fitted to the view in a light space that is centred again in every frame. The step that should align it to whole texels therefore has no effect, and shadow edges crawl when the camera moves (`CascadeSplits::calculate_light_matrices` in `crates/vibe-renderer/src/csm/cascade.rs`).

## Acceptance criteria

1. For every cascade, a fixed world point keeps its position within a shadow map texel, to within 0.05 texels, while the camera moves and turns in small steps.
2. The size of a cascade's shadow map in the world does not change while the camera moves or turns.
3. The TAA jitter does not change the cascades.
4. The existing directional shadow tests still pass.

## Verification

A unit test on the cascade matrices for criteria 1 and 2, an inspection for criterion 3, and the `shadows` rendering feature tests for criterion 4.

## Notes

Fitting a sphere instead of a box covers more area with the same number of texels, so shadows become slightly less sharp.
