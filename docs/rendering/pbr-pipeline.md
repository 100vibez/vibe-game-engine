# PBR Pipeline

Forward and deferred shading use the Cook-Torrance model and the metallic-roughness workflow of glTF. Both use `shaders/surface/shared.wgsl`, with entry points in `forward.wgsl` and `deferred.wgsl`. See the [Feature Matrix](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#light-sources) for lighting options.

## Shading model

For each light, the shader adds a diffuse and a specular part:

- **Diffuse:** Lambert, `albedo / π`, for the light that is not reflected. Metals have none.
- **Specular:** GGX distribution, height-correlated Smith term, and Schlick's Fresnel approximation. Light that is reflected more than once between the facets of a rough surface is added, so that rough metals do not become too dark.
- **Reflectance at normal incidence (F0):** 0.04 for non-metals and the base colour for metals.

To this it adds light from the sky (see [Image-Based Lighting](ibl.md)), ambient light and the material's own emission, and then applies fog. The result is HDR; tone mapping converts it for the display.

## Lights

The example uses a dim sun of 2 lux and lamps rated in candela. For daylight, adjust both the sun and the camera as shown in [Light Units and Exposure](light-units.md).

| Component | Limit | Range | Casts shadows |
|---|---|---|---|
| `DirectionalLight` | 4 | Unlimited | The first one with shadows enabled |
| `PointLight` | None | `range` | Yes |
| `SpotLight` | None | `range` | Yes |
| `AmbientLight` | 1 | Everywhere | No |

Directional lights over the limit are ignored. Point and spot lights are sorted into blocks of the view, and a pixel only looks at those that can reach it. What costs time is therefore how many lights overlap, so keep `range` as small as the light needs.

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Lights");

let sun = DirectionalLight::new(Vec3::new(-0.5, -1.0, -0.3), Vec3::new(1.0, 0.95, 0.85))
    .with_intensity(2.0);
scene.spawn("Sun").component("DirectionalLight", &sun).build();

// Colour, then range
let lamp = PointLight::new(Vec3::new(1.0, 0.6, 0.3), 8.0).with_intensity(10.0);
scene
    .spawn("Lamp")
    .position(0.0, 3.0, 0.0)
    .component("PointLight", &lamp)
    .build();

// Direction, colour, range, and half of the cone's angle in radians
let spot = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 12.0, 0.5).with_intensity(20.0);
scene
    .spawn("Spot")
    .position(4.0, 5.0, 0.0)
    .component("SpotLight", &spot)
    .build();

let ambient = AmbientLight {
    color: Vec3::new(0.6, 0.7, 1.0),
    intensity: 0.2,
};
scene.spawn("Ambient").component("AmbientLight", &ambient).build();
```

The direction of a light is relative to its entity, so a light turns with the object it is attached to. See [Rendering Basics](basics.md#parents-and-children).

Point and spot lights fade with the square of the distance and reach zero at `range`.

If a scene has no directional, point or spot light, the renderer adds a default sun. If it has no ambient light, it adds a dim grey one.

## Bind groups

| Group | Contents |
|---|---|
| 0 | Camera |
| 1 | Lights |
| 2 | Object transform and material values |
| 3 | Directional shadow maps and contact shadows |
| 4 | Material textures |
| 5 | Sky light |
| 6 | Fog, ambient occlusion, lamp shadows, the probe grid, air volume, reflection probes, probe volumes and their sampled light, depending on the selected features |

The deferred light pass uses the same groups, except two. Group 2 holds the surface of each pixel that the G-buffer pass has drawn, and group 4 is not used.
