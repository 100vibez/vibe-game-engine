# REQ-RND-005: Detailed textures stay smooth in the distance

| Field | Value |
|---|---|
| ID | REQ-RND-005 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | "Also" list of section 5.2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

A material texture that is drawn smaller than its own size SHALL show the average of the texels that each pixel covers.

## Rationale

Textures are uploaded with a single mip level. In the distance a pixel picks a few of the many texels it covers, so fine patterns turn into noise that flickers when the camera moves.

## Acceptance criteria

1. A one-texel checkerboard seen from far away is an even grey.
2. That grey has the brightness of half the light of the white texels, not of half their stored value.
3. Textures that hold data (normal, metallic-roughness, occlusion) are averaged without colour conversion.
4. Textures with odd or very thin sizes load and draw.

## Verification

A rendering feature test for criteria 1 and 2, and unit tests on the averaging for criteria 2 to 4.
