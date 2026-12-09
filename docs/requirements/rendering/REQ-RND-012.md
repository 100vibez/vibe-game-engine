# REQ-RND-012: Double-sided materials show both sides

| Field | Value |
|---|---|
| ID | REQ-RND-012 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Finding #44, `devlog/research/engine-review-2026-12-02.md`; analysis for GitHub issue 54 |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

When a model is drawn with the materials of its file, a part whose material is marked `doubleSided` SHALL be visible and correctly lit from both sides.

## Rationale

Leaves, hair, cloth and paper are usually modelled as single surfaces and marked as double-sided. Before this was implemented, the passes for solid surfaces skipped the back of every triangle (`cull_mode` in `crates/vibe-renderer/src/pbr/forward.rs`, `pass/depth_prepass.rs` and `pass/gbuffer_pass.rs`), so such parts disappeared when seen from behind.

## Acceptance criteria

1. A double-sided surface is visible from the front and from the back.
2. Seen from the back, it is lit as a surface that faces the viewer: a light on the viewer's side makes it bright.
3. The back of a solid surface that is not double-sided is still skipped.
4. SSAO and SSR treat the back of a double-sided surface like any other visible surface.

## Verification

All criteria: `double_sided_materials_are_visible_and_lit_from_both_sides` in `crates/vibe-engine/tests/render_features/models.rs`. It draws a double-sided square and a normal one from both sides, with and without SSAO and SSR.

## Notes

Depends on REQ-RND-009. It is separate because it changes the render passes, while the others change only loading and the creation of draw calls.

Transparent surfaces already show both sides. A field for this on the `Material` component is not part of it.
