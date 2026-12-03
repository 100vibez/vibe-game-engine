# REQ-RND-011: Models follow the transparency mode of their materials

| Field | Value |
|---|---|
| ID | REQ-RND-011 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Finding #44, `devlog/research/engine-review-2026-12-02.md`; analysis for GitHub issue 54 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

When a model is drawn with the materials of its file, each part SHALL be drawn as opaque, with holes, or blended, as the `alphaMode` of its material says.

## Rationale

glTF states the mode explicitly. The engine derives it from the `Material`: holes when `alpha_cutoff` is set, blended when the alpha of `base_color` is below 1, and opaque otherwise (`prepare_resources` in `crates/vibe-engine/src/render/state.rs`). This gives the wrong result for glass whose opacity is in its texture, which would be drawn opaque, and for opaque materials that have an unused alpha value below 1, which would be blended.

## Acceptance criteria

1. `OPAQUE`: the part hides what is behind it, whatever the alpha of its colour and texture.
2. `MASK`: pixels with an alpha below `alphaCutoff` are holes, and the others are solid. The cutoff is 0.5 when the file does not give one.
3. `BLEND`: the part is blended with what is behind it, also when only its texture has an alpha below 1.
4. In a model with an opaque and a blended part, the opaque part is seen through the blended one.

## Verification

Rendering feature tests for all criteria, with a model in front of a surface of another colour. A unit test on the loader for the default cutoff.

## Notes

Depends on REQ-RND-009, and on REQ-RND-010 for alpha in textures.

The rules for a `Material` component do not change. The known limits of transparency and cutoff stay: transparent parts are sorted by their centres, and parts with holes cast solid shadows.
