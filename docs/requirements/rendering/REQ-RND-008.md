# REQ-RND-008: Sky reflections use the full blur range

| Field | Value |
|---|---|
| ID | REQ-RND-008 |
| Area | Rendering |
| Priority | Medium |
| Status | Accepted |
| Source | Finding #39, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-renderer` |

## Requirement

The blur of a sky reflection SHALL grow evenly with roughness from the sharpest level of the prefiltered sky at roughness 0 to the blurriest at roughness 1.

## Rationale

The prefiltered sky has five mip levels, 0 to 4, but the shaders scale roughness by 5. Every rough surface reflects a blurrier sky than it should, and all surfaces above roughness 0.8 look the same.

## Acceptance criteria

1. Roughness 1 selects the last mip level of the prefiltered sky, and roughness 0 the first.
2. The forward shader and the reflection resolve use the same range.
3. Changing the number of mip levels without updating the shaders fails a test.

## Verification

A unit test that compares the shader constants and the resolve parameters with the number of mip levels.
