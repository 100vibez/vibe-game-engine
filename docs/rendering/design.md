# Renderer Design

> **Status: accepted** on 2026-12-03. This page describes the renderer that Vibe should grow into. It is not what the engine does today: for that, see the [rendering status](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/status/rendering.md), and the [Rendering Overview](overview.md) for how to use it.

The page is the shared picture behind the rendering work. Requirements say what must be true, decision records say why a choice was made, and issues track the work. Each of them should be a step towards this design. If one does not fit, either it or this page has to change.

> **Under review.** The techniques named on this page were chosen without comparing sources. The [survey of 2026-12-03](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md) checked them against published work. [How a technique is chosen](#how-a-technique-is-chosen) lists which are confirmed and which are open.

## Goal

A renderer for the most advanced 3D games of the next ten years, that a game can extend and change without changing the engine. Desktop comes first, and the web follows.

That means four things:

1. **Flexibility.** Effects, materials, whole views and the techniques behind the picture can be added, removed and replaced from outside the renderer.
2. **Scale.** The cost of a frame follows what is visible and what has changed, not the size of the world.
3. **Picture quality.** Physically based light, stable images in motion, and quality levels that fit different machines.
4. **Predictability.** No pauses when something new appears, and a known cost for every part.

Vibe is new and has no old games to stay compatible with. An interface that stands in the way is changed, not worked around, for as long as no released game depends on it.

A renderer alone does not make an AAA game. Animation, tools, content and physics matter as much. The renderer's part is to never be the reason that such a game is impossible.

### The reference scene

Progress is measured with a real scene: [Intel Sponza](https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-research/samples.html), an atrium made for physically based rendering, which Intel offers under a Creative Commons Attribution license. It comes as glTF, so every engine can load the same file. It grows in stages:

| Stage | Scene | What it tests | After step |
|---|---|---|---|
| A | Base scene | Materials, textures, the sun and its shadows | 2 |
| B | Base scene, at the speed of other engines | The path from the scene to the GPU | 6 |
| C | With curtains, ivy, trees and candles | Cut-out leaves, dense geometry, many lights | 7 |
| D | Larger scenes, such as Amazon Bistro | Size, detail, streaming | 9 |

The same scene is measured in other engines, one after the other:

- Same machine, file, camera path, resolution and light.
- Frame time on the CPU and the GPU (average and slowest 1%), memory, loading time, and the pictures side by side.
- Two comparisons: the same work, with matching settings, and the best picture each engine reaches at 60 frames per second.

The aim is to reach their level on the same hardware first, and to go beyond it afterwards. The projects for the other engines and their results are kept in a separate repository.

### Targets

The reference scene does not test every kind of size. These targets are measured with generated scenes, at 2560×1440 and 60 frames per second on a mid-range desktop graphics card. They are adjusted after the first measurements.

| What | Today | Target |
|---|---|---|
| Objects in the scene | 10,000 take 8.5 ms per frame on an Apple M5, with all effects. More were not measured | 100,000 |
| Objects visible at once | Invisible ones are skipped | 10,000, with at most 2 ms of CPU time for the renderer |
| Lights that reach the visible area | 1,024 take 1.1 ms at 1920×1080 on an Apple M5 | 1,000 |
| Views per frame | One camera | Any number: split screen, mirrors, editor viewports, probes |
| Loading during play | On the main thread, while the frame waits | In the background, with a fixed time and memory budget |
| Pauses when something new appears | Passes and shaders are created when first needed | None longer than one frame |

Values without another source come from the [assessment of 2026-12-03](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/renderer-assessment-2026-12-03.md), on an Apple M5.

## What stays and what changes

The shading, the effects and the automated picture tests are a good base and stay. What changes is how data reaches them.

| Stays | Changes |
|---|---|
| Shading maths, image-based light, shadow filtering | How a scene is stored and sent to the GPU |
| SSAO, SSR, bloom, tone mapping | How passes get their inputs, and who can add one |
| The scene format and the components `Mesh`, `Material` and lights | How shaders are written, shared and compiled |
| `wgpu`, and WGSL as the shader language | How assets are loaded |
| Picture tests for every feature | The order of temporal anti-aliasing and tone mapping |

There is no big rewrite. Each step replaces one part, keeps the picture tests green and is merged on its own.

## Layers

```text
 Game world (ECS)        entities, transforms, components
        │
        │  extraction: only what changed
        ▼
 Render scene            tables of instances, meshes, materials, lights
        │                                    ▲
        │  upload: only what changed         │ handles
        ▼                                    │
 GPU scene               the same tables     Assets: loaded in the background
        │                in GPU buffers
        ▼
 Views                   camera, shadow map, probe, editor viewport
        │                each with its own list of visible objects
        ▼
 Features                shadows, ambient occlusion, reflections, bloom, ...
        │                each adds passes for a view
        ▼
 Frame graph             orders the passes, owns their textures
        │
        ▼
 wgpu                    Vulkan, Metal, DX12, later WebGPU
```

Rules between the layers:

- A layer knows only the one below it. The frame graph knows nothing about entities, and the game world knows nothing about passes.
- Everything above the frame graph is data that stays from one frame to the next. Only changes travel down.
- The editor and the game use the same layers. An editor viewport is one more view.

## Parts that can be replaced

Nobody knows which techniques games will use in ten years. The design does not guess. It puts a border around each part that is likely to change, so that a new technique replaces one part and not the renderer.

| Part | First version | What can replace or join it | The border that stays |
|---|---|---|---|
| Solid objects to pixels | Surface data for each pixel, then light | Visibility buffer, clusters of triangles with streamed detail, mesh shaders | In: the tables and a list of visible objects. Out: depth, surface data, lit image |
| Visible objects | Frustum test on the CPU | Tests on the GPU | In: a view. Out: a list to draw |
| Textures in shaders | One group per material | One large table | One shader function that reads a texture of a material |
| Shading models | Standard, then cloth, skin, hair, clear coat | Models that a game brings | A shader module with a fixed set of functions |
| Shadows | Cascades and an atlas | Virtual shadow maps, traced rays | "How much of this light reaches this point" |
| Indirect light | Sky, probes, screen-space effects | Traced rays, caches of light in the world | "The light that arrives here from this direction" |
| Smoothing and upscaling | Temporal anti-aliasing | Upscalers of GPU vendors, learned ones | In: HDR image, depth, motion. Out: the full-size image |
| The frame as a whole | The engine's standard list of features | A list that a game writes | Features and the frame graph |

Rules for these borders:

- A border is data or a small set of shader functions, never knowledge of how the other side works.
- The engine's own versions use the same border as a replacement. They have no private way in.
- All versions of a part pass the same picture tests.
- A border is built when its first version is built or changed. The second version is written only when something needs it.
- The choice is made when the frame is put together, not for every object, so that flexibility costs nothing while drawing.

### What this means for wgpu

`wgpu` is the part that limits new techniques most. In version 30, ray queries are an experiment (on Vulkan, Metal and DirectX 12, not on the web), mesh shaders written in WGSL work on Vulkan only, and the upscalers of GPU vendors need access to the API below it.

- `wgpu` stays the base. It gives one code for all desktop systems and the web.
- Only the GPU scene and the frame graph create `wgpu` objects. Features ask the graph for them.
- A feature may use the API below `wgpu` on one platform, if it stays behind its border and another version exists for the rest.
- If the reference scene shows a gap that cannot be closed in `wgpu`, a decision record compares the ways out, such as adding what is missing to `wgpu`.

## How a technique is chosen

The borders above say where a technique can be replaced. Which one is used is decided by a study, as [ADR-0005](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0005-choosing-rendering-techniques.md) demands: published work first, then at least two candidates, then a comparison with a path-traced reference, then the code. Our own ideas start from the best published result and have to beat it in the same comparison.

| Choice on this page | State |
|---|---|
| Data that stays on the GPU, materials by number | Confirmed |
| Temporal anti-aliasing on HDR, upscaling, motion of objects | Confirmed, and needed earlier than step 8 |
| Physical light units, automatic exposure | Confirmed. Automatic exposure is built |
| Solid objects are lit once for each pixel (deferred) | Built, see [ADR-0006](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0006-light-and-frame.md). Comparing it with a visibility buffer is **open** |
| Stable cascades for the sun, kept between frames | Built, see ADR-0006. Comparing them with virtual pages is **open** |
| Atlas and clusters for other lights | Confirmed as a base. **Open** as the way to 1,000 lights with shadows |
| Ambient occlusion | Decided by its [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-ambient-occlusion.md). Motion is not measured yet |
| Reflections in screen space | **Open** in their details |
| Probes for indirect light | Built, see ADR-0006. Comparing them with caches of light on the screen is **open** |
| Shading models | Incomplete: occlusion of specular light is missing. Rough surfaces keep their energy |
| Area lights, physical atmosphere, refraction, HDR displays | **Open.** They belong to the design, and no source was studied yet |

## Render scene

The render scene is the renderer's own copy of what can be drawn. It is the most important change, because everything else builds on it.

| Table | One row holds |
|---|---|
| Instances | World transform now and in the previous frame, bounds, mesh, material, flags such as "casts shadows" |
| Meshes | Where the vertices and indices are, the parts of the mesh, bounds, levels of detail |
| Materials | Values and the numbers of its textures in the texture table |
| Lights | Position, direction, colour, range, shadow information |

- Rows have handles that stay valid until the object is removed.
- **Extraction** runs once per frame. It finds added, changed and removed entities with the change detection of the ECS and touches only their rows.
- **Upload** sends only changed rows. A frame in which nothing moves creates no GPU object and uploads only the data of its views.
- A model with several materials is several instances that share one transform. The scene still has one entity.
- All meshes live in a few large buffers, so that drawing another mesh does not need another binding.
- A material refers to its textures by number. Where the machine has large texture tables, all textures live in one, and objects with different materials can be drawn together. Elsewhere, objects are grouped by material.

This also gives the renderer a border. Later, the next frame of the game can be computed while the renderer still works on the last one.

## Visibility

Each view has its own list of visible objects.

1. **Frustum.** Objects outside the view are skipped. First on the CPU, which is enough for tens of thousands of objects.
2. **Sorting and batching.** Visible objects are grouped by pipeline and mesh, and drawn as instances. Solid objects are sorted from front to back, transparent ones from back to front.
3. **Level of detail.** Small objects use simpler meshes, and very small ones are dropped.
4. **On the GPU.** The same tests run in a compute pass that writes the draw commands. Objects hidden behind others are skipped with the depth of the previous frame, and what became visible is drawn in a second round.

Step 4 uses the same tables as step 1. It is an optimisation that can be added without changing the layers around it.

## Views

A view is a position to look from, a target to draw into, a list of features and a quality level. The main camera, each shadow cascade, each face of a point light's shadow, a reflection probe, a mirror, a thumbnail and an editor viewport are all views.

- The same code finds visible objects and draws them for every view.
- A view that did not change can be skipped. Shadow maps of still lights and still objects are kept and not drawn again.
- A view has its own resolution. The main view can be drawn smaller and scaled up at the end.
- History, such as the previous image for temporal anti-aliasing, belongs to the view.

## Frame graph

The frame graph turns the passes of all features into one frame.

- A pass **declares** what it reads and writes, with typed handles. It gets exactly that, and nothing else. There is no shared map of names.
- Writing creates a new version of a resource. "The image after fog" and "the image after bloom" are different things, so that the order follows from what a pass asks for.
- A pass whose result nobody uses is left out, together with everything it alone needed.
- The graph creates the textures, with sizes relative to the view. Textures that are not needed at the same time and have the same size and format are used again.
- The graph begins the render passes and creates the bind groups, and keeps both for as long as their resources stay the same.
- History is a kind of resource: "this texture, as it was in the last frame".
- A resize creates new textures. It does not create passes or pipelines again.
- A mistake, such as reading something nobody wrote, is an error when the graph is built and names the pass.

The graph can measure every pass, because it is the one that starts them.

## Features

A feature is a piece of the picture that can be switched on and off: shadows, ambient occlusion, fog, a game's own outline effect. The engine's effects and those of a game use the same interface.

This sketch shows the idea. The interface, the slots that the engine's own features fill, and the steps to get there are in [ADR-0010](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0010-borders-in-the-renderer.md). By that decision, this half of step 5 comes before steps 3 and 4.

```rust,ignore
/// A part of the picture that adds passes to a view.
trait RenderFeature {
    /// Settings a game can change while it runs.
    type Settings;

    /// Updates buffers that live longer than a frame.
    fn prepare(&mut self, scene: &RenderScene, settings: &Self::Settings);

    /// Adds passes. `frame` offers what other features produced, such as
    /// the depth, the normals or the lit image, and takes what this one makes.
    fn build(&self, graph: &mut FrameGraph, view: &View, frame: &mut FrameTargets);
}
```

- A feature says where it belongs by what it reads and writes, or by naming a fixed point such as "after solid objects" or "before tone mapping".
- A feature says what it needs from the machine. Where that is missing, it uses another way or is left out, and the engine reports it.
- A feature brings its own shaders. They can import the engine's shader library.
- Removing a feature removes all of its cost.

## A frame of the main view

```text
 1  Upload changes, skinning                                        compute
 2  Visible objects                                                 CPU, later compute
 3  Shadow maps that changed
 4  Depth, normals, roughness and motion of solid objects
 5  Depth pyramid                                                   compute
 6  Lights per cluster                                              compute
 7  Ambient occlusion, contact shadows
 8  Solid objects, lit                      ──► HDR image
 9  Sky, reflections, indirect light
10  Fog and light in the air
11  Transparent objects and particles
12  Temporal anti-aliasing and upscaling    ──► full resolution
13  Depth of field, motion blur, bloom
14  Exposure, tone mapping, colour grading  ──► display image
15  Interface and debug views
```

Only 4, 8 and 14 are always there. Everything else is a feature.

### How solid and transparent objects are shaded

Solid objects are drawn once to store their surface: normals, roughness, colour. The light is then computed for each pixel of the screen. Transparent objects compute it while they are drawn, with the same functions. The view is cut into small blocks, each with a list of the lights that reach it, and both ways look only at the lights of their block.

| Option | For | Against |
|---|---|---|
| Forward with a depth pass (the first version) | One way for all objects. Little memory | Each triangle of a pixel is shaded again. In Sponza, the light takes 6.7 ms |
| **Deferred** (in use, [ADR-0006](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0006-light-and-frame.md)) | Light does not depend on the geometry. In Sponza, it takes 3.1 ms. Ambient occlusion and reflections need the surface data in any case | More memory. A material that needs other surface data needs another way |
| Visibility buffer | Best for extremely detailed geometry | Needs the most infrastructure. Skinning, cut-out leaves and special materials are harder |

The render scene, with its tables of meshes, materials and textures, is also what a visibility buffer needs. It can replace the first pass later, without changing the light. The forward way stays as a setting, so that the two can be compared on other machines.

## Light

- **Direct light.** Lights are in a table of any length, sorted into clusters. Units are physical: lux for the sun, lumen for lamps. Exposure adapts to the scene.
- **Area lights.** Lamps have a size: rectangles, discs and tubes. Their highlights have the shape of the lamp, which a point cannot give, and their shadows get softer with the distance.
- **Shadows.** The sun has stable cascades. All other shadow maps share one atlas, where a light gets space according to its size on the screen. Maps are drawn only when something in them changes.
- **Indirect light.** Today, a grid of light probes measures it with rays. The goal is layers that each improve on the one before: sky, reflection probes, a grid of light probes that can be baked or updated during play, and screen-space effects for the details.
- **Atmosphere.** The sky is computed from the sun and the air, so that it fits every time of day. It also lights the scene and colours what is far away. A sky picture stays possible.
- **Ray tracing** is optional. In `wgpu` it is experimental. It works on Vulkan, Metal and DirectX 12 if the GPU has it, and not on the web. It can replace shadows, reflections or indirect light behind their borders. No part of the picture may depend on it.

## Materials

- A **shading model** defines how a surface reacts to light: standard, cloth, skin, hair, clear coat, unlit. The engine brings a small number of them, and a game can add its own.
- A **material** chooses a shading model and gives it values and textures. Many objects share one material, and changing it changes all of them.
- A **surface function**, written in WGSL, can compute the values of a material, for example to blend moss onto stone. It runs the same way in every pass, so that shadows and depth match the picture.
- The `Material` component stays as the simple way for a scene to describe a surface.
- A model that has no `Material` in the scene uses the materials of its file ([ADR-0003](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0003-model-materials.md)). The file is the lowest layer. Shared materials, and changes to a single part of a model, are layers above it that come later. The layer closest to the entity wins.

**Refraction.** Glass and water show what is behind them, bent by the surface and tinted by its thickness. They are drawn after the solid objects and read the picture of them. How rough glass and several layers behind each other work is open.

A visual editor for materials would produce surface functions. It is not part of this design.

## Shaders

- Shaders are modules that import each other. Each piece of maths exists once.
- Variants, such as "with a normal map" or "cut-out", are made from one source by a key. Only variants that are used are created.
- Compiled pipelines are kept, and shared between views and features.
- Pipelines are created in the background. Until one is ready, the object is drawn with a simpler one or skipped for a moment. A frame never waits.
- During development, a changed shader is loaded while the game runs. An error keeps the old one and is reported.

## Assets

```text
 Source files        glTF, PNG, HDR
      │  import, once, when a file changes
      ▼
 Engine files        compressed textures with mipmaps, meshes with levels of detail
      │  load in the background
      ▼
 CPU memory
      │  upload with a budget per frame
      ▼
 GPU memory          a budget in total; the least useful details leave first
```

- The renderer uses handles. An asset that is not ready has a placeholder, and the picture improves when it arrives.
- Textures are compressed for the GPU and loaded from the smallest mipmap upwards.
- The asset identifiers and pack files that exist in `vibe-assets` are the base for this.
- Loading a source file directly keeps working during development.

## Text

Text is a part of the engine, for the debug overlay, for games, and later for interfaces inside games. The editor has its own toolkit. The proposal behind this section is [ADR-0004](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0004-text-rendering.md).

- **Fonts** come with the engine or the game. The same text looks the same on every machine.
- **Layout** turns a text into glyphs with positions. It needs no GPU, can be asked for the size of a text, and is kept until the text changes.
- **Drawing** is a feature. On the screen, text is drawn after tone mapping, at the resolution of the display. In the world, it is drawn with the transparent objects.
- Small text uses pictures of glyphs in their exact size. Text in the world uses distance fields, which stay sharp at every size.

## Large worlds and stable images

- **Depth is reversed** (1 near, 0 far), which keeps precision over long distances.
- **Positions are sent relative to the camera**, so that objects do not shake far from the origin.
- **Every object knows where it was** in the previous frame. Temporal anti-aliasing, upscaling and motion blur need it.
- **Temporal anti-aliasing works on the HDR image**, before bloom and tone mapping. It can also scale a smaller image up.

## Platforms and quality

The renderer is built for **desktop first**: Vulkan, Metal and DX12 through `wgpu`. The **web** is on the [engine roadmap](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/roadmap/engine.md). It is not urgent, but no decision may close the door to it.

What a machine offers is sorted into three levels:

| Level | What it offers | Where |
|---|---|---|
| **Base** | What WebGPU promises everywhere: compute, up to 8 storage buffers and 16 textures per shader stage, 4 bind groups | Everywhere, and later the web |
| **Full** | Large tables of textures, larger limits | Windows, Linux, macOS |
| **Extra** | Draw counts on the GPU, 64-bit atomics, mesh shaders, ray queries | Where present |

- Every scene can be drawn at the base level. It may be slower, and its large effects may be missing.
- The targets on this page are for the full level. The base level never holds it back: a faster way may be added above it.
- The base level can be chosen on a desktop machine. CI draws the picture tests with it, so that it keeps working before there is a web version.
- New code does not wait for files or for the GPU on the main thread, and reads files only through the asset loader. A browser allows neither.

Today's renderer is close to the base level. It asks for no extra features, and the only limit it raises is the number of bind groups, because it uses five.

**Consoles** are not possible with `wgpu` today. Keeping `wgpu` inside the GPU scene and the frame graph leaves that door open, but it is not a goal.

**HDR displays** show brighter light and more colours than a normal screen. The last step of a frame therefore has two outputs: one for normal screens and one for HDR. The brightness of the screen is an input of tone mapping, and the interface keeps its own brightness. What `wgpu` offers for this on each platform has to be checked first.

Quality levels change numbers, such as resolutions, distances and sample counts. They do not change which code runs, as far as possible, so that every level is tested.

## Robustness

- A lost surface is configured again. A lost device is reported and, where possible, the renderer is created again from the render scene.
- A failing feature is switched off and reported once. The rest of the frame is still drawn.
- Limits, such as the number of lights in a cluster, are handled in a defined way and reported.

## Measuring and testing

- **Picture tests** for every feature, as today. A step is done only when they pass.
- **Counters** for every frame: draw calls, visible objects, uploaded bytes, created GPU objects. They are the same on every machine, so CI can check them.
- **Timings** for every pass on the CPU and the GPU, shown in the debug overlay. They are compared on real machines, because the software driver of CI says little about speed.
- **Benchmarks** with a fixed camera path: generated scenes for many objects, lights and materials, and the reference scene. A script fetches the reference scene, because it is too large for the repository.

## Order of the work

| Step | Result | Done when | Needs |
|---|---|---|---|
| 1. Measure | Benchmarks, counters, timings per pass, comparison with a path-traced reference | Every later step can show its effect on speed and on the picture | None |
| 2. Reference scene | Materials and textures of models, cut-out and double-sided surfaces | Stage A: the base scene of Sponza looks right and is measured | None |
| 3. Render scene | Tables that stay on the GPU, frustum test, instances, parts of a model | 10,000 cubes without effects take at most 4 ms on the machine of the assessment. A still scene creates no GPU objects | 1, 2 |
| 4. Shader library | Modules, variants, kept pipelines, reversed depth, at most four bind groups | Each piece of shader maths exists once. The picture tests pass at the base level | 1 |
| 5. Frame graph | Typed resources, views, features from outside, cheap resize | A test adds an effect without changing the engine. Two views in one frame | 3, 4 |
| 6. Assets and materials | Background loading, compressed textures, the texture table, shared materials, HDR skies | Loading causes no pause. Stage B | 3, 4 |
| 7. Light | Clusters, shadow atlas with kept maps, physical units, automatic exposure, area lights, output for HDR displays | 1,000 lights within the target. Stage C | 3, 4 |
| 8. Motion | Motion of objects, skinning, temporal anti-aliasing on HDR, upscaling | Moving objects leave no trail | 3, 5 |
| 9. GPU-driven drawing | Visibility on the GPU, hidden objects, levels of detail | 100,000 objects within the target. Stage D | 3, 5, 6 |
| 10. Indirect light and air | Reflection probes, light probes, physical atmosphere, fog with light in it | Indoor scenes look right without hand-placed fill lights | 5, 7 |
| 11. World content | Decals, particles, terrain, vegetation, refraction, water, depth of field, motion blur | One feature at a time | 5, most need 8 |
| 12. Web | The renderer in a browser, at the base level | The picture tests pass in a browser | 5, 6 |

```text
 1 ──┬──► 3 ──┬──► 5 ──┬──► 8 ──► 11
 2 ──┤        │        ├──► 9   (also needs 6)
     │        │        ├──► 10  (also needs 7)
     │        │        └──► 12  (also needs 6)
     └──► 4 ──┼──► 6
              └──► 7
```

**Text** has its own order next to these steps. The overlay comes first, because step 1 shows its times there. Text on the screen for games follows, and text in the world needs step 5.

Steps 1 and 2 can be done at the same time, and so can 3 and 4, because one is about data and the other about shader text. Steps 5, 6 and 7 can be done side by side once 3 and 4 are done. Step 12 can wait for as long as the rules for the base level are kept.

Each step becomes one or more requirements, a decision record for each lasting choice, and issues of a size that fits one pull request.

## Decisions behind this page

| Decision | Choice | Main cost |
|---|---|---|
| Rewrite or replace in steps | In steps, with the picture tests as the safety net | Old and new parts live side by side for a while |
| Platforms | Desktop first, with a base level that fits the web | Two ways to reach textures, both tested |
| Graphics API | `wgpu`, kept inside two layers | New GPU features arrive later than in the native APIs |
| Shading | Deferred for solid objects and clustered forward for transparent ones (ADR-0006), with room for a visibility buffer | Extremely dense geometry has to wait |
| Textures | One large table at the full level | Objects are grouped by material at the base level |
| Extension | The same borders for the engine and for games | They need care, and change until a released game depends on them |
| Progress | A reference scene, compared with other engines on the same machine | The scene has to be kept equal in every engine |
