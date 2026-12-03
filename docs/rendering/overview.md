# Rendering Overview

Vibe draws scenes with a physically based forward renderer built on `wgpu`. A game chooses which effects to use through `RenderPipelineConfig`. The renderer then builds a list of GPU passes that contains only what is needed.

This guide describes what the engine does today. For a list of every feature with the test that proves it, and for known gaps, see [`devlog/status/rendering.md`](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/status/rendering.md).

## A first scene

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut scene = SceneDocument::new("First scene");

    scene
        .spawn_camera()
        .position(0.0, 3.0, 8.0)
        .looking_at(Vec3::ZERO)
        .build();

    let sun = DirectionalLight::new(Vec3::new(-0.5, -1.0, -0.3), Vec3::ONE)
        .with_intensity(2.0)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();

    scene
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(Material::from_rgb(0.5, 0.5, 0.5))
        .build();
    scene
        .spawn_cube()
        .position(0.0, 0.5, 0.0)
        .material(Material::red())
        .build();

    let mut config = RenderPipelineConfig::default();
    config.features.shadows = true;
    config.features.fxaa = true;

    Game::new()
        .title("First scene")
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}
```

## Choosing effects

Every effect is off by default. Turn on what the game needs in `config.features`:

| Field | Effect |
|---|---|
| `shadows` | Shadow maps for lights that cast shadows |
| `contact_shadows` | Short shadows where objects touch. Needs `shadows` |
| `ssao` | Darkens corners and crevices |
| `ssr` | Reflects objects that are visible on screen |
| `bloom` | Glow around very bright areas |
| `taa` | Temporal anti-aliasing |
| `fxaa` | Fast anti-aliasing. Ignored when `taa` is on |

`gpu_culling` exists but has no effect yet.

Some effects have a quality tier (`Low`, `Medium`, `High` or `Ultra`) in `config.quality`:

| Field | Default | Changes |
|---|---|---|
| `shadows` | `High` | Shadow map size, number of cascades, distance and softness |
| `ssao` | `Medium` | Number of samples and radius |
| `ssr` | `Medium` | Number of steps, resolution, and how rough a reflective surface can be |

`quality.post_process` exists but has no effect yet.

`config.output` controls the final image:

| Field | Default | Meaning |
|---|---|---|
| `scale` | `1.0` | Size of the rendered image relative to the window |
| `tonemapping` | `Tonemapping::ACES` | Curve that converts HDR colours for the display |
| `exposure` | `0.0` | Brightness in stops. `1.0` is twice as bright |

`output.hdr`, `output.target_format`, `temporal` and the `Deferred` and `Hybrid` templates are accepted but have no effect yet.

## Changing settings while the game runs

The configuration is a resource. Systems can change it, and the next frame uses the new values:

```rust,no_run
use vibe_engine::prelude::*;

fn brighten(keyboard: Res<Keyboard>, mut config: ResMut<RenderPipelineConfigResource>) {
    if keyboard.just_pressed(KeyCode::E) {
        let mut new_config = config.config().clone();
        new_config.output.exposure += 0.5;
        config.set(new_config);
    }
}
```

Changing `tonemapping` or `exposure` is cheap. Any other change rebuilds the passes, which can cause a visible pause.

## Order of passes

1. Shadow maps: directional light cascades, then point and spot lights
2. Depth. If SSAO or SSR is on, this pass also stores normals, roughness and reflectance
3. Motion vectors, if TAA is on
4. Depth pyramid, if SSR, SSAO or contact shadows need it
5. SSAO
6. Sky
7. Opaque objects
8. Transparent objects, from back to front
9. SSR
10. Bloom
11. Tone mapping
12. FXAA or TAA

Passes 6 to 10 work on an HDR image in `Rgba16Float`. Tone mapping converts it for the display.

## Further reading

- [Rendering Basics](basics.md): cameras, meshes and the transform hierarchy
- [PBR Pipeline](pbr-pipeline.md): lights and how surfaces are shaded
- [Materials](materials.md): surface properties and textures
- [Shadows](shadows.md): shadow maps and contact shadows
- [Image-Based Lighting](ibl.md): light from the sky
- [Post-Processing](post-processing.md): SSAO, SSR, bloom, tone mapping, anti-aliasing and fog
- [Feature Matrix](feature-matrix.md): all features of a modern rendering engine, and how far Vibe is
- [Renderer Design](design.md): the renderer that Vibe should grow into
