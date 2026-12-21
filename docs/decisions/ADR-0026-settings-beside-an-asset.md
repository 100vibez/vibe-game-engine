# ADR-0026: The engine reads the import settings beside an asset, the first being where green points in a normal map

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#571) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-RND-038. Issue #557 |

## Context

glTF says that green in a normal map points to the top of the picture, and the engine reads every map so (REQ-RND-004). Some tools write it the other way. The relief of such a map is turned around, and the file does not say which way it was made. All 23 normal maps of Intel Sponza are of this kind.

A `.vmeta` file beside an asset has import settings since the first version of `vibe-assets`, but the engine does not read it when it loads an asset. The setting needs a place, an owner when a model names pictures, and a point in the program where it has its effect.

## Options considered

### Where the setting is

1. **In the `Material` component.** It is easy to find. A model with the materials of its file has no `Material`, so it helps no such model. It is also a fact about the picture: every material that shows the picture needs the same value.
2. **In the settings of the renderer.** One value for a whole program cannot be right for maps from two sources.
3. **In the `.vmeta` file beside the picture.** The fact is kept with the file that it is about, and every scene that shows the file gets it. The engine makes one more attempt to read a file for each model and picture.

### What the setting of a model covers

1. **Every normal map that the model uses.** One file is enough for a scene like Sponza. But a picture next to a model can be shown by a second model or a `Material` too, and would then be read in two ways. It would be two textures on the GPU.
2. **The pictures inside the file of the model.** Each picture has one setting, that of the file that it is in. A model with 23 pictures next to it needs 23 settings.

### Where it has its effect

1. **In the shader, by a flag of the material.** No texture is made again. Every shader that reads a normal map has to know the flag, now and later, and every material carries it.
2. **When the texture is made.** Green is turned around before the smaller versions are made and compressed. From there on every map points up, and nothing in the renderer knows about the other way. A map whose setting changes is compressed once more.

## Decision

Option 3 for the place, option 2 for models, option 2 for the effect.

- **`normal_green`** in `import` of the `.vmeta` file is `"up"` or `"down"` (`ImportSettings::normal_green`, `NormalGreen`). Without it, green points up.
- **The engine reads the file** through the `AssetReader` of the world, with the model or the picture and on the same thread (`ImportSettings::beside`). When it is not there, nothing is said.
- **A file that is not valid** gives an error in the log with its name, and the asset is loaded as if it had no settings. A wrong relief is a smaller fault than a missing model.
- **A texture on the GPU** always has green pointing up. Kept textures of the two kinds have two names, so a change of the setting never shows an old one.
- **A pack** gets the `.vmeta` file of an asset when it has a setting that the engine reads. `build_asset_pack` adds it, so that no caller has to know. The other `.vmeta` files stay out. In this step a file that is not valid is an error: the person who builds a game can repair it, and the one who plays it cannot.

The public names are for the maintainer to choose: `NormalGreen`, `ImportSettings::normal_green`, `ImportSettings::beside`, `EncodedImage::with_normal_green` and `normal_green`, `GltfScene::normal_green`, and `TextureImporter::import_with`.

## Consequences

- The other fields of `ImportSettings` (`srgb`, `compression`, `max_size` and more) still have no effect when a game loads an asset. (Since [ADR-0035](ADR-0035-a-sampler-for-each-texture.md), `generate_mips` and `compression` have one, and `filter` and `edges` are new. The settings of a picture go together through `PictureSettings`, which replaces `with_normal_green`, `EncodedImage::normal_green` and `GltfScene::normal_green`.) This record gives the next one its way: read with the asset, and added to the pack.
- An `AssetReader` that a game writes has to return `NotFound` for a file that does not exist. With another kind of error, each asset gets a line in the log.
- The setting is written by hand. The editor has no field for it.
- A change of the setting is seen when the asset is loaded the next time.

## Not decided here

- Whether the engine should guess the direction from the picture. The slopes of a map that was made from a surface fit together in one direction only, so a tool could suggest the setting.
