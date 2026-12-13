# REQ-RND-041: Settings beside a picture say how its textures are made and read

| Field | Value |
|---|---|
| ID | REQ-RND-041 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, rule 5 and capability "Assets"; issue #627; ADR-0026; ADR-0035 |
| Crates | `vibe-assets`, `vibe-renderer`, `vibe-engine` |

## Requirement

The import settings beside a picture or a model SHALL decide how the textures of its pictures are made and read, for each picture on its own.

## Rationale

Before this, one sampler served all materials: colours between pixels were mixed, and every picture repeated outside its edges. Every texture got smaller versions and was compressed when the GPU could read it. That is right for photographs on walls. Pixel art needs the nearest pixel, no smaller versions and its exact colours, and a picture with a border must not show its other side at the edge. This is a fact about the picture, so it is kept beside it (ADR-0026).

## Acceptance criteria

1. With the filter "nearest", a small picture that is enlarged shows its pixels with hard edges. Without it, or with "linear", colours between pixels are mixed.
2. With the edges "clamp", what is outside the picture has the colour of its edge. Without it, or with "repeat", it is the picture again.
3. Smaller versions of a picture can be turned off. Its textures then have one size, and their average colour stays the same.
4. Compression of a picture can be turned off. Its textures then have the exact pixels of the picture.
5. Each texture of a material is read with the settings of its own picture, for deferred and for forward lighting. The settings beside a model are for the pictures inside its file.
6. A compressed texture that was kept for one value of a setting is never used for another.
7. Settings with a value that is not known are an error in the log that names the file. The picture is drawn as if it had no settings.
8. A pack has the settings that change a picture, and a game draws from the pack what it draws from the files.
9. Without settings, every picture is the same in every byte as before, and the counts of the renderer are the same.

## Verification

Tests of pictures are in `crates/vibe-engine/tests/render_features/texture_settings.rs`, those of the importer in `crates/vibe-assets/src/gpu_texture/importer/tests.rs`, and those of the settings and of packs in `crates/vibe-assets/tests/import_settings.rs`.

| Criterion | How |
|---|---|
| 1 | `req_rnd_041_the_nearest_pixel_gives_hard_edges` |
| 2 | `req_rnd_041_a_picture_ends_at_its_edges_or_repeats` |
| 3 | `req_rnd_041_without_smaller_versions_the_pixels_of_the_picture_are_drawn`, and `req_rnd_041_a_texture_without_smaller_versions_has_one_level` in the importer |
| 4 | `req_rnd_041_without_compression_the_colours_are_those_of_the_picture`, and `req_rnd_041_a_texture_without_compression_has_the_pixels_of_the_picture` in the importer |
| 5 | `req_rnd_041_each_texture_of_a_material_has_its_own_sampler` and `req_rnd_041_one_material_can_mix_hard_and_soft_textures`. The test of criterion 2 has the picture inside the model and the settings beside it. `req_rnd_041_a_picture_that_comes_back_while_it_is_made_keeps_its_sampler` in `crates/vibe-engine/src/render/textures.rs`: a picture that is removed and loaded again while a thread makes its texture |
| 6 | `req_rnd_041_textures_of_different_settings_are_kept_apart` in the importer |
| 7 | `req_rnd_041_a_picture_with_an_unknown_value_is_drawn_without_settings`, and `req_rnd_041_a_value_that_is_not_known_is_an_error_with_the_file` in `import_settings.rs`. The line in the log is read in the code |
| 8 | `req_rnd_041_a_pack_has_the_settings_that_change_a_texture` in `import_settings.rs`, and `req_rnd_041_a_pack_gives_the_same_picture` |
| 9 | `scripts/same_pictures.sh`, with Intel Sponza, and `vibe-benchmark counts --check tools/benchmark/counts.json` |

## Notes

How to write the settings is in [Materials](../../rendering/materials.md#how-a-picture-is-read-and-kept). Why each texture has a sampler of its own, and what that costs, is in [ADR-0035](../../decisions/ADR-0035-a-sampler-for-each-texture.md).

The file of a model can name a filter and what is outside the edges for each texture (`samplers` in glTF). The loader does not read it, as before (REQ-RND-010). The settings beside the model are the way to say it, for all pictures inside the file together.

Other settings in a `.vmeta` file still have no effect when a game loads an asset: `importer`, `srgb` and `max_size` for pictures, and all those of models and sounds.
