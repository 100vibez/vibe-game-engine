# Image-Based Lighting

The sky lights every object. Rough surfaces receive a soft, even light, and smooth ones reflect the sky. This is always on and needs no setup.

## How it works

When the renderer starts, it computes three textures on the GPU from a built-in sky gradient:

| Texture | Size | Used for |
|---|---|---|
| Irradiance cube map | 32 × 32 per face | Diffuse light from all directions |
| Prefiltered cube map | 128 × 128 per face, 5 mip levels | Reflections. Higher levels are blurrier, for rougher surfaces |
| BRDF lookup table | 256 × 256 | How much of the reflection reaches the camera |

This is the split-sum approximation. The irradiance map stores the average incoming light weighted by angle, so a white matte surface is about as bright as the sky that lights it.

Occlusion maps and SSAO dim this light. Shadow maps do not.

## Indirect light

By default, the sky lights every surface as if it stood in the open, also inside of buildings. Turn on `indirect_light` to change that:

```rust,no_run
use vibe_engine::prelude::*;

let mut config = RenderPipelineConfig::default();
config.features.indirect_light = true;
```

The engine then places a grid of probes in the scene. Each measures with rays how much light arrives at its place: from the sky, and from surfaces that lamps or the sun light. Closed rooms are dark without lamps, light comes in through windows, and a red wall colours the floor next to it.

- When a lamp changes, most of the indirect light follows within a few frames, and the rest within a few seconds. When nothing changes, the probes rest and cost almost nothing.
- Objects that move receive this light, but do not block or reflect it.
- Walls need a thickness. Light can pass through single sheets and through walls that are much thinner than the distance between probes.
- `AmbientLight` is added on top. Set its intensity to 0 when rooms should be dark.

## The sky

Add a `Skybox` to change how bright the sky looks:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::skybox::Skybox;

let mut scene = SceneDocument::new("Sky");
let sky = Skybox::procedural().with_intensity(0.5);
scene.spawn("Sky").component("Skybox", &sky).build();
```

`intensity` only changes the visible background. The light that objects receive stays the same.

## Limits

- The sky is always the built-in gradient. Cube maps and HDR images cannot be used yet, neither as a background nor for lighting.
- The colours used for lighting differ slightly from those of the visible sky.
