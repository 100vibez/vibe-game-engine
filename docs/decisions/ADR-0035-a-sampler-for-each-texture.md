# ADR-0035: Each texture of a material has a sampler of its own

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#642) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-RND-041. Issue #627 |

## Context

ADR-0014 (rule 5) says that how a texture is read and imported is a property of the texture, and ADR-0026 gives such a property its place: the `.vmeta` file beside the picture. The four settings of this step are the filter, what is outside the edges, whether there are smaller versions, and whether the texture is compressed.

The last two change the texture itself, and the importer can do them alone. The first two belong to the sampler, and until now one sampler served all materials. A material has up to five textures, and each comes from a picture with its own settings. So the renderer has to decide which sampler reads which texture.

What limits the choice: a shader stage can use 16 samplers on every device that `wgpu` opens with its default limits (`max_samplers_per_shader_stage`). The shader with the most, that of forward lighting and of transparent objects, used 6: one for the material, two for the light of the sky, one each for the shadows of the sun, the shadows of lamps and the probes.

## Options considered

1. **One sampler for each material, from its base colour.** No shader changes. But the setting of the other four pictures is then ignored or wrong, and a picture would look different depending on what is next to it. That contradicts rule 5.
2. **A sampler for each texture of the material, five in all.** Two shaders name another sampler in four places. Forward lighting then uses 10 of the 16 samplers. Every bind group of a material has four more entries.
3. **The four possible samplers in one group for the frame, and a number for each texture in the row of the object.** The bind groups of materials get smaller. But the shader has to choose between samplers at each of the five places. `wgpu` cannot index samplers without a feature that not every device has, so it would be a branch with up to four readings, in every scene, also in one without a setting. Each new kind of sampler adds a branch.
4. **The rules in the shader.** It reads the texel itself for "nearest" and clamps the coordinates itself. The same branches as 3, and the smaller versions and the flat angles have to be calculated by hand.

### What was measured

Option 2 against the commit before it, with the benchmark (1920×1080, every effect on) on an RTX 2080 Super with Vulkan, 2026-12-13. No picture of these scenes has a setting, so this is what the option costs a scene that does not use it. After one run of each that does not count, five runs of each in turns. The times are medians in milliseconds, with the range of the runs. Other programs built on the processor at the same time, so the ranges are wide in some rows.

| Scene | Lighting | Frame before | Frame after | Pass that reads the materials, before | After |
|---|---|---|---|---|---|
| Sponza | Deferred | 5.44 (5.40 to 5.58) | 5.39 (5.38 to 5.42) | 0.87 | 0.86 |
| Sponza | Forward | 6.35 (5.97 to 6.74) | 6.26 (6.23 to 6.67) | 2.08 | 2.11 |
| 64 materials | Deferred | 6.24 (5.94 to 6.47) | 6.22 (5.93 to 6.40) | 0.47 | 0.47 |
| 64 materials | Forward | 6.59 (5.96 to 7.11) | 6.38 (6.21 to 6.94) | 1.17 | 1.18 |
| 1,024 materials | Deferred | 7.60 (7.44 to 7.85) | 7.56 (7.49 to 7.94) | 1.67 | 1.58 |
| 1,024 materials | Forward | 9.60 (7.27 to 9.79) | 9.55 (8.90 to 11.02) | 2.66 | 2.65 |

No difference is larger than the spread of the runs. The scene with 1,024 materials changes the bind group for nearly every object, so it would show a cost of larger bind groups first. The pictures of the 30 cases of `scripts/same_pictures.sh`, with Sponza among them, are equal in every byte, and the counts of the renderer are the same.

Options 3 and 4 were not built. They put branches into every scene, and option 2 has no cost that they could save.

## Decision

Option 2.

- **The group of a material** has the texture and the sampler of each of its five textures (`create_material_texture_bind_group_layout`). The base colour keeps the bindings 0 and 3, which are all that the shaders of shadows and motion read. The other four samplers are the bindings 6 to 9.
- **A sampler is made once for each kind in use**, of which there are four. Textures without settings are read as before: linear, with smaller versions mixed, up to 16 samples at flat angles, repeating.
- **"nearest" means one texel**, also between two smaller versions, and one sample at flat angles. No colour is drawn that the picture or one of its smaller versions does not have.

For the settings:

- **`filter`** is `"linear"` or `"nearest"`, and **`edges`** is `"repeat"` or `"clamp"`, for both directions. Both are new.
- **`generate_mips`** was there without an effect, and now has the one that its name says.
- **`compression`** was there as a free text ("bc7", "astc", "etc2", "none") without an effect. It is now `"blocks"` or `"none"`. The name of a format would be a promise that the engine cannot keep: what the texture holds, the GPU and the game decide the format (ADR-0008). `"none"` keeps its meaning. The name of a format is an error that names the file. Nothing in the engine or the editor ever wrote one into a file.
- **`PictureSettings`** has all settings of a picture with their defaults, and goes with the picture (`EncodedImage`) or the model (`GltfScene`) to what makes the textures. It replaces the functions that carried only where green points.
- **Kept textures**: those without smaller versions have a name of their own. Those without compression are not kept, as before. The filter and the edges change nothing in a texture, so it is kept once for all of them.
- **A pack** gets the `.vmeta` file of an asset when its settings differ from the defaults.

The public names are for the maintainer to choose. In `vibe-assets`: `TextureFilter`, `TextureEdges`, `PictureCompression`, `PictureSettings`, `ImportSettings::picture`, `filter` and `edges`, `EncodedImage::with_settings` and `settings`, and `GltfScene::picture_settings`. In `vibe-renderer`: `SampledView`.

## Consequences

- Six samplers of a shader stage stay free in forward lighting. A sixth texture of a material with a sampler of its own leaves five.
- Anything that binds the textures of a material gives a sampler with each of them (`MaterialTextureViews`).
- A new kind of sampler, for example one that mirrors the picture, needs a value in a setting and nothing in a shader.
- The thumbnails of models in the editor have a renderer and a sampler of their own, and do not follow the settings.

## Not decided here

- Whether the samplers in a model file (glTF) are read. A glTF file gives them to a texture, and two textures can share one picture. The engine knows a texture by its picture, so this needs a second name for it.
- Other settings for the two directions of a picture.
