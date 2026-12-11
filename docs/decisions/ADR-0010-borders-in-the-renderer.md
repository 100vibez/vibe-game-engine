# ADR-0010: A frame is put together from features, and each job of the frame has a slot with a default

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-05: option 2, the limits of REQ-RND-031, and the start of steps 0 to 2 |
| Date | 2026-12-05 |
| Serves | REQ-RND-029, REQ-RND-030, REQ-RND-031 |

## Context

The [Renderer Design](../rendering/design.md) asks for parts that can be replaced: a border around each part that is likely to change, the engine's own version behind the same border as any other, and the choice made by a setting with a default. It leaves the interface of a feature to "a decision record of its own". This is that record.

The code has no such border. What is there, on `develop` of 2026-12-05:

- **One function puts the frame together.** `build_forward_plus_pipeline` in `pipeline_builder.rs` has 730 lines and names all 19 passes. The same block of about 15 lines, which creates a pass when it first runs, is written about 20 times in it.
- **The frame graph does not order by data.** Passes hand textures to each other through `PassResources`, a bag with 29 fields and two maps with names as keys. The graph cannot see this, so the builder invents buffers of 4 bytes (`order_shadow`, `order_opaque`, eight more) that passes pretend to read and write, to force an order.
- **A feature is a switch.** `FeatureToggles` has `ssao: bool`. There is no place to say which technique does the job, and no place where a game could put its own.
- **Settings exist twice.** `RenderPipelineConfig` is what a game sets. `RenderSettings` is built from it and is what passes read. Bloom, tone mapping, anti-aliasing and quality each have two types.
- **Techniques meet inside one shader.** Shadows of the sun, contact shadows, clusters of lamps, fog, probes and the sky are all inside `pbr_forward.wgsl`, with 1,150 lines.

Two studies have already produced more than one answer for the same job: two encoders for textures (ADR-0008), and several ways to gather indirect light (ADR-0009, open). The second one has nowhere to go.

The maintainer decided on 2026-12-05 that the structure of the code comes before new techniques.

## Options considered

1. **Choices inside the present builder.** Each switch becomes an enum, and the function gets a `match` for each. Small, and no picture can change. The function grows with every technique, a game still cannot add anything, and the passes keep talking through the bag.
2. **Slots and features, on the frame graph that is there.** The jobs of a frame are named. Each job is a slot, and a slot holds one feature that does it. A feature adds its passes and says which textures it reads and writes, with typed handles. The builder becomes a short list of slots in a fixed order. The graph, the passes and the shaders stay as they are at first.
3. **Step 5 of the design in one piece:** a new frame graph with versions of resources, an order that follows from the data alone, views, and bind groups made by the graph. It is where the design wants to be. It replaces the graph, the builder and the inside of every pass at once, and the design says that it needs steps 3 and 4 first.

## Decision

Option 2, as the first half of step 5 of the design, and built so that option 3 can follow without changing a feature again.

### 1. Slots

A slot is one job of the frame. Its border is what it has to deliver, and nothing about how.

| Slot | Delivers | Versions today | Reads at least |
|---|---|---|---|
| Surface | Depth, normals, roughness, base colour, and the lit picture of solid objects | Deferred, forward | The scene, the view |
| Shadows of the sun | How much of the sun reaches a point | Cascades, none | The scene |
| Shadows of lamps | The same for point and spot lights | Shared maps, none | The scene |
| Contact shadows | The same, for the last centimetres | On the screen, none | Depth |
| Ambient occlusion | A texture: how open each pixel is | On the screen, none | Depth, normals |
| Indirect light | The light that arrives at a point from around it | Probes in a grid, sky only | The scene |
| Reflections | A texture: the reflected light of each pixel | On the screen, sky only | Lit picture, depth, normals, roughness |
| Transparent objects | Adds them to the lit picture | Sorted and blended | Lit picture, depth |
| Smoothing | The picture without jagged edges, at full size | Temporal, fast (FXAA), none | Lit picture, depth, motion |
| Exposure | One number | Adapting, fixed | Lit picture |
| Bloom | A texture of glow | One version, none | Lit picture |
| Tone mapping | The picture for the display | Four curves, none | Lit picture, bloom, exposure |

- The order of the slots is fixed and written in one place.
- "None" is a version like any other. A slot that holds it adds no pass and costs nothing.
- A game can add features between slots at named points: after solid objects, before tone mapping, after tone mapping.

### 2. A feature

One trait for the engine's features and for those of a game. The sketch shows its shape; the names are settled in the first pull request that adds it.

```rust,ignore
/// A part of the picture. It adds passes to a frame.
pub trait RenderFeature: Send + Sync {
    /// A name for logs, timings and errors.
    fn name(&self) -> &'static str;

    /// What the machine has to offer. Asked once, when the frame is put together.
    fn needs(&self) -> Needs { Needs::NOTHING }

    /// Adds the passes of this feature. `targets` offers what earlier features
    /// made and takes what this one makes.
    fn build(&mut self, frame: &mut FrameBuilder<'_>, targets: &mut FrameTargets);
}
```

- **`FrameTargets`** replaces the maps with names. It has one typed field for each thing that features hand to each other: `depth`, `normals`, `roughness`, `motion`, `lit`, `occlusion`, `reflections`, `bloom`, `exposure`, and so on. A field that nobody filled is `None`, and a feature that needs it reports that when the frame is put together, with its own name, not while drawing.
- **What a pass reads and writes is declared from these handles,** so the graph orders the passes by real data, and the invented buffers go away.
- **What belongs to the view and to the scene** (camera, objects, lights, sky) is passed as two read-only structs. Nothing else is shared.
- **A feature keeps its own state,** such as history or measured light, when a frame is put together again after a resize. The special case `KeptPasses` goes away.

### 3. The choice

```rust,ignore
let mut config = RenderConfig::default();          // the engine's defaults, said in one place
config.occlusion = Occlusion::ScreenSpace(tier);   // an engine version, with its settings
config.reflections = Reflections::Off;
config.indirect_light = IndirectLight::custom(MyGather::new()); // a game's own
```

- One model of settings. `RenderSettings` and the copies of types go away, and so does every setting without effect.
- Each slot has an enum with the engine's versions and one variant for a feature from outside.
- The default of every slot is written in one function, and a test draws the default frame.
- The choice is made when the frame is put together. Changing it puts the frame together again; it is not looked at for each object.

### 4. Shaders

Some borders are not a texture. A solid surface asks "how much sun arrives here" inside its own shader.

- For these, the border is a set of WGSL functions with fixed names and arguments, one file for each version. The shader of a surface is put together from the files of the chosen versions.
- This is what `shader.rs` already does when it joins three files into `PBR_FORWARD_SHADER`. It becomes the rule, and `pbr_forward.wgsl` is cut along the slots.
- Where a texture can be the border, it is preferred, because the versions then share nothing.
- The shader library of step 4 of the design (modules, variants from a key, kept pipelines) can replace the joining later without changing a border.

### What is not decided here

- **Views.** One view is drawn, as today. The interface takes the view as an argument, so that several can follow.
- **A graph that owns bind groups and versions of resources.** Option 3. Features written for this decision already declare what they read and write, which is what that graph needs.
- **Which technique fills a slot.** That stays with the studies (ADR-0005).

## Steps

Each step is one or more pull requests of a size that can be reviewed. No step changes a picture: REQ-RND-031 says how that is checked.

| # | Step | Done when | State on 2026-12-11 |
|---|---|---|---|
| 0 | The safety net. A tool draws a fixed set of scenes with every version of every slot and compares each picture with the one of the commit before | The tool runs in one command and fails on a difference | Done (#225) |
| 1 | One model of settings. The rest of the unused code goes, and `#![allow(dead_code)]` with it | `RenderSettings` is gone. The compiler reports unused code again | Done (#228) |
| 2 | The builder is cut into one function for each feature, with one helper for the repeated block and one list for the order | No function of the builder has more than 50 lines | Done (#265) |
| 3 | `FrameTargets`, and passes that declare what they read and write | The maps with names and the invented buffers are gone | Done (#274). What passes hand to each other is `PassOutputs`, and each part has a handle in `FrameTargets` that the graph orders by |
| 4 | The trait, the slots and the new configuration. The engine's passes become features | REQ-RND-029, except its criterion for shaders | Done (#384): designed in [Features and slots](../rendering/features.md), built in #390, #405 and #412. REQ-RND-029 is met except its criterion for shaders, which is step 5 |
| 5 | The shader of surfaces is cut along the slots | REQ-RND-029 in full | Done (#421): designed in [Features and slots](../rendering/features.md#step-5-the-shader-of-surfaces) (#423), built in the pull request that closes #421. REQ-RND-029 is Verified |
| 6 | A feature from outside, and the named points | REQ-RND-030: a test adds an effect without changing the engine | Done (#431): designed in [Features and slots](../rendering/features.md#step-6-a-games-own-features) (#433), built in #439 and the pull request that closes #431. REQ-RND-030 is Verified |

Steps 1 and 2 need nothing from this decision but its direction, and remove code only. Steps 3 to 6 build on each other.

## Consequences

- No new technique is added until step 4 is done. Indirect light (issue #201) waits for it.
- The public configuration changes once, at step 4. Every example and test that sets `features.ssao` is changed. The old names are not kept beside the new ones.
- The design puts the frame graph after the render scene and the shader library (steps 3 and 4 of the design). This decision takes half of it earlier, because studies already have answers that cannot be put anywhere. The design's page is corrected with it.
- The order of slots is fixed. A technique that needs another order, such as a visibility buffer that shades after everything else, replaces several slots at once: it is a version of "Surface" that also fills the slots it makes needless. If that becomes common, the order has to become data.
- Passes are created when the frame is put together, not when they first run. Errors of a missing input appear at once and name the feature.
- Counters and times per pass (#89, #90) touch the same code. They were thought easier after step 3.
  The maintainer let the counters (#89) go ahead of step 3 (#274) on 2026-12-09; they are in `develop` (#337) and count through the module `vibe_renderer::work`, at every place that creates, uploads or draws. Step 3 keeps those counts where they are. The times per pass (#90) are not started.
