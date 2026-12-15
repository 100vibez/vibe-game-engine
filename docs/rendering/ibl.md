# Image-Based Lighting

The sky lights every object. Rough surfaces receive a soft, even light, and smooth ones reflect the sky. This is always on and needs no setup.

## How it works

The GPU draws the sky into cube maps when the game starts, and again when the sky changes:

| Texture | Size | Used for |
|---|---|---|
| Sky | 256 × 256 per face, or up to 1024 × 1024 for a picture | The background of a picture, and the maps below |
| Sky seen from the ground | 192 × 108, by latitude and longitude, more rows near the horizon | The background of the sky without a picture ([ADR-0074](../decisions/ADR-0074-a-table-of-the-sky-seen-from-the-ground.md)) |
| Light on matt surfaces | 32 × 32 per face | Diffuse light from all directions |
| Mirrored sky | 256 × 256 per face, 5 levels | Reflections. Higher levels are blurrier, for rougher surfaces |
| BRDF lookup table | 256 × 256 | How much of the reflection reaches the camera |

This is the split-sum approximation. The map for matt surfaces stores the average incoming light weighted by angle, so a white matte surface is about as bright as the sky that lights it.

Occlusion maps and SSAO dim this light. Shadow maps do not.

## Indirect light

By default, the sky lights every surface as if it stood in the open, also inside of buildings. Set `indirect_light` to `IndirectLight::Probes` to change that:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::IndirectLight;

let mut config = RenderConfig::default();
config.indirect_light = IndirectLight::Probes;
```

The engine then places a grid of probes in the scene. Each measures with rays how much light arrives at its place: from the sky, and from surfaces that lamps or the sun light. Closed rooms are dark without lamps, light comes in through windows, and a red wall colours the floor next to it.

A surface takes its light from the eight probes around it, each as far as it is close and sees the surface (DDGI, Majercik et al. 2019; [ADR-0097](../decisions/ADR-0097-every-probe-of-the-cell-counts.md)). A probe that sees the surface outweighs every one that does not, so the light from the far side of a wall or a floor does not come through where a probe on this side sees the surface.

- When a lamp changes, most of the indirect light follows within a few frames, and the rest within a few seconds. When nothing changes, the probes rest and cost almost nothing.
- Objects that move receive this light, but do not block or reflect it.
- Walls need a thickness. Light can pass through single sheets and through walls that are much thinner than the distance between probes.
- `AmbientLight` is added on top. Set its intensity to 0 when rooms should be dark.

## The sky

Without a `Skybox`, or with one without a picture, the sky is that of a clear day, lit by the sun of the scene: the first directional light ([Light Units and Exposure](light-units.md#the-sky)). An HDR picture of all directions (equirectangular, `.hdr`) gives a real one, and lights the scene with it:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::Skybox;

let mut scene = SceneDocument::new("Sky");
let sky = Skybox::from_picture("assets/skies/evening.hdr")
    .with_rotation(90.0)  // degrees, to the left
    .with_intensity(0.5);
scene.spawn("Sky").component("Skybox", &sky).build();
```

The middle of the picture is in the direction of -Z. `intensity` is a factor for the background and for its light: the luminance in cd/m² of a value of 1 in the picture. `Skybox::procedural()` is the sky of a clear day, where `intensity` is a factor of its light.

The path is read against the [asset root](basics.md#where-files-are-read-from). If the picture cannot be loaded, the log says so and the sky of a clear day is used.

## Limits

- The frame waits while the picture is loaded.
- A sun in the picture lights surfaces, but casts no shadow. Add a `DirectionalLight` in the same direction if it should, and use a picture without its sun.
- Only `.hdr` files are tested. Cube maps in six files cannot be used.
