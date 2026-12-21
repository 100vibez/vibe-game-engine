# REQ-RND-011: Models follow the transparency mode of their materials

| Field | Value |
|---|---|
| ID | REQ-RND-011 |
| Area | Rendering |
| Priority | Medium |
| Status | Accepted |
| Source | Finding #44, `devlog/research/engine-review-2026-12-02.md`; analysis for GitHub issue 54, [thin transmission decision on #820](https://github.com/100vibez/vibe-game-engine/issues/820#issuecomment-7897072286) |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

When a model is drawn with the materials of its file, each part's coverage SHALL follow its material's `alphaMode`. At covered pixels, light through a thin pane SHALL follow [REQ-RND-081](REQ-RND-081.md).

## Rationale

glTF states the mode explicitly. Before this was implemented, the engine derived it from the values of the material, as it does for a `Material`: blended when the alpha of the base colour is below 1, and opaque otherwise. Glass whose opacity is only in its texture was drawn solid, materials with holes had none, and opaque materials with an unused alpha below 1 were blended.

## Acceptance criteria

1. `OPAQUE`: coverage is full whatever the alpha of the colour and texture. With zero transmission the part hides what is behind it. With transmission it can show the background through the covered surface.
2. `MASK`: pixels with an alpha below `alphaCutoff` are holes, and the others have full coverage and follow criterion 1 for transmission. The cutoff is 0.5 when the file does not give one.
3. `BLEND`: the part is blended with what is behind it, also when only its texture has an alpha below 1.
4. In a model with an opaque and a blended part, the opaque part is seen through the blended one.

## Verification

The tests are in `crates/vibe-engine/tests/render_features/models.rs`.

| Criterion | Test |
|---|---|
| 1 | `opaque_parts_of_a_model_ignore_alpha` and the transmission checks of REQ-RND-081 criterion 2 |
| 2 | `masked_parts_of_a_model_have_holes` and the transmission checks of REQ-RND-081 criterion 2 |
| 3 | `blended_parts_of_a_model_can_have_alpha_only_in_their_texture` |
| 4 | `an_opaque_part_is_seen_through_a_blended_one` |

`the_alpha_mode_is_read_with_its_defaults` in `crates/vibe-assets/src/gltf_loader/tests.rs` checks the default mode and the default cutoff.

## Notes

The [decision on thin transmission](https://github.com/100vibez/vibe-game-engine/issues/820#issuecomment-7897072286) changes what a covered pixel can show. This requirement returns to Accepted for fresh verification. The `BLEND` rule is unchanged.

Depends on REQ-RND-009, and on REQ-RND-010 for alpha in textures.

The rules for a `Material` component do not change. The known limits of transparency and cutoff stay: transparent parts are sorted by their centres. Since #156 the shadows of parts with holes have the same holes.
