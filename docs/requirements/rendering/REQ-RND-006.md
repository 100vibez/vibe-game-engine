# REQ-RND-006: Directional shadows stay still while the camera moves

| Field | Value |
|---|---|
| ID | REQ-RND-006 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Finding #41, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-renderer` |

## Requirement

The edge of a directional shadow on static geometry SHALL stay in the same place in the world while the camera moves or turns within a cascade.

## Rationale

Before this was implemented, the shadow map of each cascade was fitted to the view in a light space that was centred again in every frame. The step that should align it to whole texels had no effect, and shadow edges crawled when the camera moved.

## Acceptance criteria

1. For every cascade, a fixed world point keeps its position within a shadow map texel, to within 0.05 texels, while the camera moves and turns in small steps.
2. The size of a cascade's shadow map in the world does not change while the camera moves or turns.
3. The TAA jitter does not change the cascades.
4. The existing directional shadow tests still pass.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `shadow_texels_stay_fixed_in_the_world` in `crates/vibe-renderer/src/csm/cascade.rs` |
| 3 | Inspection: `ShadowPass::run` (`crates/vibe-renderer/src/pass/shadow_pass.rs`) places each cascade from the position of the camera and the reach of the cascade, and is given no projection, so the jitter cannot reach it |
| 4 | The `shadows` tests in `crates/vibe-engine/tests/render_features/shadows.rs` |

## Notes

Fitting a sphere instead of a box covers more area with the same number of texels, so shadows become slightly less sharp.
