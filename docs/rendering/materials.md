# Materials

A `Material` describes how a surface reacts to light. It follows the glTF metallic-roughness convention.

Compare shading and transparency in the [Feature Matrix](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#materials).

## Properties

| Field | Default | Meaning |
|---|---|---|
| `base_color` | White, opaque | Surface colour, with opacity in alpha. After texture and tint, each linear RGB channel stops at 1 before lighting, even without a tint, so use `emissive` for light the surface gives off |
| `metallic` | `0.0` | `0` for plastic, wood or stone; `1` for metal |
| `roughness` | `0.5` | `0` for a mirror, `1` for a matte surface |
| `clearcoat` | `0.0` | How much of a [clear layer](#a-clear-coat) lies over the surface, as on the paint of a car |
| `clearcoat_roughness` | `0.0` | Roughness of that layer |
| `emissive` | Black | Colour the surface gives off |
| `emissive_intensity` | `1.0` | Multiplies `emissive` to give [luminance in cd/m²](light-units.md#units). [Bloom](post-processing.md#bloom) spreads light at every brightness by default |
| `normal_scale` | `1.0` | Strength of the normal map. `0` makes it flat |
| `ao_strength` | `1.0` | Strength of the occlusion map |
| `alpha_cutoff` | None | Cuts holes where alpha is below this value |
| `hide_repeats` | `false` | Hides that the textures repeat, for plaster, earth, grass and concrete ([below](#hiding-the-repeats-of-a-texture)) |
| `curvature_widens_highlights` | `false` | Widens the highlight where the surface bends fast from one pixel to the next, so that small or far curved objects do not sparkle. Smooth curved surfaces get a little blurrier |
| `skip_screen_reflections` | `false` | Leaves the surface out of the [reflections of the screen](#leaving-a-surface-out-of-screen-reflections) |

```rust,no_run
use vibe_engine::prelude::*;

let gold = Material {
    base_color: Vec4::new(1.0, 0.77, 0.34, 1.0),
    metallic: 1.0,
    roughness: 0.2,
    ..Default::default()
};

let lamp = Material {
    emissive: Vec3::new(1.0, 0.8, 0.5),
    emissive_intensity: 8.0,
    ..Default::default()
};
```

An emissive surface lights other objects only with `indirect_light`, and then with all the light that it gives off, whatever its size ([Surfaces that glow](ibl.md#surfaces-that-glow)). It throws no shadows. Add a light next to it for that.

## A clear coat

The paint of a car, varnished wood and a glazed pot have a clear layer over their colour. It reflects a second highlight, sharp and without a colour, and a faint image of the surroundings, while the surface under it keeps its own roughness ([REQ-RND-152](../requirements/rendering/REQ-RND-152.md), [ADR-0223](../decisions/ADR-0223-a-clear-coat-over-a-material.md)).

```rust,no_run
use vibe_engine::prelude::*;

let paint = Material {
    base_color: Vec4::new(0.5, 0.02, 0.02, 1.0),
    metallic: 0.6,
    roughness: 0.4,
    clearcoat: 1.0,
    clearcoat_roughness: 0.05,
    ..Default::default()
};
```

- The layer is as clear as glass: it reflects 4 % of the light seen from the front, and nearly all of it at a grazing angle. What it reflects does not reach the surface below.
- A normal map does not reach the layer: flakes and grain lie under it. Only how open the sky is to the layer is taken from the surface.
- `config.clear_coat` says how much of it is drawn: `ClearCoat::Layer`, the default, `ClearCoat::SunAndSky`, in which lamps and the reflections on the screen have no part, or `ClearCoat::None`. In the settings of a project it is `clear_coat`, with a quality.
- With `Surface::Forward` the reflections on the screen serve the surface under the layer, and the layer mirrors the sky and the reflection probes. They lose what the layer reflects.
- A scene does not pay for it until its first material with such a layer. From then on the frame keeps the shaders of the layer, also when the material goes again.

## Textures

| Field | Contents | Colour space |
|---|---|---|
| `base_color_texture` | Colour, opacity in alpha | sRGB |
| `metallic_roughness_texture` | Roughness in green, metallic in blue | Linear |
| `normal_texture` | Tangent-space normals, with green pointing up as in glTF (OpenGL style) | Linear |
| `emissive_texture` | Emitted colour | sRGB |
| `ao_texture` | Occlusion in red. Dims indirect light only | Linear |

Each texture is multiplied by the matching value, so set `metallic` and `roughness` to `1.0` to use a metallic-roughness texture as it is.

A material with a normal map and a metallic-roughness texture gets a rougher metallic-roughness texture in its smaller sizes: as much rougher as the directions of the normal map differ under each of its texels. Seen from afar, the surface then keeps the brightness of its bumps and does not sparkle. This needs the normal map to be at least as large as the metallic-roughness texture, with the same texture coordinates, and is exact when `roughness` and `normal_scale` are `1.0`. Otherwise the texture stays as it is, and the log says why.

```rust,no_run
use vibe_engine::prelude::*;

let rock = Material {
    roughness: 1.0,
    ..Default::default()
}
.with_base_color_texture("assets/textures/Rock051_1K-PNG_Color.png")
.with_normal_texture("assets/textures/Rock051_1K-PNG_NormalGL.png");
```

Paths are read against the [asset root](basics.md#where-files-are-read-from). When an entity names a texture, [background loading](basics.md#whether-an-asset-is-loaded) starts. The material uses the default texture until the new one is ready. A texture that cannot be loaded is reported in the log, and the material is drawn as if that texture were white or flat.

If a texture pack has two versions of a normal map, use the one marked `NormalGL`. With `NormalDX`, bumps are lit from the wrong side.

### Textures at their size in metres

A material places its textures by the texture coordinates of the mesh, which go once over each face of a primitive. A box that is scaled to a floor of 17 by 31 metres would show one picture stretched over it. Two fields change that ([REQ-RND-046](../requirements/rendering/REQ-RND-046.md)):

| Field | Default | Meaning |
|---|---|---|
| `texture_mapping` | `Mesh` | `Mesh`: by the texture coordinates of the mesh. `Box`: by the position in metres on each face of the object. `Ground` uses the same coordinates and adds subtle grain without an image (ADR-0155) |
| `uv_scale` | `[1.0, 1.0]` | How many times the textures repeat over one unit of their coordinates, across and down: over the coordinates of the mesh with `Mesh`, over one metre with `Box` |

With `Box`, each face shows the textures in the plane of the two axes of the object nearest to it, measured in metres along them, so every face of a scaled box shows them at the same size. On the sides, up in the picture is up along the object. The textures move with the object. A picture that shows 2.5 metres of concrete has `uv_scale` 0.4:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::TextureMapping;

let floor = Material {
    texture_mapping: TextureMapping::Box,
    uv_scale: Vec2::splat(0.4),
    ..Default::default()
}
.with_base_color_texture("Content/Concrete/concrete_diff.jpg");
```

`Box` is for meshes with flat faces: boxes, planes, walls. A face is placed by the normals of its corners, so on a round mesh the faces between two directions are stretched. The editor offers both in the Inspector of a material.

A floor of kilometres can be one cube: the engine draws a built-in shape in triangles of at most 128 m, because some graphics cards place a pixel on a longer triangle so inexactly that its texture moves when the camera turns ([REQ-RND-120](../requirements/rendering/REQ-RND-120.md) has the limits). A model from a file is not divided, so give a large model triangles of no more than about a hundred metres.

### Ground in layers

One picture for a long bank is a smear from close by. A material of a glTF file can name scans of ground that repeat, and a mask that says where each lies ([REQ-RND-167](../requirements/rendering/REQ-RND-167.md), [ADR-0235](../decisions/ADR-0235-layers-of-ground-only-in-the-g-buffer.md)). Near the camera the layers are drawn, and far away the baked maps of the material. It is written in the `extras` of the material, with the numbers of textures of the file:

```json
"extras": { "layers": {
  "mask": 10,
  "channels": [0, 1, 1, 1],
  "tone": 1.0,
  "set": [
    { "colour": 11, "detail": 12, "metres": 2.0 },
    { "colour": 13, "detail": 14, "metres": 2.0 }
  ]
} }
```

- **The mask** lies on the first set of coordinates. Its red, green, blue and alpha say how much there is of the four layers in `channels`, which count from 0 in `set`. A mesh with fewer layers names one of them more than once and leaves that channel at 0.
- **The second set of coordinates counts metres.** `metres` is what one repeat of a layer covers.
- **The colour** has the height of the ground in its alpha. Where layers meet, the higher one lies on top.
- **The detail** has X and Y of the normal in red and green (green points up), the roughness in blue and the occlusion in alpha.
- **`tone`** is how much of the broad colour of the baked map the layers take. At 1, the default, they fit to the bake, and at 0 they have the colours of their pictures.
- All colours of a set have one size, and all details as well.

`RenderConfig::ground_layers`, "Ground layers" in the settings of a project, says how far the layers reach and how many of them a pixel mixes.

### Leaving a surface out of screen reflections

Screen-space reflections search for every pixel that is smooth enough, and a surface that fills much of the picture costs time even where its reflection is hardly seen. With `skip_screen_reflections` no search is made for the surface ([REQ-RND-175](../requirements/rendering/REQ-RND-175.md)). It keeps its gloss in the light and the reflection of the sky and of [reflection probes](ibl.md), and other surfaces still mirror it. The quality level Ultra searches for it all the same. In the Inspector it is "Skip Screen Reflections".

- **For:** small leaves, and rough walls and rock on which nobody looks for a mirror image.
- **Not for:** flat smooth surfaces close under something else. The search is also what finds that something hides the sky from them, so without it they can shine like open sky.

A material of a glTF file says it in its `extras`:

```json
{ "name": "rock", "extras": { "screen_reflections": false } }
```

### Hiding the repeats of a texture

On a long wall the same stain comes back every metre. With `hide_repeats` the material mixes copies of its textures with other offsets, so that no mark comes back in rows ([REQ-RND-085](../requirements/rendering/REQ-RND-085.md), [ADR-0192](../decisions/ADR-0192-a-material-hides-the-repeats-of-its-textures.md)). The size and the direction of the grain stay, and all textures of the material stay together. In the Inspector it is "Hide Repeats".

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::TextureMapping;

let plaster = Material {
    texture_mapping: TextureMapping::Box,
    hide_repeats: true,
    ..Default::default()
}
.with_base_color_texture("Content/Plaster/plaster_diff.jpg");
```

- **For:** plaster, earth, grass, sand, concrete, rough rock.
- **Not for:** bricks, tiles, planks and everything else with lines that have to meet. They would break where two copies meet.
- **Not for pieces that join, either:** each object has a pattern of its own. Two pieces of a wall or a floor whose textures ran on from one to the other show a cut at the joint, and pieces of the same size show the same pattern. Make such a wall one object, or hide the joint.
- **What it costs:** where copies meet, about a tenth of the surface, fine detail gets softer, and a pixel reads a texture up to three times. Turn it on where the repeats can be seen, not everywhere.
- **Where it has no effect:** on a material with an `alpha_cutoff`, even `0`, or an opacity below 1, and on one of whose textures the [settings of the picture](#how-a-picture-is-read-and-kept) ask for `"clamp"`, for `"nearest"` or for no smaller versions. While a texture is still loading, the material is drawn with its repeats.
- Models with the materials of their file do not have it. The view "Unlit" of the editor and light that bounces show the textures with their repeats.

### Normal maps with green pointing down

When only the other version exists, say so in the `.vmeta` file beside the picture. It has the name of the picture with `.vmeta` after it, for example `wall_normal.png.vmeta`:

```json
{
  "schema_version": 1,
  "guid": "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1",
  "type": "texture2d",
  "import": {
    "normal_green": "down"
  }
}
```

The editor makes this file for every asset of a project; add the line `normal_green` to the one that is there, and keep its GUID. For pictures inside a model (`.glb`), the setting goes into the file beside the model. A picture next to a model has its own.

The setting is read when the asset is loaded. A file that is not valid is reported in the log, and the picture is drawn as if green pointed up. A pack gets the file together with the picture.

### How a picture is read and kept

Five more settings go into `import` of the same file. This is how pixel art is set:

```json
  "import": {
    "filter": "nearest",
    "edges": "clamp",
    "generate_mips": false,
    "compression": "none"
  }
```

| Setting | Values, the first without the setting | Meaning |
|---|---|---|
| `filter` | `"linear"`, `"nearest"` | Between two pixels of the picture: a mix of them, or the nearest one. With `"nearest"`, an enlarged picture has hard edges |
| `edges` | `"repeat"`, `"clamp"` | Outside the picture: the picture again, or the colour of its edge |
| `generate_mips` | `true`, `false` | Whether the picture has smaller versions for the distance. Without them, a picture that is drawn much smaller than it is flickers when the camera moves |
| `compression` | `"blocks"`, `"none"` | Compressed in the memory of the GPU, or with the exact colours of the file and up to four times the memory |
| `normal_bits` | `"file"`, `"eight"` | For a picture that is used as a normal map: as many bits for each channel as the file has, or 8 |

Each setting can be left out. They are for one picture: two textures of one material can have different ones. As with `normal_green`, those beside a `.glb` are for the pictures inside it, and a value that is not known is reported in the log with the name of the file, which is then not used at all.

`"blocks"` is not a promise: a GPU that cannot read the formats, or `TextureCompression::Off`, leaves the textures uncompressed.

### Normal maps of gentle surfaces

Save the normal map of a nearly flat and shiny surface, such as calm water or polished metal, as a file with 16 bits for each channel. With 8 bits such a surface has only a few directions, and a highlight on it shows them as lines. The engine keeps the 16 bits of the file. Such a map is not compressed: it needs four bytes for each pixel, about 22 MB at 2,048 x 2,048 with its smaller sizes, where a compressed map needs about 6 MB. When such a map is made, the log names it and its memory. A file with 16 bits that holds only values of 8 bits, as some programs write them, is taken as a file with 8 bits.

For a map that has 16 bits and does not need them, put `"normal_bits": "eight"` into `import` of its `.vmeta` file. It is then cut to 8 bits and compressed like every other normal map.

A device without a texture format of whole numbers with 16 bits, and every browser, keeps the map as floats of 16 bits. They hold the direction with its sign, which makes them finest where a surface is level, and a highlight is as smooth with them as with the numbers. To see on a desktop what a browser shows, set `fine_normals` of `TextureSettings` to `FineNormals::Floats`.

### Mipmaps and compression

Smaller versions of a texture (mipmaps) are created when it is loaded, so detailed textures blend smoothly in the distance.

Textures are compressed by default: colour and emissive textures to BC7, normal and metallic-roughness textures to BC5, and occlusion to BC4. They need up to four times less memory. Each image is compressed once, and the result is kept in `.vibe/Cache/textures` in the folder in which the game runs. That folder can be deleted at any time. On a GPU that cannot read these formats, textures stay uncompressed.

`Game::textures` takes a `TextureSettings` from `vibe_engine::render`. Its `compression` chooses the encoder, or `TextureCompression::Off`, and its `folder` the place of the kept results, or `None` to compress again at each start.

## Materials of models

A model whose entity has no `Material` uses the materials of its `.gltf` or `.glb` file:

- base colour, metallic, roughness and emissive values
- base colour, metallic-roughness, normal, occlusion and emissive textures, with the normal scale and the occlusion strength
- whether both sides are visible (`doubleSided`)
- the transparency mode (`alphaMode`): solid, with holes, or blended. Alpha has no effect on a solid material

Images can be inside the file or next to it, as PNG or JPEG. An image that cannot be loaded is reported in the log, and the part is drawn without it.

Parts with the same material are drawn together. Thin glass takes three draws for each visible batch, one per colour channel.

For a thin pane, use `KHR_materials_transmission` ([REQ-RND-081](../requirements/rendering/REQ-RND-081.md)). Its factor times the linear red channel of the transmission picture gives the fraction passing through. Without that picture the factor stands alone. The base colour tints the light behind the pane. Coverage still follows the transparency mode. A fully covered pane can pass light, and its own glow stays bright. Use a nonmetallic material. Roughness changes the reflection but does not blur the view through the glass. This approximation has no refraction or thickness.

A positive transmission factor draws the part in the transparent pass, even with `OPAQUE` or `MASK`. Both faces draw. Selecting `Transparent::None` hides the part. It casts no shadow and contributes no geometry or glow to indirect light or reflection probes. The light of the fog and air in front of the pane is counted once.

When a material uses both emission and transmission pictures, prepare them at the same size and with the same sampling settings. The renderer combines the two, using the transmission picture's settings and the emission picture's size. An explicit `Material` on the entity replaces the file material, including transmission.

`KHR_materials_clearcoat` gives a part [a clear coat](#a-clear-coat): its two factors, and one picture that holds the factor of the coat in red and that of its roughness in green. A file that names two different pictures for them, one picture in two places, or a picture for one of them only is drawn with the factors alone, and a normal map of the coat is not read; the build of a pack names both. The picture and the occlusion picture share one texture, of the size of the one with more pixels, with the sampling settings of the picture of the coat. Both pictures must lie on the mesh in the same way; if they do not, the picture of the coat is left out, and the log names it.

Vibe reads `KHR_materials_emissive_strength` for [emissive materials](light-units.md). Each texture lies where the file puts it: on the first or the second set of texture coordinates of the mesh, with the offset, rotation and scale of `KHR_texture_transform`. A mesh carries two texture coordinates for the textures of its material: that of the base colour, and one more for the maps that lie otherwise, such as an occlusion map on the second set or a normal map that repeats. A map that would need a third is left out, and the log names it. The samplers of the file (its filters, and whether a texture repeats) are not read either: the settings beside the model say it for all pictures inside it. In a running game, a model using its own materials appears once its meshes and textures are ready. Other objects continue to draw [while it loads](basics.md#whether-an-asset-is-loaded).

## Leaves, paper and cloth: light through thin things

A leaf between the camera and the sun is bright: part of the light passes through it and leaves on the other side, in the colour of the leaf. A model file says so for a material with `KHR_materials_diffuse_transmission`: a factor for how much passes, a colour, and a picture for each ([REQ-RND-154](../requirements/rendering/REQ-RND-154.md), [ADR-0225](../decisions/ADR-0225-light-through-thin-surfaces-in-the-place-of-the-emission.md)). The side that faces away from a light then gets the share of the light that arrives on the other side, with the shadow of the sun or of the lamp. Give the material two sides, since a leaf is seen from both.

![A plant in a pot against a low sun, twice: with dark leaves, and with leaves that the sun lights from behind](images/light-through-leaves.jpg)

*The same plant against a low sun: without the light through its leaves, and with it.*

- **One picture.** If the file has a picture for the colour and one for the factor, they must be one texture that lies on the mesh in one way. Otherwise the picture of the colour is used, and the log names the other.
- **No glow and no glass.** A material with an emission, or one of clear glass, keeps that and passes no light to its far side. The log says so.
- **The shadow stays dark.** A thin surface throws the same shadow as any other, and bounced light does not pass through it.
- **How much is drawn** is a choice of the project, `light_through` in its [render choices](overview.md): `Off` draws a thin material like any other, `Low` passes the sun and the other directional lights, and every quality above also the lamps and the light of the sky. It is set in the file of the project; the settings table of the editor does not show it yet. In code it is `RenderConfig::light_through`.

A material that cuts holes with a cutoff keeps its shape in the distance: the smaller sizes of its colour picture are made so that they cover what the full size covers, and the tips of leaves do not drop out far away. A pattern that is finer than the texels of a smaller size, such as blades one texel wide at an even spacing, cannot be kept by that size: it is drawn whole there if it covers half or more, and not at all otherwise. This is done for the materials of models when their pictures are prepared, and costs nothing in a frame.

![Rows of plants seen from afar, twice: with thin fronds that fall apart into dots, and with fronds that keep their shape](images/cutouts-in-the-distance.jpg)

*Rows of the plant from 15 m, enlarged twice, with the light through the leaves off: above, the fronds as plain smaller sizes draw them; below, with their coverage kept.*

## A tint for each placed model

A wood of a few tree models looks like copies when every tree has the same colours. `Tint` on the entity of a model multiplies the colours of all of its parts ([REQ-RND-172](../requirements/rendering/REQ-RND-172.md)):

```json
"Mesh": { "source": { "Asset": "models/oak.glb" } },
"Tint": { "color": [0.95, 0.9, 0.7] }
```

The three numbers are linear, and white changes nothing. A number above 1 makes the colour brighter than that of the material. After texture and tint, each linear RGB channel stops at 1 before lighting, even without a tint, so use `emissive` for light the surface gives off ([ADR-0237](../decisions/ADR-0237-a-tint-beside-the-mesh-that-ends-at-white.md)). **A surface whose colour is above 1 loses what is above it, even without a tint:** it looks as if the colour were 1. This holds for solid and transparent surfaces, for what metal reflects, for light patterned ground, for level water, and for text that the scene lights. To make something shine, give the material an `emissive`, or let the text shine on its own (`TextInWorld::shining`). The light through a leaf takes the tint too, and so does the light that the model bounces. The emission and the transparency stay. The model keeps its materials, which a `Material` on the entity would replace. Placements that differ only in their tint are still drawn together, so a tint for each tree costs no draws.

## Looks: light in bands

A cartoon game lights its things in a few flat values. The scene names its looks on one entity, and a material chooses one by name (REQ-RND-144, REQ-RND-147, [ADR-0218](../decisions/ADR-0218-looks-of-surfaces.md)).

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{BandEdge, SurfaceLook, SurfaceLooks};

let paint = SurfaceLook {
    // Three bands: the borders lie where the surface turns away from the light, and half way.
    edges: vec![BandEdge { at: 0.0, soft: 0.02 }, BandEdge { at: 0.5, soft: 0.02 }],
    // A warm middle band, and blue shadows.
    tints: vec![Vec3::ONE, Vec3::new(1.0, 0.9, 0.8), Vec3::ONE],
    shade: Vec3::new(0.6, 0.7, 1.2),
    cast: Vec3::new(0.6, 0.7, 1.2),
    ..SurfaceLook::named("paint")
};
let looks = SurfaceLooks { looks: vec![paint], default_look: None };
let body = Material { look: Some("paint".to_owned()), ..Material::from_rgb(0.8, 0.2, 0.1) };
```

| Setting | Range | Default | Meaning |
|---|---|---|---|
| `edges` | 1 or 2, each `at` −1 to 1 and `soft` 0 to 1 | one edge, `at` 0, `soft` 0.05 | Where a band ends, as the cosine of the angle to the light, and the width of the blend there |
| `levels` | one for each band, 0 to 1 | 0 and 1; with two edges 0, 0.5, 1 | The share of the light's full strength in the band. Keep the lowest at 0 |
| `tints` | one colour for each band | white | Multiplies the direct light of the band |
| `cast_soft` | 0 to 1 | 0.25 | The width of the border of a cast shadow, as a share of its width without the look |
| `shade` | colour | white | Multiplies bounced and ambient light on the side turned away from the sun |
| `cast` | colour | white | The same in a cast shadow |
| `bands` | true or false | true | `false`: the surfaces are lit as without a look, and the look only carries its `air` |
| `air` | `depth` and, optionally, `away`: three numbers from 0 | none | The optical depth of the air that the surfaces stand for beyond their distance, for red, green and blue (REQ-RND-160). The fog of the scene counts it with that of the distance; `away` is the depth where the surface is seen away from the sun, in [fog with a second colour](post-processing.md#fog-by-a-curve-of-distance). Without fog it does nothing |

- A scene holds at most 15 looks. `default_look` names the look of materials that name none.
- The highlight of a surface, the fall of a lamp's light with distance, fog and the air are not changed, apart from the `air` of the look. A metal keeps its highlight.
- The colours of shadows multiply the light that is there. A scene without a sun has none, and a dark room stays dark.
- A scene without looks is drawn exactly as before, and a surface without a look beside a banded one too.

## Transparency

| Material | Result |
|---|---|
| `alpha_cutoff` is set | Each pixel is either solid or a hole. Good for leaves and fences |
| `base_color` alpha is below 1 | Blended with what is behind it. Good for glass |
| Otherwise | Opaque |

```rust,no_run
use vibe_engine::prelude::*;

let glass = Material {
    base_color: Vec4::new(0.8, 0.9, 1.0, 0.3),
    roughness: 0.1,
    ..Default::default()
};

let leaves = Material::default()
    .with_base_color_texture("assets/textures/leaves.png")
    .with_alpha_cutoff(0.5);
```

Transparent objects, and the parts of a model, are drawn from back to front by the depth of their centres along the direction in which the camera looks ([REQ-RND-040](../requirements/rendering/REQ-RND-040.md)). Of two at the same depth, the one whose entity was made later is in front, as long as no entity was removed before; give them different depths when it matters. Large or intersecting objects can be drawn in the wrong order. They cast no shadows, and SSAO and SSR ignore them.

The shadow of a material with an `alpha_cutoff` has the same holes.
