# Renderer Design

> **Status: proposed.** This page describes the renderer that Vibe should grow into. It is not what the engine does today: for that, see the [Rendering Overview](overview.md).

The page is the shared picture behind the rendering work. Requirements say what must be true, decision records say why a choice was made, and issues track the work. Each of them should be a step towards this design. If one does not fit, either it or this page has to change.

## Goal

A renderer for large, high-end 3D games on desktop that a game can extend without changing the engine.

That means four things, in this order:

1. **Scale.** The cost of a frame follows what is visible and what has changed, not the size of the world.
2. **Flexibility.** Effects, materials and whole views can be added, removed and replaced from outside the renderer.
3. **Picture quality.** Physically based light, stable images in motion, and quality levels that fit different machines.
4. **Predictability.** No pauses when something new appears, and a known cost for every part.

A renderer alone does not make an AAA game. Animation, tools, content and physics matter as much. The renderer's part is to never be the reason that such a game is impossible.

### Targets

Measured on a mid-range desktop graphics card at 2560×1440 and 60 frames per second. The numbers are proposals until the first measurements on such a machine.

| What | Today | Target |
|---|---|---|
| Objects in the scene | 10,000 take 84 ms per frame, without effects | 100,000 |
| Objects visible at once | Invisible ones cost the same as visible ones | 10,000, with at most 2 ms of CPU time for the renderer |
| Lights that reach the visible area | 100 in the whole scene. 64 on a full 4K screen take 26 ms | 1,000 |
| Views per frame | One camera | Any number: split screen, mirrors, editor viewports, probes |
| Loading during play | On the main thread, while the frame waits | In the background, with a fixed time and memory budget |
| Pauses when something new appears | Passes and shaders are created when first needed | None longer than one frame |

The values for today come from the [assessment of 2026-12-03](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/renderer-assessment-2026-12-03.md), on an Apple M5.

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
 wgpu                    Vulkan, Metal, DX12
```

Rules between the layers:

- A layer knows only the one below it. The frame graph knows nothing about entities, and the game world knows nothing about passes.
- Everything above the frame graph is data that stays from one frame to the next. Only changes travel down.
- The editor and the game use the same layers. An editor viewport is one more view.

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
- Textures live in one table. A material refers to them by number, so that objects with different materials can be drawn together.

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

This sketch shows the idea. The final interface is a decision record of its own.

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

### Why clustered forward shading

Vibe shades solid and transparent objects in the same way: the view is cut into small blocks, each block has a list of the lights that reach it, and a pixel only looks at the lights of its block.

| Option | For | Against |
|---|---|---|
| **Clustered forward** with a small set of surface data (chosen) | One set of shaders for solid, transparent and special materials. Close to what exists. Little memory | Hidden pixels must be avoided with a depth pass. Very small triangles are expensive |
| Deferred | Cost of light does not depend on the geometry | A second path is needed for transparent objects and special materials. More memory and bandwidth |
| Visibility buffer | Best for extremely detailed geometry | Needs the most infrastructure. Skinning, cut-out leaves and special materials are harder |

The render scene, with its tables of meshes, materials and textures, is also what a visibility buffer needs. It can be added later for solid objects, without changing materials or lights. The `Deferred` and `Hybrid` settings, which have no effect today, are removed until there is something behind them.

## Light

- **Direct light.** Lights are in a table of any length, sorted into clusters. Units are physical: lux for the sun, lumen for lamps. Exposure adapts to the scene.
- **Shadows.** The sun has stable cascades. All other shadow maps share one atlas, where a light gets space according to its size on the screen. Maps are drawn only when something in them changes.
- **Indirect light.** It comes in layers that each improve on the one before: sky, reflection probes, a grid of light probes that can be baked or updated during play, and screen-space effects for the details.
- **Ray tracing** is optional. In `wgpu` it is experimental and works on Vulkan only. No part of the picture may depend on it.

## Materials

- A **shading model** defines how a surface reacts to light: standard, cloth, skin, hair, clear coat, unlit. The engine has a small fixed number of them.
- A **material** chooses a shading model and gives it values and textures. Many objects share one material, and changing it changes all of them.
- A **surface function**, written in WGSL, can compute the values of a material, for example to blend moss onto stone. It runs the same way in every pass, so that shadows and depth match the picture.
- The `Material` component stays as the simple way for a scene to describe a surface.
- A model that has no `Material` in the scene uses the materials of its file.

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

## Large worlds and stable images

- **Depth is reversed** (1 near, 0 far), which keeps precision over long distances.
- **Positions are sent relative to the camera**, so that objects do not shake far from the origin.
- **Every object knows where it was** in the previous frame. Temporal anti-aliasing, upscaling and motion blur need it.
- **Temporal anti-aliasing works on the HDR image**, before bloom and tone mapping. It can also scale a smaller image up.

## Platforms and quality

The renderer is built for **desktop first**: Vulkan, Metal and DX12 through `wgpu`.

| Group | Examples | Rule |
|---|---|---|
| Required | Compute, storage buffers, a large table of textures | The engine reports clearly if the machine cannot do it |
| Used when present | Draw counts on the GPU, timing inside passes, mesh shaders, ray queries | A feature has another way to work, or is switched off |

Consequences:

- The **web** is not a target. Browsers do not offer large tables of textures, and supporting both ways would double the most important part of the renderer.
- **Consoles** are not possible with `wgpu` today. The frame graph and the GPU scene are the only parts that talk to `wgpu` for drawing, which keeps that door open, but it is not a goal.

Quality levels change numbers, such as resolutions, distances and sample counts. They do not change which code runs, as far as possible, so that every level is tested.

## Robustness

- A lost surface is configured again. A lost device is reported and, where possible, the renderer is created again from the render scene.
- A failing feature is switched off and reported once. The rest of the frame is still drawn.
- Limits, such as the number of lights in a cluster, are handled in a defined way and reported.

## Measuring and testing

- **Picture tests** for every feature, as today. A step is done only when they pass.
- **Counters** for every frame: draw calls, visible objects, uploaded bytes, created GPU objects. They are the same on every machine, so CI can check them.
- **Timings** for every pass on the CPU and the GPU, shown in the debug overlay. They are compared on real machines, because the software driver of CI says little about speed.
- **Benchmark scenes** that are part of the repository: many objects, many lights, many materials, and a moving camera.

## Order of the work

| Step | Result | Done when | Needs |
|---|---|---|---|
| 1. Measure | Benchmark scenes, counters, timings per pass | Every later step can show its effect | None |
| 2. Render scene | Tables that stay on the GPU, frustum test, instances, parts of a model | 10,000 cubes without effects take at most 4 ms on the machine of the assessment. A still scene creates no GPU objects | 1 |
| 3. Shader library | Modules, variants, kept pipelines, reversed depth | Each piece of shader maths exists once | 1 |
| 4. Frame graph | Typed resources, views, features from outside, cheap resize | A test adds an effect without changing the engine. Two views in one frame | 2, 3 |
| 5. Materials and assets | Materials and textures of models, background loading, compressed textures, HDR skies | A model looks like in the program it was made with. Loading causes no pause | 2 |
| 6. Light | Clusters, shadow atlas with kept maps, physical units, automatic exposure | 1,000 lights within the target | 2, 3 |
| 7. Motion | Motion of objects, skinning, temporal anti-aliasing on HDR, upscaling | Moving objects leave no trail | 2, 4 |
| 8. GPU-driven drawing | Visibility on the GPU, hidden objects, levels of detail | 100,000 objects within the target | 2, 4 |
| 9. Indirect light and air | Reflection probes, light probes, fog with light in it | Indoor scenes look right without hand-placed fill lights | 4, 6 |
| 10. World content | Decals, particles, terrain, vegetation, water, depth of field, motion blur | One feature at a time | 4, most need 7 |

```text
 1 ──┬──► 2 ──┬──► 5
     │        ├──► 6 ──────┐
     └──► 3 ──┤            ├──► 9
              └──► 4 ──┬───┘
                       ├──► 7 ──► 10
                       └──► 8
```

Steps 2 and 3 can be done at the same time by different people, because one is about data and the other about shader text. So can steps 4, 5 and 6, once 2 and 3 are done.

Each step becomes one or more requirements, a decision record for each lasting choice, and issues of a size that fits one pull request.

## Decisions that this page proposes

| Decision | Proposal | Main cost |
|---|---|---|
| Rewrite or replace in steps | In steps, with the picture tests as the safety net | Old and new parts live side by side for a while |
| Platforms | Desktop first. No web | Games cannot run in a browser |
| Shading | Clustered forward, with room for a visibility buffer | Extremely dense geometry has to wait |
| Textures | One large table | Needs a feature that older machines lack |
| Extension | Features with the same interface for engine and games | The interface has to stay stable |
