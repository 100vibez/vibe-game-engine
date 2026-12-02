# Materials

A `Material` describes how a surface reacts to light. It follows the glTF metallic-roughness convention.

## Properties

| Field | Default | Meaning |
|---|---|---|
| `base_color` | White, opaque | Surface colour, with opacity in alpha |
| `metallic` | `0.0` | `0` for plastic, wood or stone; `1` for metal |
| `roughness` | `0.5` | `0` for a mirror, `1` for a matte surface |
| `emissive` | Black | Colour the surface gives off |
| `emissive_intensity` | `1.0` | Multiplies `emissive`. Values above 1 glow when bloom is on |
| `normal_scale` | `1.0` | Strength of the normal map. `0` makes it flat |
| `ao_strength` | `1.0` | Strength of the occlusion map |
| `alpha_cutoff` | None | Cuts holes where alpha is below this value |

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

An emissive surface does not light other objects. Add a light next to it for that.

## Textures

| Field | Contents | Colour space |
|---|---|---|
| `base_color_texture` | Colour, opacity in alpha | sRGB |
| `metallic_roughness_texture` | Roughness in green, metallic in blue | Linear |
| `normal_texture` | Tangent-space normals, with green pointing down (DirectX style) | Linear |
| `emissive_texture` | Emitted colour | sRGB |
| `ao_texture` | Occlusion in red. Dims indirect light only | Linear |

Each texture is multiplied by the matching value, so set `metallic` and `roughness` to `1.0` to use a metallic-roughness texture as it is.

```rust,no_run
use vibe_engine::prelude::*;

let rock = Material {
    roughness: 1.0,
    ..Default::default()
}
.with_base_color_texture("assets/textures/Rock051_1K-PNG_Color.png")
.with_normal_texture("assets/textures/Rock051_1K-PNG_NormalDX.png");
```

Paths are relative to the working directory. Textures are loaded when they are first drawn and then kept. A texture that cannot be loaded is reported in the log, and the material is drawn as if that texture were white or flat.

glTF files and many texture packs use the opposite direction for green in normal maps, often marked `NormalGL`. With those, bumps are lit from the wrong side for now. Use the `NormalDX` version if there is one.

Textures have no mipmaps yet, so detailed ones can shimmer in the distance.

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

Transparent objects are sorted from back to front by their centres. Large or intersecting ones can be drawn in the wrong order. They cast no shadows, and SSAO and SSR ignore them.

Materials with an `alpha_cutoff` cast the shadow of the whole mesh, without the holes.
