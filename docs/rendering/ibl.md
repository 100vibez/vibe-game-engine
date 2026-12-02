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
- The shader assumes one more mip level than the prefiltered map has, so medium rough surfaces look a little blurrier than they should.
