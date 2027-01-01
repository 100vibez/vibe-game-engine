# REQ-RND-154: Leaves pass light and keep their shape in the distance

| Field | Value |
|---|---|
| ID | REQ-RND-154 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #1391 and #1668 |
| Crates | `vibe-assets`, `vibe-renderer`, `vibe-engine` |

## Requirement

A thin surface whose material says so SHALL be lit on its near side by the light that arrives on its far side, and the colour picture of a material that cuts holes SHALL cover the same share of its surface at every distance.

## Rationale

A leaf, a sheet of paper or a curtain between the camera and the sun is bright: a part of the light passes through it and leaves on the other side, in the colour of the material. Without that, a tree seen against a low sun is one dark mass, and making the leaves brighter to mend it turns them lime green in the shade. A file of glTF says how much light passes with `KHR_materials_diffuse_transmission`.

The leaves of a plant are cut out of squares by the alpha of a picture. The smaller sizes of the picture are averages, also in the alpha, so a leaf tip two texels wide falls under the cutoff in the distance. The crown of a tree then gets thinner the farther it is, and its outline against the sky loses the tips first.

[ADR-0225](../../decisions/ADR-0225-light-through-thin-surfaces-in-the-place-of-the-emission.md) says how both are built.

## Acceptance criteria

1. The reader of model files keeps of `KHR_materials_diffuse_transmission` the factor, the colour, and their textures with the set of texture coordinates and the transform of each (REQ-ASSET-044). The form of a model in a pack (REQ-ASSET-018) carries them, and the build of a pack does not report the extension as left out.
2. A material has one picture for the light that passes. The two textures of the extension are both kept if they are one texture that lies on the mesh in one way; otherwise that of the colour is kept and that of the factor is left out. A material with an emission and a material of clear glass (REQ-RND-081) keep those and pass no light to their far side. The reader names each case in the log, with the material.
3. The share of the light that a thin surface passes, by colour, is in the row of an object where the emission of another surface is, and in the deferred surface data where its glow is; a thin surface sends out no light of its own. Neither the row nor the surface data grows, and no pass reads a texture more.
4. A directional light behind a thin surface adds to its near side `share · entered · E · cos / π`, within 3 %: `E` is the irradiance of a surface that faces the light, `cos` the cosine between the light and the normal on the far side, and `entered` what enters the surface from the side of the camera. What the near side reflects without a gloss is less by the largest channel of the share. Both hold under deferred and under forward lighting.
5. The light of the sun that passes is shadowed by the shadow map of the sun, as the light on the near side is: a thin surface behind a wall passes none of it, within a thousandth, and a thin surface is not in its own shadow.
6. At the level `All`, a lamp behind a thin surface is passed like a directional light, with the shadow of the lamp, and the light of the surroundings on the far side is passed, too: under an even sky a white thin surface is as bright as a white surface that passes nothing, within 3 %.
7. `RenderConfig::light_through` chooses the level: `All` (the default), `Directional` (the directional lights alone, which reads no texture), and `None`, which draws a thin surface like any other: bit for bit with forward lighting, and with deferred lighting but for an occlusion below 1/128, which is read as 1/128. `RenderChoices::light_through` is the quality of a project: `Off` is `None`, `Low` is `Directional`, and every quality above is `All`.
8. The colour texture of a material of a model with a cutoff has smaller sizes whose alpha is scaled so that the share of texels that the material draws is the nearest to that of the full size which the size can have. A texel is drawn when its alpha times the alpha of the colour factor of the material reaches the cutoff, so the texture is made for the cutoff over that alpha. Texels of one alpha are drawn or left out together, so a size can have as many shares as it has alphas, and none drawn as one more; of two that are as near, the larger is taken. A size of one alpha is therefore drawn whole if the full size covers half or more, and not at all otherwise, down to the size of one texel: a pattern finer than the texels of a size cannot be kept by it. A texel without alpha stays a hole, and an opaque texel that is drawn stays opaque. The alpha of any other texel that is drawn is lifted to one and a half times the cutoff or more, as far as an alpha goes, and an alpha half way to being drawn is put as far below the cutoff as that is above it, so that a thin shape is still drawn where the filter of the texture mixes two sizes, and after compression. The full size and all colours are as before. A picture that another material shows without a cutoff is a texture of its own, made as before. The shadow of the material is cut by the same texture.
9. A scene without a thin material and without a cutout is drawn as before this requirement, byte for byte.

## Verification

Every test makes its model or its picture itself. The tests of the reader are in `crates/vibe-assets/src/gltf_loader/tests/light_through.rs`, those of the picture in `crates/vibe-assets/src/gpu_texture/coverage.rs`, those of the row in `crates/vibe-renderer/src/pbr/through.rs`, those of a part of a model in `crates/vibe-engine/src/render/model/through.rs` and `model/tests.rs`, that of the choice in `crates/vibe-renderer/src/render_choices/tests.rs`, and those that draw in `crates/vibe-engine/tests/render_features/models/thin.rs` and `cutout.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_154_the_factor_the_colour_and_their_texture_are_read`, `req_rnd_154_the_texture_lies_where_the_file_puts_it`, `req_rnd_154_the_extension_is_not_among_what_a_file_leaves_out`, `req_asset_018_a_model_goes_through_the_form_unchanged`, and on the GPU `req_rnd_154_the_picture_of_a_sheet_gives_the_colour_and_the_share`, `req_rnd_154_a_pack_of_the_form_before_light_through_is_refused` |
| 2 | `req_rnd_154_two_textures_that_differ_are_read_as_that_of_the_colour`, `req_rnd_154_a_material_that_glows_or_is_glass_passes_no_light_to_its_far_side`, `req_rnd_154_a_thin_material_shows_its_picture_and_none_in_its_place`, `req_rnd_154_a_part_that_glows_or_is_glass_is_not_thin` |
| 3 | `req_rnd_154_the_share_takes_the_place_of_the_emission_in_the_row`, `req_rnd_154_no_share_and_a_pane_leave_the_row_as_it_is`, `req_rnd_154_a_thin_part_of_a_model_has_its_share_in_the_row` |
| 4 | `req_rnd_154_a_sheet_passes_its_share_of_the_light_behind_it` |
| 5 | `req_rnd_154_a_sheet_in_the_shadow_of_a_wall_passes_no_sunlight` |
| 6 | `req_rnd_154_a_lamp_behind_a_sheet_lights_it_where_all_light_passes`, `req_rnd_154_under_an_even_sky_a_white_sheet_is_as_bright_thin_as_not` |
| 7 | `req_rnd_154_without_the_level_a_thin_sheet_is_drawn_like_any_other`, `req_rnd_154_light_through_thin_surfaces_is_a_choice_with_two_forms`, `req_rnd_154_the_first_thin_material_changes_the_shader_only_where_light_passes`, and the two tests of criterion 6 |
| 8 | `req_rnd_154_the_full_size_and_the_colours_of_a_cutout_are_not_changed`, `req_rnd_154_a_size_of_one_alpha_is_drawn_whole_or_not_at_all_down_to_one_texel`, `req_rnd_154_the_nearest_share_that_a_size_can_have_is_taken`, `req_rnd_154_of_two_shares_that_are_as_near_the_larger_is_drawn`, `req_rnd_154_a_half_opaque_card_stays_half_and_opaque_at_a_high_cutoff`, `req_rnd_154_where_alphas_differ_a_smaller_size_covers_what_the_full_size_covers`, `req_rnd_154_coverage_is_kept_downwards_too`, `req_rnd_154_what_is_drawn_is_lifted_clear_of_the_cutoff`, `req_rnd_154_the_colour_of_a_cutout_is_a_texture_of_its_own`, and on the GPU `req_rnd_154_thin_blades_are_drawn_in_the_distance`, `req_rnd_154_a_colour_factor_takes_nothing_away_in_the_distance` and `req_rnd_154_a_cutout_casts_the_shadow_of_what_it_draws` |
| 9 | `scripts/same_pictures.sh origin/develop`, run for the pull request |

That the log names what is left out (criterion 2) was checked by inspection.

## Notes

The light that passes is spread evenly, with the cosine on the far side and no wrap: it is what the extension describes, and it can be checked against a formula. Nothing is scattered inside the material, and it has no thickness.

One departure from the extension: the light that the near side loses is the largest channel of the share, and not the factor. A pixel of the deferred surface data has room for the share by colour and not for the factor beside it. For a white colour the two are equal; for another colour the near side keeps a little more light than the extension gives it.

Alpha to coverage is not built: it needs surfaces drawn with several samples a pixel, and no surface path of the engine does that.

Not covered:

- A `Material` that a game makes in code: the share comes from the file of a model, as clear glass does (REQ-RND-081). `ModelUniformPbr::set_light_through` sets it in a row.
- A thin surface with an emission, and thin clear glass (criterion 2).
- The settings table of the editor has no row for the choice of criterion 7 yet: it is set in the file of the project.
- The shadow of a thin surface is as dark as that of any other (as that of glass, #1392), and bounced light does not pass through it.
- Where probes of indirect light know the light of a place, the far side is taken to get what the near side gets. Outside them it gets the sky of its own side.
- The contact shadows of the screen do not shadow the light that passes, and the look of a material (ADR-0218) does not shape it.
- The count of criterion 8 is of the texels of each size before compression, compared as whole numbers, and an alpha of zero is kept for holes. The filter between texels and between sizes is not in the count: the tests on the GPU measure over an area and do not promise the same coverage at every distance. They allow the light behind a card ten points of a hundred to either side, a card that is half covered five, and thin blades that cover 25 of a hundred anything from 15 to 40. The colour picture of a `Material` with `alpha_cutoff` that names a picture file of its own is not in it either.
- Wind, and levels of detail of plants.
