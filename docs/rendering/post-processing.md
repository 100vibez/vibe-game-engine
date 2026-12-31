# Post-Processing

This example starts with the [code defaults](overview.md#choosing-effects) and enables ambient occlusion, reflections, bloom and temporal smoothing.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Bloom, BloomSettings, Occlusion, QualityTier, Reflections, Smoothing};

let mut config = RenderConfig::default();
config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
config.reflections = Reflections::ScreenSpace(QualityTier::High.ssr_settings());
config.bloom = Bloom::Glow(BloomSettings::default());
config.smoothing = Smoothing::Temporal;
config.tonemapping = Tonemapping::ACES;
config.output.exposure = 0.5;
```

## SSAO

Screen-space ambient occlusion darkens corners and crevices, where less light from the surroundings arrives. It runs before objects are shaded and dims only indirect light, so directly lit surfaces stay bright.

| Tier | Directions | Samples in each | Radius |
|---|---|---|---|
| `Low` | 1 | 6 | 0.5 |
| `Medium` | 1 | 12 | 0.5 |
| `High`, `Ultra` | 2 | 12 | 0.5 |

The method is based on GTAO and the visibility bitmask. In the test scenes, it differs by 2 to 6% from a path tracer.

It is computed for a quarter of the pixels, smoothed, and brought to the full resolution. Each pixel takes the results of its own surface, so edges stay sharp.

Close to the camera the radius covers most of the picture, which is slow to read. `SsaoSettings::largest_reach` limits it to a part of the height of the picture. That saves time in front of a dashboard. It also makes corners lighter that are close to the camera, closer than `radius / (2 × tan(view / 2) × largest_reach)`, so it is not for a room: with `Some(0.1)`, the radius of 0.5 and 60 degrees from top to bottom that is 4.3 units. The default, `None`, sets no limit.

## SSR

Screen-space reflections show other objects in smooth surfaces. Where a reflected ray hits something visible, it replaces the reflection from the sky or a [reflection probe](ibl.md#reflection-probes). Its strength and tint follow the material and the viewing angle: metals tint reflections with their colour, and plastic reflects weakly.

At half resolution there is one ray for four pixels. Each pixel takes the rays around it that left from a surface like its own. With `Smoothing::Temporal`, the four pixels have their turn one after the other, so the edges of reflections become smooth over a few frames. Without it, they have steps of two pixels. Where the pixel whose turn it is lies in a material that is [left out](materials.md#leaving-a-surface-out-of-screen-reflections), another of the four sends the ray, so a narrow surface beside one keeps its reflection.

A rough surface shows a blurred image, and the image ends as softly as it is blurred: where the reflection of an object gives way to that of the sky, the border is as wide as the blur there ([ADR-0224](../decisions/ADR-0224-what-the-rays-brought-back-is-read-as-wide-as-the-cone.md)). This takes a picture of the reflection with smaller sizes, which `SsrSettings::cone_borders` turns on. The `Low` tier does without it, for small graphics chips: its borders are one or two pixels wide at every roughness, so it reflects only in surfaces that are close to a mirror, and a rougher surface keeps the reflection of its probe or of the sky.

| Tier | Steps | Resolution | Highest roughness | Soft borders |
|---|---|---|---|---|
| `Low` | 32 | Half | 0.15 | No |
| `Medium` | 64 | Half | 0.5 | Yes |
| `High` | 96 | Full | 0.6 | Yes |
| `Ultra` | 128 | Full | 0.7 | Yes |

Only solid objects on screen can be reflected, and only the side that faces the camera. Reflections fade out near the edges of the screen. On a mirror their outlines can look slightly jagged. Beside the foot of an object that stands on a rough floor, its blurred image can reach a little wider than it should. Along an edge where two rough, reflecting faces meet, each can show a little of what the other reflects.

## Bloom

A small part of all light spreads into a soft glow around it, as in the lens of a camera. The glow takes its light from the picture and adds none, except for small lamps under temporal smoothing (below), so it shows only around light far brighter than its surroundings: faint at the edge of a daylit sky, clear around a lamp in a dim room ([ADR-0126](../decisions/ADR-0126-bloom-without-a-threshold-that-adds-no-light.md)). Raise a material's `emissive_intensity` to make it glow.

The project turns bloom on: `Bloom::Glow` in code, or the switch **Bloom** in the project settings. Each scene can then set how strong and how wide its glow is, and how far beside the picture lamps still glow into it. In the editor, press **Add Bloom** in the [Environment pane](../editor/user-interface.md#environment).

In a scene file, this has an effect only while the project's switch **Bloom** is on. Put `SceneBloom` on any entity:

```json
"SceneBloom": { "strength": 5.0, "width": 4.5, "edge": 6.0 }
```

| Value | Default | Meaning |
|---|---|---|
| `strength` | `20.0` | The part of the light that is spread, in percent from 0 to 100. At `0.0` there is no bloom pass, and it costs nothing |
| `width` | `4.5` | How far the glow reaches, in percent of the height of the picture. Nine tenths of the glow of a small lamp are nearer to it than this. It is the same at every resolution |
| `edge` | `6.0` | How far beside the picture a glowing body still glows into it, in percent of the height of the picture. At `0.0` the glow of a lamp disappears at once when the lamp leaves the picture |

**Many lamps beside the picture.** Their glow takes time for each lamp and for each of its triangles, so make a lamp that is seen from far away a body of few triangles ([ADR-0187](../decisions/ADR-0187-glow-of-what-is-beside-the-picture.md#the-time-and-the-memory)).

**Which strength to choose.** About 5 looks like a clean lens and about 10 suits a scene at night. This is our own judgement, from looking at one night scene. The default of 20 is a strong glow: a dark thing in front of a bright one loses contrast.

A scene without `SceneBloom` has the values of `BloomSettings` in `Bloom::Glow`. Two more values are there for a game that wants a look and not a lens:

| Field of `BloomSettings` | Default | Meaning |
|---|---|---|
| `threshold` | `0.0` | Brightness after the exposure below which a pixel does not glow. `0.0` lets all light glow |
| `knee` | `0.0` | Width of a soft start below the threshold, at most as wide as it. `0.0` is a hard edge |

**Small lamps.** Temporal smoothing makes distant lamps darker in the picture itself, but their glow has their light, down to lamps of half a pixel. While the camera turns fast, a lamp of half a pixel has only a part of it. A lamp smaller than a pixel that is turned off glows on for a moment, because it cannot be told at once from one that the picture misses ([ADR-0206](../decisions/ADR-0206-a-lamp-under-a-pixel-is-waited-for.md)). A small lamp that is turned on glows at once as strongly as the picture shows it. With a still camera it then needs time: it has about half of its glow after 60 frames and 80 to 90 % after 180, which are one and three seconds at 60 frames a second. The same happens after something has hidden it, even for a single frame ([ADR-0182](../decisions/ADR-0182-true-brightness-beside-the-smoothed-picture.md)).

**Lamps at the edge of the picture.** A glow that comes only from the picture ends at once when its lamp leaves it, and that shows as a flash. So the engine also draws the bodies that glow just outside, and their glow fades over the width `edge`. This works for solid and transparent bodies with an `emissive` material, for sprites and layers of tiles, and for the disc of the sun. Bright reflections and texts in the world still lose their glow at once at the edge ([ADR-0187](../decisions/ADR-0187-glow-of-what-is-beside-the-picture.md), [ADR-0193](../decisions/ADR-0193-glow-of-what-is-seen-through-beside-the-picture.md)).

**Glints.** With temporal smoothing, all light goes into the glow, except that of a sparkle of a single frame. In the first frame of a picture, a sparkle does glow. Without it, a glint that comes and goes between two frames would make the whole glow flash, so very bright points are limited: more than 128 times white, on the average of four pixels, does not glow. The sun mirrored in water then loses most of its glow, and fine glints flicker a little more than the rest of the picture. Use `Smoothing::Temporal` for such scenes ([ADR-0177](../decisions/ADR-0177-bloom-of-a-scene.md)).

## Tone mapping and exposure

Tone mapping converts HDR colours to what a display can show. It always runs.

| Value | Curve |
|---|---|
| `Tonemapping::ACES` | Filmic, with strong contrast. The default in `RenderConfig` |
| `Tonemapping::Filmic` | A filmic curve with a soft roll-off in the highlights |
| `Tonemapping::Reinhard` | Soft, with lower contrast |
| `Tonemapping::None` | The default of `Tonemapping` itself. Cuts off everything above 1.0, and changes nothing below. For [2D games](overview.md#a-2d-game) |
| `Tonemapping::AgX` | Soft. Very bright colours fade to white without changing their hue |

`config.tonemapping` chooses the curve of the project, and [a scene can choose another](#the-tone-curve-of-a-scene). `config.output.exposure` is in stops and is applied first: `1.0` doubles the brightness and `-1.0` halves it. It comes on top of the exposure of the camera, `CameraExposure`, which is applied to the light where it is made ([Light Units and Exposure](light-units.md#exposure)).

## Colour grading

A scene can set the colours of its picture. In the editor, press **Add Color Grading** in the [Environment pane](../editor/user-interface.md#environment); in a scene file, put `SceneGrade` on any entity. A project needs no switch for it. A value that is left out changes nothing:

```json
"SceneGrade": { "temperature": 6000.0, "contrast": 1.05 }
```

| Value | Default | What it does |
|---|---|---|
| `temperature` | `6500.0` | The colour temperature, in kelvin, of the light that becomes white, as on a camera. Lower makes the picture cooler, higher makes it warmer |
| `tint` | `0.0` | From green at `-100` to magenta at `100` |
| `contrast` | `1.0` | Above 1 the dark gets darker and the bright brighter, below 1 the picture gets flatter. Middle grey stays, whatever the exposure |
| `saturation` | `1.0` | How strong the colours are. `0.0` is black and white |
| `shadows`, `midtones`, `highlights` | `[1, 1, 1]` | A tint for the dark, the middle and the bright parts. How bright the colour is does not count: any grey is no tint. Black stays black |

**Temperature works like the white balance of a camera.** Lamps in the evening have about 3000 K: with `temperature` at 3000 they look white. Everything that they do not light then turns blue. In a scene lit by lamps and the moon, 3000 makes the moonlit part strongly blue.

**Look at the dark parts and at small lights when you raise the contrast.** At 1.5 dark places can lose all detail, and glints flicker more: a fifth more in our test.

### The tone curve of a scene

`tone_curve` of `SceneGrade` is the curve of this scene, in place of that of the project: `"AsProject"`, the default, or `"None"`, `"Reinhard"`, `"ACES"`, `"Filmic"` or `"AgX"`. In the editor it is the row **Tone Curve** of Color Grading. A scene that sets only the curve has no grading.

```json
"SceneGrade": { "tone_curve": "AgX" }
```

**Choose `AgX` for a scene whose light comes from warm or coloured lamps**: a street at night, fire, neon. Where such light is brighter than the display can show, `ACES` turns it towards yellow and `AgX` brings it towards white:

| | `ACES` | `AgX` |
|---|---|---|
| Turn of the hue of warm lamps, at their own light and at four times that | 25° and 38° | 4° and 10° |
| The same for skin under a street lamp | 12° and 29° | 3° and 7° |
| The same for a colour chart in the sun | 5° and 12° | 3° and 4° |
| Contrast of the mid tones (1 is that of the light itself) | 1.13 | 0.80 |
| Strength of colours | 1 | 0.6 to 0.75 |

**`AgX` is flatter and paler.** A `contrast` of 1.41 gives the mid tones of `ACES` back. `saturation` gives a part of the colour of surfaces back, and none of the colour of bright lamps. For a scene in daylight at the right exposure, `ACES` is the better choice: the hues of most surfaces differ little there, and it keeps the contrast and the colours. Skin is the exception: in the sun it turns by 9° with `ACES` and by 1° with `AgX` ([ADR-0197](../decisions/ADR-0197-a-scene-chooses-its-tone-curve.md) has the comparison and the limits).

Grading works on the light just before the tone curve, after the exposure and bloom. The curve still turns very bright colours by itself, so look at the picture again when you change the curve. It costs about 0.01 to 0.02 ms at 2560 × 1440 on an RTX 2080 SUPER ([ADR-0178](../decisions/ADR-0178-colour-grading-of-a-scene.md)).

In a running game, insert or change the resource `SceneGrade`. While a scene has the setting, what you write goes with that scene; [How long the settings of a scene last](../scenes/scene-driven-games.md#how-long-the-settings-of-a-scene-last) has the rule:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::SceneGrade;

fn faint(mut commands: Commands) {
    commands.insert_resource(SceneGrade {
        saturation: 0.3,
        ..SceneGrade::default()
    });
}
```

## Film grain and vignette

A scene can have the grain of a film and the darker corners of a lens. In the editor, press **Add Film Grain and Vignette** in the [Environment pane](../editor/user-interface.md#environment); in a scene file, put `SceneFilm` on any entity. A project needs no switch for it, and both are off until you set them:

```json
"SceneFilm": { "grain": 0.15, "vignette": 0.2 }
```

| Value | Default | What it does |
|---|---|---|
| `grain` | `0.0` | How strong the grain is, from 0 to 1 |
| `grain_size` | `1.0` | How large a grain is, from 0.5 to 4. At 1 it is one line of a picture with 1080 lines, and the same part of the picture at every other height |
| `vignette` | `0.0` | How much darker the corners are, from 0 to 1. `1.0` is a simple lens with the field of view of your camera, so a wide view gets darker corners |

**Begin with `grain` between 0.1 and 0.25.** These are the strengths in the picture, from left to right. The lower row is a part of the picture. Open it at its full size to see the grain:

| | None | A good start | Mild | Strong |
|---|---|---|---|---|
| `grain` | 0 | 0.15 | 0.25 | 0.5 |
| `vignette` | 0 | 0.2 | 0.3 | 0.6 |

![A garden four times, with more grain and darker corners from left to right](images/film-grain-and-vignette.jpg)

Mild is already easy to see, and strong is too much for most games.

A vignette alone showed rings on a plain dark sky. [Dithering](#dithering) takes them away; with dithering off, a little grain hides them.

The grain changes 24 times a second, also behind an open menu. Menus and texts on the screen have no grain. [Debug views](#debug-views) have neither.

Both together cost 0.02 to 0.03 ms at 2560 × 1440 on an RTX 2080 SUPER, and 0.25 MB of graphics memory. Off, they cost nothing ([ADR-0180](../decisions/ADR-0180-film-grain-and-vignette.md)).

In a running game, insert or change the resource `SceneFilm`. While a scene has the setting, what you write goes with that scene; [How long the settings of a scene last](../scenes/scene-driven-games.md#how-long-the-settings-of-a-scene-last) has the rule:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::SceneFilm;

fn old_film(mut commands: Commands) {
    commands.insert_resource(SceneFilm {
        grain: 0.25,
        grain_size: 1.5,
        ..SceneFilm::default()
    });
}
```

## Sharpness

Temporal smoothing makes fine detail softer: the grain of stone, the joints of a wall, the leaves of a tree. Sharpening gives most of it back in a still picture, and a part of it in motion. It is off until a project or a scene asks for it.

A project sets it in the row Sharpness of the editor's Project Settings, which writes `Config/Rendering.json`:

```json
"sharpness": 0.5
```

| Value | What the picture gets |
|---|---|
| `0` | Nothing. The picture stays as it is. This is the default |
| `0.25` | A little |
| `0.5` | The value that comes nearest to a picture without any smoothing error. **Begin here** |
| `0.75` | More contrast in the detail than it really has |
| `1` | Hard. Edges get bright and dark rims |

A scene can have its own with `sharpening` and `sharpness` of its `SceneFilm`. In the editor's Environment pane, choose **Own** in the row Sharpening of the film, and the row Sharpness appears:

```json
"SceneFilm": { "sharpening": "Own", "sharpness": 0.3 }
```

`AsProject` there, or no film, leaves the value of the project. A scene with its own `0` is not sharpened.

In code the value of the project is `config.output.sharpness`, and that of the scene `SceneFilm::sharpness` with `SceneSharpening::Own`.

It works before the glow, the film grain and the dithering, so it makes none of them stronger. Menus and texts on the screen and [debug views](#debug-views) are not sharpened. Something thinner than a pixel that flickers will flicker more with it ([ADR-0207](../decisions/ADR-0207-sharpening-inside-tone-mapping.md)).

It adds 0.12 to 0.13 ms at 2560 × 1440 on an Apple M5. Off, it reads nothing.

## Dithering

A display of 8 bits has 255 steps from black to white. A colour that changes slowly, as on a dark wall away from a lamp or in a night sky, crosses only a few of them, and each crossing would show as the edge of a band. Before the picture is rounded to these steps, tone mapping adds noise that is one step high: dithering. The mean of a few pixels is then the colour itself, and the bands are gone.

It is on in every frame with 3D objects. A project chooses in the row Dithering of the editor's Project Settings, which writes `Config/Rendering.json`:

```json
"dithering": "Still"
```

| Value | What the picture gets |
|---|---|
| `Still` | The same pattern in every frame. A picture that stands still stays the same from frame to frame. This is the default |
| `NewEachFrame` | Another pattern in every frame. The eye then takes the mean of the frames too; a picture that stands still changes by a step in most pixels from frame to frame |
| `Off` | No noise: each colour is rounded to the nearest step |

A scene can choose another than its project with `dithering` of its `SceneFilm`, the row Dithering of the film in the editor's Environment pane:

```json
"SceneFilm": { "dithering": "NewEachFrame" }
```

`AsProject` there, or no film, leaves the choice of the project.

In code the choice of the project is `config.output.dithering`, a `Dithering`, and that of the scene `SceneFilm::dithering`, a `SceneDithering`.

**A [2D game](overview.md#a-2d-game) has none**, because the colours of its pictures must reach the screen as their files store them: `RenderConfig::for_2d()` has `Off`. Turn it on when a 2D game has lights or bloom and shows bands. The render settings file of a project stands over the configuration of the code, so a 2D game on a project chooses Off in its Project Settings too.

**A test that compares exact colours turns it off.** The noise moves a colour by up to a step and a half.

Black stays black and white stays white, and a grey stays grey in every pixel: its three colours get the same noise. A target of 10 bits gets noise of its own, finer steps. Menus and texts on the screen and [debug views](#debug-views) have none ([ADR-0188](../decisions/ADR-0188-noise-before-the-rounding.md)).

Dithering does not replace film grain: it is one step high and takes away bands, and grain is a look.

The picture is rounded once, by the pass that writes the display, after the grain. With fast smoothing, or with a pass of the game after tone mapping, the picture stays light in floats until that last pass. This takes 14.7 MB more at 2560 × 1440. On an RTX 2080 SUPER it adds 0.02 ms with fast smoothing and 0.01 ms with a pass of the game, and such a pass itself takes about 0.03 ms more, because it reads and writes floats.

It costs 0.045 ms at 2560 × 1440 on an RTX 2080 SUPER with temporal smoothing and 0.055 ms without smoothing, which is four fifths of the time of tone mapping without it. Off, the pass rounds as it did before dithering; no cost of that could be measured.

## Depth of field

Put a `CameraLens` on a camera to keep one distance sharp and blur the rest. Distant lamps become discs. In the editor, select the camera and choose **Add Component > Camera Lens**. In a scene file:

```json
"CameraLens": { "aperture": 1.4, "focus_distance": 1.5 }
```

| Value | Default | What it does |
|---|---|---|
| `focus_distance` | `5.0` | The distance, in metres, at which things are sharp |
| `aperture` | `2.8` | The f-number. **Lower blurs more:** 1.4 is a strong blur, 16 almost none. It does not change the brightness; [`CameraExposure`](light-units.md#exposure) does |
| `focus_on` | none | An entity that stays sharp wherever it goes. `focus_distance` does not count then |
| `pull_seconds` | `0.3` | How long the focus takes to reach another entity when `focus_on` changes |

**With a wide view you see almost no blur**, as with a real camera. At 60 degrees, only things very close to the camera get soft. For a close-up, use a field of view of 40 degrees or less and focus nearer than 2 metres.

The blur shows in the game and in Play. The free view of the editor stays sharp, and so do [debug views](#debug-views) and cameras without perspective.

Text in the world is as sharp as a thing at its distance. Text that objects do not hide is always sharp. Glass is blurred as much as what is behind it.

[Sprites](sprites.md) have the blur of their own distance: a snowflake just before the camera gets large and thin, and one at the focus stays sharp. Two blurred sprites that touch show a faint seam, and so do the tiles of a layer. Keep a floor or a wall of sprites at the focus, or make it one sprite.

On an RTX 2080 SUPER at 2560 × 1440 it costs 0.35 ms in a wide view and 0.65 ms when the whole picture is blurred, and 60 MB of graphics memory. 420 snowflakes take 0.08 to 0.1 ms with a lens. A camera without the component pays nothing ([ADR-0179](../decisions/ADR-0179-the-lens-of-the-camera.md)).

In a running game, change the component. A new `focus_distance` counts at once, and a new `focus_on` pulls the focus:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::scene::EntityRef;

fn look_at(speaker: EntityRef, mut lenses: Query<&mut CameraLens>) {
    for mut lens in &mut lenses {
        lens.focus_on = Some(speaker);
    }
}
```

A blur is at most 4 % of the height of the picture wide. `largest_blur` changes that, up to 0.08, from code only.

## Automatic exposure

With `Exposure::Adapting`, the engine measures how bright the picture is and chooses the exposure from that, as the eye does. It takes a moment to get used to a bright place, and longer to get used to a dark one.

The exposure is the one that a light meter gives: the picture looks as it does with `CameraExposure` set to the EV100 that a meter shows for the scene ([Light units](light-units.md#exposure)). `output.exposure` makes it brighter or darker from there.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{AutoExposure, Exposure};

let mut config = RenderConfig::default();
config.exposure = Exposure::Adapting(AutoExposure {
    highest: 3.0, // dark places stay darker
    ..AutoExposure::default()
});
config.output.exposure = 0.5; // a little brighter than what was measured
```

| Field of `AutoExposure`, in `Exposure::Adapting` | Default | Meaning |
|---|---|---|
| `lowest` | `-8.0` | Smallest exposure in stops, for bright pictures, around the exposure of the camera |
| `highest` | `4.0` | Largest exposure in stops, for dark pictures, around the exposure of the camera |
| `speed_to_bright` | `3.0` | How fast it gets used to more light. At `1.0`, two thirds of the way take a second |
| `speed_to_dark` | `1.0` | How fast it gets used to the dark |

The darkest and the brightest tenth of the picture do not count, so a small lamp changes nothing.

## Local exposure

One exposure cannot show both a room lit by lamps and the daylit street outside its window: exposed for the room, the window is 4 stops above middle grey and the tone curve turns it white. With `LocalExposure::BilateralGrid`, regions far brighter than middle grey get a lower exposure of their own, and the detail inside them keeps its contrast ([ADR-0125](../decisions/ADR-0125-local-exposure-from-a-bilateral-grid.md)). A picture without such light stays as it is. See [Choosing effects](overview.md#choosing-effects) for project defaults and the [Feature Matrix](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#camera-and-picture) for exposure options.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LocalExposure, LocalExposureSettings};

let mut config = RenderConfig::default();
config.local_exposure = LocalExposure::BilateralGrid(LocalExposureSettings::default());
```

| Field of `LocalExposureSettings` | Default | Meaning |
|---|---|---|
| `highlights_from` | `1.0` | Stops above middle grey (0.18 after the exposure) at which a region is compressed. It comes in softly over one stop around it |
| `highlight_contrast` | `0.2` | The part of each stop above that a region keeps. `1.0` changes nothing |
| `region_contrast` | `0.8` | Inside a large bright region, the part of each stop that the base keeps for 3 stops below the level of the region: the sun and shade of a street seen through a window, and its dark glass, stay apart. `highlight_contrast` or less compresses them as much as the region |

The regions are found in a grid of 64 × 32 cells, each with 64 bins of brightness, so that a window and the wall around it are kept apart at their edge. A small lamp keeps more of its brightness than a large window, because a part of the measure comes from a blur of its surroundings. The level of a large bright region is the brightness of its brightest fifth, followed smoothly across the picture, so that the street seen through a window is compressed as a whole and keeps the differences inside it.

Glow (bloom) is compressed as light of its own brightness, so that the glow of a window that local exposure darkens does not stay bright over the dark frame around it.

## Anti-aliasing

| Property | FXAA | TAA |
|---|---|---|
| Method | Blurs edges in the finished image | Combines several slightly shifted frames |
| Thin lines and small details | Can break up | Smooth |
| Moving camera | No side effects | Follows the motion |
| Moving objects | No side effects | Follows the motion. Edges are a little softer |

`config.smoothing` chooses one: `Smoothing::Temporal` for TAA, `Smoothing::Fast(FxaaSettings)` for FXAA, or `Smoothing::None`. A fourth version, `Smoothing::FixedView`, smooths nothing: it draws a view of a fixed size and shows it by a whole factor, for pixel art ([A view of a fixed size](sprites.md#a-view-of-a-fixed-size)). To switch while the game runs, change `smoothing` in `RenderConfigResource`; the passes are then built again.

With TAA, things thinner than a pixel, such as wires and far railings, flicker about a third as much once the picture has stood still for about two seconds. They then also show more of their light, often twice as much. When the light changes, they follow within one to two seconds. They flicker as before in motion, and more the faster a slow drift is: from about 0.005 pixels a frame on as much as without this, where they are brighter than white, where they differ little from what is behind them, and where they are so thin that most samples miss them ([ADR-0186](../decisions/ADR-0186-thin-things-under-temporal-smoothing.md#limits)).

This is on by default. Turn it off where light changes for a single frame, such as a strobe or the flash of a gun: one of several such flashes can be lost with it. In a project, that is "Keep thin things" in the Project Settings, which shows it only with temporal smoothing, or `keep_thin_things` in `RenderConfig`. A scene can say it for itself, and counts more than the project:

```json
"SceneSmoothing": { "keep_thin_things": false }
```

A game can change it while it runs, with the resource `SceneSmoothing`. The passes are not built again. When it goes off in a running picture, thin things lose the added light over 32 frames ([ADR-0205](../decisions/ADR-0205-thin-things-come-and-go-step-by-step.md)). When it goes on, they flicker for two to three seconds more.

TAA does not know how transparent objects moved. It knows it of [sprites](sprites.md#motion) and of [texts in the world](../systems/text.md#text-in-the-world).

## Fog

Fog is part of the scene, not of the pipeline configuration. Add it to any entity:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::{FogMode, FogSettings};

let mut scene = SceneDocument::new("Fog");
let fog = FogSettings {
    enabled: true,
    mode: FogMode::ExponentialSquared,
    color: [1.0, 1.0, 1.0], // the albedo of the fog
    density: 0.02,
    height_falloff: 0.1, // thinner with height; 0 is the same everywhere
    base_height: 0.0,
    ..Default::default()
};
scene.spawn("Fog").component("FogSettings", &fog).build();
```

`FogMode::Linear` uses `start` and `end` instead of `density`. In the two exponential modes, `clear_distance` leaves the first metres from the camera without fog: what is nearer keeps its light, and the fog of what is farther counts from there (REQ-RND-151). It is 0 by default. The modes apply to the way through the fog: with a height falloff, the density falls above `base_height`, and the way is integrated along the ray, so a ray that rises leaves the fog.

The fog is lit by the scene's first directional light and by the sky and the ambient light around it, and `color` is its albedo (ADR-0129, REQ-RND-077): it follows the time of day and the colour of the sun, and glows towards the sun, the more so the larger `anisotropy` is (the `g` of the Henyey-Greenstein phase function, 0.6 by default). With `lit: false`, `color` is the light of the fog as the camera shows it, whatever the lights: for a stylised fog. By itself the fog has no shadows and no light of lamps; [light in the air](#light-in-the-air) adds both.

The sky is seen through the same fog, as a place at the far plane would be, so the fogged ground meets it at the horizon without a step (REQ-RND-078).

### Fog by a curve of distance

A route whose air is measured gives it as numbers: how much comes through and what is added, for red, green and blue, at some distances. `FogMode::Curve` draws that (REQ-RND-159, ADR-0229):

```rust
use vibe_engine::renderer::fog::{FogAway, FogCurve, FogKnot, FogMode, FogSettings};

let fog = FogSettings {
    enabled: true,
    mode: FogMode::Curve,
    lit: false,
    color: [0.92, 0.71, 0.53], // towards the sun
    over_sky: false,
    curve: FogCurve {
        knots: vec![
            FogKnot::new(8.0, [0.0, 0.0, 0.0]),
            FogKnot::new(100.0, [0.10, 0.13, 0.19]).with_away([0.07, 0.09, 0.12]),
            FogKnot::new(312.0, [0.55, 0.66, 0.90]).with_away([0.31, 0.36, 0.45]),
        ],
        away: Some(FogAway { color: [0.66, 0.82, 0.98], ..FogAway::default() }),
    },
    ..FogSettings::default()
};
```

- A knot is a distance from the camera in metres and the optical depth there for each colour: `exp(-depth)` of the light of a place comes through, and `color × (1 − exp(-depth))` is added. The depth is 0 at the camera, straight between the knots, and goes on with the last slope beyond the last. A scene holds up to 24 knots.
- With `away`, the fog has a second colour, and each knot a second depth, for a ray that looks away from the sun. Up to `towards_until` degrees from the sun (30 by default) the fog is the first, from `away_from` (130) the second, and between them the two are blended. Without a sun there is one direction.
- `density`, `height_falloff`, `base_height` and `clear_distance` play no part in this mode. `lit` and `anisotropy` do: lit, the colours are albedos as in the other modes.
- `over_sky: false` leaves the sky, the glow of the sun and the sky that level water mirrors as they are, in every mode. Use it where the colours of the fog are those of the sky already.
- Under the built-in sky with `aerial_perspective` on, the air of the sky model lies over the curve. Switch it off, or fit the curve with it; the engine says so in the log.
- The numbers are light before tone mapping. A design that measures its air on displayed pictures has to be fitted through the tone mapping of the scene.

A surface can stand for more air than its distance says, as a backing of trees stands for deep wood: see [the air of a look](materials.md#looks-light-in-bands) (REQ-RND-160).

### Light in the air

The cone of a lamp in haze, and the shadow of a roof in sunlit fog, need one setting more. It is off by default:

```rust,no_run
use vibe_engine::renderer::{LampShadows, LitAir, QualityTier, RenderConfig};

let config = RenderConfig {
    lit_air: LitAir::Volume,
    lamp_shadows: LampShadows::of(QualityTier::High),
    ..RenderConfig::default()
};
```

In the editor it is **Light in the air** in the project settings. It works with lit fog in the mode `FogMode::Exponential`.

- **Density.** Start near 0.01 to see cones. In a street at night seen from eye height, a density of 0.0032 leaves them faint and 0.0096 makes them plain.
- **Give lamps shadows.** A lamp without a shadow map lights the air through walls. Set `cast_shadows` on each lamp whose light a wall or a shade should stop. The [shared maps](shadows.md#point-and-spot-lights) go to the lamps nearest to the camera.
- **Shades.** The shade cuts the light only if it casts a shadow from that lamp.
- **The sun.** Where the sun's shadow maps keep its light away, the fog loses it.
- **Rooms.** With `IndirectLight::Probes` the fog has the light that arrives at its place: a closed room is dark, and a window or a bright floor lights the air beside it. Without probes the fog has the light of the open sky everywhere, also in a room.
- **Reach.** Lamps light the air up to 64 m from the camera. So do probes, in a scene that one grid of them holds. In a larger scene the grid follows the camera: the air has all of the probes' light up to 17.5 m to each side of the camera, less of it beyond, and that of the open sky from 22.5 m on. Up and down the grid is only 17.5 m high. In a scene higher than 12.5 m, the air has all of it only at the height of the middle of the grid, and none 5 m above or below that, so stairs and jumps near its floor change the air in small steps.
- **What does not show it.** Reflection probes, and objects mirrored in level water.
- **Cost.** With probes, 0.51 to 0.62 ms of a frame at 2560 × 1440 on an RTX 2080 SUPER and 0.72 to 1.03 ms on an Apple M5, without lamps in view, and about 20 MB of memory. Without probes, up to 0.98 ms on the RTX card with 13 lamps in view, and about 14 MB.

## Debug views

| `VIBE_DEBUG_MODE` | Shows |
|---|---|
| `depth` | Distance from the camera. Near is bright |
| `hiz` | Depth pyramid used by SSR. Choose the level with `VIBE_DEBUG_HIZ_MIP` |
| `overdraw` | How many surfaces cover each pixel, including hidden ones |
| `shadow_cascades` | Which shadow cascade each pixel uses |
| `shadow_atlas` | The directional shadow maps |

The same views are available as `config.debug.mode`, with the values of `DebugVisualization`: `Depth`, `HiZ`, `Overdraw`, `ShadowCascades` and `ShadowAtlas`.
