# REQ-RND-012: Double-sided materials show both sides

| Field | Value |
|---|---|
| ID | REQ-RND-012 |
| Area | Rendering |
| Priority | Medium |
| Status | Accepted |
| Source | Finding #44, `devlog/research/engine-review-2026-12-02.md`; analysis for GitHub issue 54 |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

When a model is drawn with the materials of its file, a part whose material is marked `doubleSided` SHALL be visible and correctly lit from both sides.

## Rationale

Leaves, hair, cloth and paper are usually modelled as single surfaces and marked as double-sided. The passes for solid surfaces skip the back of every triangle (`cull_mode` in `crates/vibe-renderer/src/pbr/forward.rs`, `pass/depth_prepass.rs` and `pass/gbuffer_pass.rs`), so such parts disappear when seen from behind.

## Acceptance criteria

1. A double-sided surface is visible from the front and from the back.
2. Seen from the back, it is lit as a surface that faces the viewer: a light on the viewer's side makes it bright.
3. The back of a solid surface that is not double-sided is still skipped.
4. SSAO and SSR treat the back of a double-sided surface like any other visible surface.

## Verification

Rendering feature tests that draw a single square from both sides for criteria 1 to 3. Criterion 4 by a rendering test that compares the front and the back with SSAO on, and by inspection of the passes that write depth and normals.

## Notes

Depends on REQ-RND-009. It is separate because it changes the render passes, while the others change only loading and the creation of draw calls.

Transparent surfaces already show both sides. A field for this on the `Material` component is not part of it.
