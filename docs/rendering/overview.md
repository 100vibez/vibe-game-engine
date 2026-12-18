# Rendering Overview

Vibe draws scenes with a physically based renderer built on `wgpu`. A game chooses which effects to use through `RenderConfig`. The renderer then builds a list of GPU passes that contains only what is needed.

[Explore Relay](#explore-relay) to fly through the opening scene and compare effects in real time.

## A first scene

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{FxaaSettings, LampShadows, QualityTier, Smoothing, SunShadows};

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

    let mut config = RenderConfig::default();
    config.sun_shadows = SunShadows::of(QualityTier::High);
    config.lamp_shadows = LampShadows::of(QualityTier::High);
    config.smoothing = Smoothing::Fast(FxaaSettings::default());

    Game::new()
        .title("First scene")
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}
```

## Choosing effects

The configuration has one field for each job of the frame. Each field chooses one of the engine's versions of that job, and the version holds its settings. "None" is a version like any other: it costs nothing. Only `Surface::None` adds a small pass, which clears the picture. By default every effect is off.

| Field | Versions | Default |
|---|---|---|
| `sun_shadows` | `Cascades(CsmConfig)`: shadow maps of the sun in cascades. `None` | `None` |
| `lamp_shadows` | `SharedMaps { resolution }`: shadow maps of point and spot lights. `None` | `None` |
| `contact_shadows` | `ScreenSpace(ContactShadowSettings)`: short shadows where objects touch. They show only with `sun_shadows`. `None` | `None` |
| `occlusion` | `ScreenSpace(SsaoSettings)`: darkens corners and crevices. `None` | `None` |
| `indirect_light` | `Probes`: light from the sky only where it can reach, and light that bounces. See [Image-Based Lighting](ibl.md#indirect-light). `SkyOnly` | `SkyOnly` |
| `reflections` | `ScreenSpace(SsrSettings)`: reflects objects that are visible on screen. `SkyOnly` | `SkyOnly` |
| `surface` | `Deferred`, `Forward`. See below. `None`: no solid objects and no sky. See [A 2D game](#a-2d-game) | `Deferred` |
| `background` | The colour behind everything when `surface` is `None` | Black |
| `transparent` | `SortedBlended`, `None` | `SortedBlended` |
| `smoothing` | `Temporal`: temporal anti-aliasing. `Fast(FxaaSettings)` for fast anti-aliasing. `FixedView(FixedView)` for [fixed-size pixel art](sprites.md#a-view-of-a-fixed-size). `None` | `None` |
| `local_exposure` | `BilateralGrid(LocalExposureSettings)` for [bright regions](post-processing.md#local-exposure), or `None` | `None` |
| `exposure` | `Adapting(AutoExposure)`: adapts the brightness to the scene. See [Post-Processing](post-processing.md#automatic-exposure). `Fixed` | `Fixed` |
| `bloom` | `Glow(BloomSettings)`: glow around very bright areas. `None` | `None` |
| `tonemapping` | `None`, `Reinhard`, `ACES`, `Filmic`, `AgX`: the curve that converts HDR colours for the display | `ACES` |

The settings of a version are inside it. A change takes effect while the game runs.

| Settings | Of | Examples |
|---|---|---|
| `CsmConfig` | The shadow maps of the sun | `cascade_count`, `shadow_distance`, `cascade_resolution`, `depth_bias`, `pcf_kernel_size` |
| `resolution` of `SharedMaps` | The shadow maps of point and spot lights | |
| `ContactShadowSettings` | Contact shadows | `max_distance`, `thickness`, `steps`, `intensity` |
| `SsaoSettings` | Ambient occlusion | `radius`, `thickness`, `intensity`, `slices`, `steps`, `half_resolution` |
| `SsrSettings` | Reflections on the screen | `max_distance`, `max_steps`, `roughness_threshold`, `half_resolution`, `intensity` |
| `BloomSettings` | Bloom | `threshold`, `intensity`, `knee`, `mip_levels` |
| `FxaaSettings` | Fast anti-aliasing | `quality`, `edge_threshold`, `subpixel_quality` |
| `AutoExposure` | The automatic exposure | `lowest`, `highest`, `speed_to_bright`, `speed_to_dark` |

A quality tier (`Low`, `Medium`, `High` or `Ultra`) gives a ready set of values:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    Bloom, BloomSettings, LampShadows, Occlusion, QualityTier, Reflections, SunShadows,
};

let mut config = RenderConfig::default();
config.sun_shadows = SunShadows::of(QualityTier::Ultra);
config.lamp_shadows = LampShadows::of(QualityTier::Ultra);
config.occlusion = Occlusion::ScreenSpace(QualityTier::High.ssao_settings());
config.reflections = Reflections::ScreenSpace(QualityTier::High.ssr_settings());
config.bloom = Bloom::Glow(BloomSettings {
    intensity: 0.1, // one value on top
    ..BloomSettings::default()
});
```

The fields `enabled` inside these settings, and `jitter_enabled` and `debug_mode` of `SsrSettings`, are set by the renderer.

Temporal anti-aliasing and indirect light have no settings yet.

`config.output` controls the final image:

| Field | Default | Meaning |
|---|---|---|
| `scale` | `1.0` | Size of the rendered image relative to the window |
| `exposure` | `0.0` | Brightness in stops. `1.0` is twice as bright |

`config.surface` chooses how solid objects are shaded. `Deferred` is the default: the surface of each pixel is stored first, and the light is computed once. `Forward` computes it while objects are drawn. The picture does not change.

## A 2D game

`RenderConfig::for_2d()` is the frame of a game without 3D objects: `surface`, `transparent` and `tonemapping` are `None`, and everything else is as in the default frame. The frame has two passes: one clears the picture and the depth, and one brings the picture to the screen.

```rust,no_run
use vibe_engine::prelude::*;

let mut config = RenderConfig::for_2d();
config.background = [0x1d, 0x2b, 0x53]; // #1d2b53
Game::new().title("A 2D game").render_pipeline_config(config).run();
```

`background` is red, green and blue as a picture file stores them and as colour pickers show them (sRGB). The colours of materials, lights, fog and texts are linear instead.

[A Small 2D Game](../getting-started/a-small-2d-game.md) shows how a whole game is made with it.

In this frame a colour reaches the screen with the bytes that it has in its picture. Whatever changes colours ends that: a curve in `tonemapping`, an `exposure`, bloom, smoothing, or an `output.scale` other than 1. A [view of a fixed size](sprites.md#a-view-of-a-fixed-size) keeps the bytes: it makes each pixel larger by a whole factor.

What holds when `surface` is `None`, whatever the rest of the configuration is:

- Entities with a mesh and a solid or cut-out material are not drawn, and neither is the sky. The scene can have them.
- Transparent objects, [sprites](sprites.md), texts in the world and a game's own features are drawn over the background. Transparent objects and texts are lit as always. So solid objects that are not drawn still cast shadows on transparent ones, if shadows are on.
- `occlusion`, `contact_shadows` and `reflections` work on the surfaces of solid objects. With one of them the frame is not put together, and the error in the log names the setting. At the start of a game nothing is drawn then. While the game runs, the frame before goes on.
- A game's own feature that asks for normals gets the same kind of error, with the name of its pass.
- The sky and its light are not prepared while nothing in the frame reads them.

## Changing settings while the game runs

The configuration is a resource. Systems can change it, and the next frame uses the new values:

```rust,no_run
use vibe_engine::prelude::*;

fn brighten(keyboard: Res<Keyboard>, mut config: ResMut<RenderConfigResource>) {
    if keyboard.just_pressed(KeyCode::E) {
        let mut new_config = config.config().clone();
        new_config.output.exposure += 0.5;
        config.set(new_config);
    }
}
```

Changing `tonemapping` or `exposure` is cheap. Any other change rebuilds the passes, which can cause a visible pause.

## Order of passes

1. Shadow maps: the sun's, if something in them changed, then those of point and spot lights
2. Indirect light, if it is on: rays are sent, and the probes that need it are updated
3. Depth and the surface of each pixel: normals, roughness, reflectance, colour and glow. With `Surface::Forward`, only depth, and the surface if SSAO or SSR needs it. With `Surface::None`, this pass only clears the depth and the picture, and passes 7 and 8 are left out
4. Motion of the camera and of objects, if TAA is on
5. Depth pyramid, if SSR, SSAO or contact shadows need it
6. SSAO
7. Sky
8. Light on opaque objects
9. SSR
10. Transparent objects, from back to front. After them the [sprites](sprites.md) and then the texts in the world, each from the first one on
11. TAA
12. Scaling to the size of the window, if the render size is another
13. Automatic exposure: the brightness of the picture is measured
14. Bloom
15. Tone mapping
16. FXAA

Passes 7 to 11 draw at the render size, which is the size of the window times `output.scale`. Passes 13 to 16 work at the size of the window. When `scale` is 1, both sizes are the same and pass 12 is left out.

With `Smoothing::FixedView` the render size is that of the view, such as 320 × 180, in every window, and pass 12 shows it as large as whole pixels allow, with the nearest pixel and a border around it ([A view of a fixed size](sprites.md#a-view-of-a-fixed-size)). `output.scale` has to be 1 then.

Passes 7 to 14 work on an HDR image in `Rgba16Float`. TAA keeps its history in `Rgba32Float`. Tone mapping converts the image for the display.

## Times of the passes

The renderer can measure how long each pass takes on the CPU and on the GPU. Measuring is off at first; `RenderState::set_measuring(true)` switches it on, and it can be switched at any time without changing the picture. `RenderState::frame_times()` then returns a report: the CPU time of reading the world and of preparing the frame, and for every pass of the frame, in the order in which they ran, its name, its CPU time and its GPU time. `HeadlessRenderer` has the same two methods.

The GPU times are read back without making a frame wait for the GPU, so a report is that of a frame a few frames ago, and names it. On a GPU without timers the GPU times are missing, not zero. A GPU may run passes that do not depend on each other at the same time, so their GPU times can overlap and do not add up to the time of the frame.

The debug overlay can show the report:

```rust,ignore
use vibe_engine::prelude::{Res, ResMut};
use vibe_engine::render::{DebugOverlay, RenderState};

fn show_times(state: Res<RenderState>, mut overlay: ResMut<DebugOverlay>) {
    overlay.clear();
    if let Some(times) = state.frame_times() {
        overlay.add_frame_times(times);
    }
}
```

## Further reading

- [Rendering Basics](basics.md): cameras, meshes and the transform hierarchy
- [PBR Pipeline](pbr-pipeline.md): lights and how surfaces are shaded
- [Materials](materials.md): surface properties and textures
- [Shadows](shadows.md): shadow maps and contact shadows
- [Image-Based Lighting](ibl.md): light from the sky
- [Post-Processing](post-processing.md): SSAO, SSR, bloom, tone mapping, anti-aliasing and fog

## Explore Relay

Fly through the canyon from the manual’s cover. From the repository root,
run the following command with Rust, a GPU and Node.js 24 available.

```bash
cargo run --locked -p game-from-scene --bin relay
```

The first launch uses Node.js to generate the terrain. The game saves the
scene, model and rendering settings in `examples/game-from-scene/Relay/`.
Later launches reuse that project, including your saved edits.

| Control | Action |
|---|---|
| W A S D | Fly forward, left, back and right |
| Q / E | Descend or rise |
| Shift | Fly faster |
| Hold the right mouse button and drag | Look around |
| R | Return to the starting camera |
| B | Switch bloom on the ring |
| F | Compare screen-space reflections on the lake with sky reflections |
| O | Toggle ambient occlusion |
| L | Toggle sun shadows |
| H | Hide or show the controls |

Press H for a clear view, then B to compare the glow against the rock.
Move toward the water and press F to see where the reflection changes.
These switches only affect the running game.

To create the project without opening the game window, run the following.

```bash
cargo run --locked -p game-from-scene --bin relay -- --prepare
cargo run --locked -p vibe-editor
```

In the project browser open the generated `examples/game-from-scene/Relay`
folder. The startup scene is `Content/Scenes/Relay.vscene`. Use **Play**
to fly from its camera. Stop to return to the editor. Back up your edited
project before removing the worktree or cleaning ignored files.
