# REQ-RND-005: Detailed textures stay smooth in the distance

| Field | Value |
|---|---|
| ID | REQ-RND-005 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | "Also" list of section 5.2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

A material texture that is drawn smaller than its own size SHALL show the average of the texels that each pixel covers.

## Rationale

Before this was implemented, textures were uploaded with a single mip level. In the distance a pixel picked a few of the many texels it covered, so fine patterns turned into noise that flickered when the camera moved.

## Acceptance criteria

1. A one-texel checkerboard seen from far away is an even grey.
2. That grey has the brightness of half the light of the white texels, not of half their stored value.
3. Textures that hold data (normal, metallic-roughness, occlusion) are averaged without colour conversion.
4. Textures with odd or very thin sizes load and draw.

## Verification

| Criterion | Test |
|---|---|
| 1 | `detailed_textures_do_not_shimmer_in_the_distance` in `crates/vibe-engine/tests/render_features/materials.rs` |
| 2 | The same test, and `colours_are_averaged_in_linear_light` in `crates/vibe-engine/src/render/texture_upload.rs` |
| 3 | `data_is_averaged_as_it_is` in `crates/vibe-engine/src/render/texture_upload.rs` |
| 4 | `odd_sized_textures_are_drawn` in `materials.rs`, and `odd_and_thin_textures_keep_at_least_one_pixel` in `texture_upload.rs` |
