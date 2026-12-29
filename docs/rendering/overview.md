# Rendering Overview

Vibe draws scenes with a physically based renderer built on `wgpu`. A game chooses which effects to use through `RenderConfig`. The renderer then builds a list of GPU passes that contains only what is needed.

Use the [Feature Matrix](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md) to find settings and limits. [Explore Relay](#explore-relay) to fly through the opening scene and compare effects in real time.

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
        .with_intensity(2.0) // lux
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

Each field in `RenderConfig` selects a rendering technique and its settings.
A game that starts from `RenderConfig::default()` gets the middle column.
The editor creates `Config/Rendering.json` with `RenderChoices::for_new_project()`.
The last column shows what those choices produce.

| Field and choices | Code default | New project |
|---|---|---|
| `surface` — `Deferred`, `Forward` or `None` | `Deferred` | `Deferred` |
| `background` — sRGB colour with `Surface::None` | Black | Black |
| `transparent` — `SortedBlended` or `None` | `SortedBlended` | `SortedBlended` |
| `aerial_perspective` — `Volume(AirVolumeSettings)` or `None` | `Volume` | `Volume` |
| `lit_air` — [`Volume`](post-processing.md#light-in-the-air) or `None` | `None` | `None` |
| `sun_shadows` — `Cascades(CsmConfig)` or `None` | `None` | High cascades |
| `lamp_shadows` — `SharedMaps { resolution }` or `None` | `None` | High shared maps |
| `contact_shadows` — `ScreenSpace(ContactShadowSettings)` or `None` | `None` | `ScreenSpace` |
| `occlusion` — `ScreenSpace(SsaoSettings)`, `Custom(GameFeature)` or `None` | `None` | Medium SSAO |
| `indirect_light` — `Probes` or `SkyOnly` | `SkyOnly` | `Probes` |
| `sky_openness` — `Cells(QualityTier)` or `None`, with `SkyOnly`: how much of the sky each surface sees | `None` | `None` |
| `reflections` — `ScreenSpace(SsrSettings)` or `SkyOnly` | `SkyOnly` | Medium SSR |
| `smoothing` — `Temporal`, `Fast(FxaaSettings)`, `FixedView(FixedView)` or `None` | `None` | `Temporal` |
| `keep_thin_things` — [things thinner than a pixel](post-processing.md#anti-aliasing) stay calm under `Temporal` | On | On |
| `exposure` — `Adapting(AutoExposure)` or `Fixed` | `Fixed` | `Fixed` |
| `local_exposure` — `BilateralGrid(LocalExposureSettings)` or `None` | `None` | `BilateralGrid` |
| `bloom` — `Glow(BloomSettings)` or `None` | `None` | `Glow` |
| `tonemapping` — `None`, `Reinhard`, `ACES`, `Filmic` or `AgX`; [a scene can choose another](post-processing.md#the-tone-curve-of-a-scene) | `ACES` | `ACES` |
| `output` — scale, exposure in stops, [dithering](post-processing.md#dithering) and [sharpness](post-processing.md#sharpness) | 1×, 0 stops, `Still`, 0 | 1×, 0 stops, `Still`, 0 |
| `debug` — [debug views](post-processing.md#debug-views) | Off | Off |
| `added` — [game features](#order-of-passes) | Empty | Empty |

`RenderChoices::apply_to` preserves the game's `output`, `debug` and `added`.
Aerial perspective makes distant surfaces fade into the air of the [clear sky](ibl.md#the-sky).
It has no effect with an HDR sky picture.
Set `config.aerial_perspective` to `AerialPerspective::None` to switch it off.
To change how finely the renderer samples the air, adjust `columns`, `rows`,
`slices` and `steps` in `AirVolumeSettings`.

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
    strength: 10.0, // one value on top
    ..BloomSettings::default()
});
```

Select a version to enable an effect. For SSR, the renderer sets
`jitter_enabled` from temporal smoothing and `debug_mode` from `debug.ssr_debug_mode`.
Use `output.scale` to render at a fraction or multiple of the window size.
Each extra stop of `output.exposure` doubles the brightness.

`config.surface` chooses how solid objects are shaded. `Deferred` is the default: the surface of each pixel is stored first, and the light is computed once. `Forward` computes it while objects are drawn. Both use the same [shading model](pbr-pipeline.md#shading-model).

## A 2D game

`RenderConfig::for_2d()` is the frame of a game without 3D objects: `surface`, `transparent`, `aerial_perspective` and `tonemapping` are `None`, the picture has no [dithering](post-processing.md#dithering), and everything else is as in the default frame. An empty frame clears the picture and depth and displays the background.

A project with a [render settings file](../editor/projects-and-scenes.md) names these values there, because the file stands over the configuration of the code. A file that leaves `dithering` out has the pattern of every new project. A game with pixel art writes `"dithering": "Off"`: the noise moves some pixels of a flat colour by one step, and pixel art is meant to show the bytes of its pictures.

```rust,no_run
use vibe_engine::prelude::*;

let mut config = RenderConfig::for_2d();
config.background = [0x1d, 0x2b, 0x53]; // #1d2b53
Game::new().title("A 2D game").render_pipeline_config(config).run();
```

`background` is red, green and blue as a picture file stores them and as colour pickers show them (sRGB). The colours of materials, lights, fog and texts are linear instead.

[A Small 2D Game](../getting-started/a-small-2d-game.md) shows how a whole game is made with it.

In this frame a colour reaches the screen with the bytes that it has in its picture. Whatever changes colours ends that: a curve in `tonemapping`, an `exposure`, bloom, smoothing, dithering, or an `output.scale` other than 1. A [view of a fixed size](sprites.md#a-view-of-a-fixed-size) keeps the bytes: it makes each pixel larger by a whole factor.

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

Every change rebuilds the frame. Features that keep the same version
reuse their passes and receive the new settings.

## Order of passes

The renderer runs only the work the frame needs. A game can add its own
`GameFeature` through `config.added` at the three points below.

1. Draw shadow maps for the sun, then for point and spot lights.
2. Update indirect light probes, reflection probes and the air volume.
3. Draw depth and surface data for solid objects. With `Surface::None`, clear the background and depth instead.
4. Compute motion and the depth pyramid when requested.
5. Apply built-in or custom ambient occlusion and prepare contact shadows if sun shadows are enabled.
6. For deferred shading with probe volumes, sample the volume light. Draw the sky and light solid surfaces.
7. Draw and light [level water](record-reflections.md#level-water). Run game features at `AfterSolid`, then screen-space reflections.
8. Draw transparent objects from back to front, then [sprites](sprites.md) and world text.
9. Blur what is [out of focus](post-processing.md#depth-of-field) if the camera has a lens. Run game features at `BeforeToneMapping`, apply temporal smoothing and scale to the display size.
10. Measure automatic exposure, then local exposure. Apply bloom and draw debug views.
11. Map HDR colours for the display and run game features at `AfterToneMapping`.
12. Apply FXAA if selected. Otherwise copy the result to the display.

The renderer scales the image after temporal smoothing only when the two sizes differ.
With [a fixed view](sprites.md#a-view-of-a-fixed-size), keep `output.scale` at 1.
The renderer enlarges each pixel by a whole factor and fills the border.

## Times of the passes

The renderer can measure how long each pass takes on the CPU and on the GPU. Measuring is off at first; `RenderState::set_measuring(true)` switches it on, and it can be switched at any time without changing the picture. `RenderState::frame_times()` then returns a report: the CPU time of reading the world and of preparing the frame, and for every pass of the frame, in the order in which they ran, its name, its CPU time and its GPU time. `HeadlessRenderer` has the same two methods.

The GPU times are read back without making a frame wait for the GPU, so a report is that of a frame a few frames ago, and names it. On a GPU without timers the GPU times are missing, not zero.

A GPU time is what the pass adds to the frame. A GPU may run passes at the same time, and that time counts for the first that ends. The times therefore do not overlap. Their sum is still a little less than the time of the frame, because the GPU also waits between passes.

**On an Apple GPU**, a pass takes its time itself, at its start and its end. Two things differ there:

- A pass that gives the GPU nothing to draw or compute has no time, such as the shadow maps of a still scene, which are kept. Copies, clears and builds of ray tracing structures are not measured.
- A pass of your own, in a `GameFeature`, has to start with `start_render_pass` or `start_compute_pass` in place of the `begin_` methods of `wgpu`. Bring them in with `use vibe_engine::renderer::work::prelude::*;`. A pass that starts the plain way still draws, but it has no GPU time, and the passes that run beside it get its time added to theirs.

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

- [Light Units and Exposure](light-units.md) explains how to set up daylight and expose the camera.
- [Sprites](sprites.md), [Sheets and Frame Lists](sheets.md) and [Tile Maps](tile-maps.md) cover 2D scenes.
- [Rendering Basics](basics.md): cameras, meshes and the transform hierarchy
- [PBR Pipeline](pbr-pipeline.md): lights and how surfaces are shaded
- [Materials](materials.md): surface properties and textures
- [Shadows](shadows.md): shadow maps and contact shadows
- [Image-Based Lighting](ibl.md): light from the sky
- [Post-Processing](post-processing.md): SSAO, SSR, bloom, tone mapping, anti-aliasing and fog
- [Renderer Record](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/record.md): every pass and feature as the code has it, with the research behind each, its age and the current state of the art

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
