# REQ-RND-059: The glow of a model file has the luminance that its file means

| Field | Value |
|---|---|
| ID | REQ-RND-059 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #819, found in #795; ADR-0040, section 5 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A part of a model file that is drawn with the material of its file SHALL glow with the luminance in cd/m² of its emissive colour times its emissive strength times the luminance of an emissive value of 1 in that file.

## Rationale

The engine takes the glow of a material in cd/m² (ADR-0040). Before this requirement, the glow of a model file was its emissive colour, from 0 to 1, in cd/m². glTF 2.0 limits that colour to 1, and the extension `KHR_materials_emissive_strength` adds a factor for brighter glows. The engine did not read the extension. The lamps of Poly Haven set it, 100 for `industrial_wall_lamp` and 25 for `hanging_industrial_lamp`, and they glowed with less than 1 cd/m²: at any exposure of a lit scene (EV100 4 to 15), the lamps looked switched off. The demo put spheres and cylinders of the engine that glow inside their glass instead.

What a value of 1 means depends on the program that wrote the file. The specification of glTF 2.0 says 1 cd/m² ("Materials", "Emissive Parameter"); the extension has no unit of its own. The exporter of Blender, which wrote the lamps of Poly Haven and most free models, writes the strength of emission of Blender as it is, a radiance in the watts of Blender, and converts the watts of its lights with 683 lm/W. ADR-0040, section 5, has the evidence and the choice of 683 cd/m² for its files.

## Acceptance criteria

1. The emissive strength of `KHR_materials_emissive_strength` multiplies the emissive colour of the material. Without the extension, the strength is 1.
2. In a file of any program that is not named in criterion 3, an emissive value of 1 is 1 cd/m².
3. In a file whose `asset.generator` begins with `Khronos glTF Blender I/O`, an emissive value of 1 is 683 cd/m².
4. The import settings of the file (`emissive_luminance` in its `.vmeta`) give the luminance of an emissive value of 1 in place of criteria 2 and 3. A value that is negative or not a number is not used, and an error is logged.
5. A part of a model looks exactly as it does with a `Material` whose `emissive` is the colour of the file and whose `emissive_intensity` is the strength times the luminance of a value of 1.
6. Inspection: the bulb of `industrial_wall_lamp` of Poly Haven, seen through clear glass, is the brightest part of a picture at dusk (EV100 8.5).
7. The indirect light that a glowing part gives the scene is its glow times the average of its emissive texture: a part whose emissive texture is black gives none.

## Verification

| Criterion | Test |
|---|---|
| 1 | `the_emissive_strength_of_a_material_is_read` in `crates/vibe-assets/src/gltf_loader/tests.rs`; `req_rnd_059_the_strength_multiplies_the_emissive_colour` in `crates/vibe-engine/tests/render_features/models/glow.rs` |
| 2, 3 | `the_luminance_of_an_emissive_value_depends_on_the_program_that_wrote_the_file` in `crates/vibe-assets/src/gltf_loader/tests.rs`; `req_rnd_059_a_file_of_blender_glows_683_times_brighter` in `render_features/models/glow.rs` |
| 4 | `req_rnd_059_the_import_settings_give_the_luminance` in `render_features/models/glow.rs`; `only_a_luminance_is_taken_from_the_settings` in `crates/vibe-engine/src/asset_loader/settings.rs` |
| 5 | `the_glow_is_the_colour_times_the_strength_times_the_luminance_of_the_file` in `crates/vibe-engine/src/render/model/tests.rs`, and every test of `render_features/models/glow.rs` |
| 6 | The pictures before and after in the pull request of #819 |
| 7 | `req_rnd_059_only_the_glowing_texels_give_indirect_light` in `render_features/models/glow.rs` |

## Notes

The earlier inspection of criterion 6 used an alpha of 0.2 to make the glass clear. Under [REQ-RND-081](REQ-RND-081.md), the inspection was repeated at EV100 8.5 with the original industrial wall lamp on 21 December 2026. The bulb was brightest without a substitute bulb or an alpha override. The luminance rules stay the same.

The lights of a file (`KHR_lights_punctual`) are not read. If they are, those of the exporter of Blender are already in lux and candela, with the same 683 lm/W.
