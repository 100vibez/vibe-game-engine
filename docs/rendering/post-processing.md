# Post-Processing

These effects are applied to the whole image. Each is off by default, except tone mapping.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::QualityTier;

let mut config = RenderPipelineConfig::default();
config.features.ssao = true;
config.features.ssr = true;
config.features.bloom = true;
config.features.taa = true;
config.quality.ssr = QualityTier::High;
config.output.tonemapping = Tonemapping::ACES;
config.output.exposure = 0.5;
```

## SSAO

Screen-space ambient occlusion darkens corners and crevices, where less light from the surroundings arrives. It runs before objects are shaded and dims only indirect light, so directly lit surfaces stay bright.

| Tier | Samples | Radius |
|---|---|---|
| `Low` | 8 | 0.3 |
| `Medium` | 16 | 0.5 |
| `High`, `Ultra` | 32 | 0.75 |

It is computed for a quarter of the pixels, smoothed, and brought to the full resolution. Each pixel takes the results of its own surface, so edges stay sharp.

## SSR

Screen-space reflections show other objects in smooth surfaces. Where a reflected ray hits something visible, the reflection of the sky is replaced with it. Its strength and tint follow the material and the viewing angle: metals tint reflections with their colour, and plastic reflects weakly.

| Tier | Steps | Resolution | Highest roughness |
|---|---|---|---|
| `Low` | 32 | Half | 0.3 |
| `Medium` | 64 | Half | 0.5 |
| `High` | 96 | Full | 0.6 |
| `Ultra` | 128 | Full | 0.7 |

Only objects on screen can be reflected, and only the side that faces the camera. Reflections fade out near the edges of the screen. Their outlines can look slightly jagged.

## Bloom

Parts of the image brighter than 1.0 spread a soft glow over their surroundings. Raise a material's `emissive_intensity` to make it glow. The threshold, strength and size cannot be changed through `RenderPipelineConfig` yet.

## Tone mapping and exposure

Tone mapping converts HDR colours to what a display can show. It always runs.

| Value | Curve |
|---|---|
| `Tonemapping::ACES` | Filmic, with strong contrast. The default |
| `Tonemapping::Filmic` | The Uncharted 2 curve |
| `Tonemapping::Reinhard` | Soft, with lower contrast |
| `Tonemapping::None` | Cuts off everything above 1.0 |
| `Tonemapping::AgX` | Not implemented yet; uses ACES |

`exposure` is in stops and is applied first: `1.0` doubles the brightness and `-1.0` halves it. There is no automatic exposure.

## Anti-aliasing

| | FXAA | TAA |
|---|---|---|
| Method | Blurs edges in the finished image | Combines several slightly shifted frames |
| Thin lines and small details | Can break up | Smooth |
| Moving camera | No side effects | Follows the motion |
| Moving objects | No side effects | Can leave a trail |

TAA knows how the camera moved, but not how objects moved. If both are enabled, TAA is used.

## Fog

Fog is part of the scene, not of the pipeline configuration. Add it to any entity:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::{FogMode, FogSettings};

let mut scene = SceneDocument::new("Fog");
let fog = FogSettings {
    enabled: true,
    mode: FogMode::ExponentialSquared,
    color: [0.7, 0.8, 0.9],
    density: 0.02,
    height_falloff: 0.1, // thinner with height; 0 is the same everywhere
    base_height: 0.0,
    ..Default::default()
};
scene.spawn("Fog").component("FogSettings", &fog).build();
```

`FogMode::Linear` uses `start` and `end` instead of `density`. Fog covers objects but not the sky, so choose a fog colour close to the horizon.

## Debug views

| `VIBE_DEBUG_MODE` | Shows |
|---|---|
| `depth` | Distance from the camera. Near is bright |
| `hiz` | Depth pyramid used by SSR. Choose the level with `VIBE_DEBUG_HIZ_MIP` |
| `overdraw` | How many surfaces cover each pixel, including hidden ones |
| `shadow_cascades` | Which shadow cascade each pixel uses |
| `shadow_atlas` | The directional shadow maps |

The same views are available as `config.debug.mode`. The other values of `DebugVisualization` are not implemented.
