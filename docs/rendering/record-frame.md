# The Frame and Its Passes

This page belongs to the [Renderer Record](record.md). It describes how a frame is put together,
in which order its passes run, and which textures and buffers flow between them. It was read from
`develop` at commit `6f12e7e` (22 December 2026). Paths are relative to `crates/vibe-renderer/src/`
unless they start with `crates/`.

## From the configuration to the GPU

```mermaid
flowchart LR
  cfg["RenderConfig<br/>(a resource of the game)"] --> feat["FrameFeatures::update<br/>one feature per slot"]
  feat --> fb["FrameBuilder<br/>each feature adds its passes"]
  fb --> rg["RenderGraph<br/>passes with declared reads and writes"]
  rg --> comp["compile<br/>topological sort, validation"]
  comp --> ex["GraphExecutor<br/>one encoder, one submit"]
  ex --> pres["overlay, capture, present"]
```

1. **Features.** `FrameFeatures::update` turns the `RenderConfig` into chosen features
   (`pipeline_builder/features.rs:133-157`). A feature implements `RenderFeature`
   (`feature.rs:13-26`). `FrameFeatures::in_order` lists them in a fixed order
   (`pipeline_builder/features.rs:308-357`).
2. **Requests.** Before any feature builds, the builder collects what the chosen features read:
   normals, the depth pyramid, motion vectors, the tone-mapped picture (`feature.rs:28-60`,
   `pipeline_builder/features.rs:361-370`). Those textures are made only when someone asks.
3. **Passes.** Each feature adds its passes to a `RenderGraph` through `FrameBuilder`
   (`pipeline_builder/frame.rs:114-358`). A pass declares the textures and buffers it reads and
   writes. A colour attachment, and a depth attachment that stores, count as writes
   (`graph/pass.rs:481-496`).
4. **Order.** The compiler adds an edge for every read after a write, write after a write and write
   after a read, in the order in which passes were added (`graph/compiler.rs:332-390`). It then sorts
   the passes with Kahn's algorithm and a first-in first-out queue (`graph/compiler.rs:258-325`).
   Passes without inputs therefore run first. A cycle is an error.
5. **Validation.** A missing handle, a texture without the usage a pass needs, and a buffer with two
   writers are errors (`graph/compiler.rs:521-753`). A pass whose input no feature made stops the
   frame with the names of the pass and the input (`pipeline_builder/frame.rs:155-165`,
   `:332-338`; REQ-RND-029).
6. **Execution.** The passes of a frame are recorded into the command encoder of the graph, which
   is handed to the queue at the end of the frame (`execute_with_pool_and_imports`,
   `graph/executor.rs:162-181`). Two cases hand over earlier: in a frame that nobody sees the pass
   of the indirect light gives the queue what is recorded so far, several times
   (`GraphSubmission::hand_over`, `graph/imports.rs`), and the way that measures pass by pass
   submits after each pass (`graph/measure.rs`). When the queue refuses the commands, or one of
   these parts, the frame is the error `GraphExecuteError::SubmissionRefused`, it is not counted,
   and the token of the recording (`GraphSubmission`, `graph/imports.rs`) says so to whatever
   kept something of it (REQ-RND-107). Each pass begins its own GPU render or compute passes;
   the graph does not. Barriers are left to `wgpu`'s own resource tracking: there is no barrier code in
   `graph/` (inference from its absence).
7. **After the graph.** The engine draws on-screen texts, the
   [boxes and texts of menus](record-2d-text.md#menu-boxes) and the debug overlay over the output,
   captures the frame if asked, and presents it (`crates/vibe-engine/src/render/state.rs:543`,
   `crates/vibe-engine/src/render/overlay.rs:100-120`, `crates/vibe-engine/src/render/setup.rs:240-249`).

### Render code beside the graph

These parts of the engine use the GPU or the camera but add no pass to the graph.

- **BC7 on the GPU.** `GpuTextureEncoder` compresses colour textures to BC7 with the shader of the
  `block_compression` library, run on the engine's own device so that no outside crate takes its
  `wgpu` types (`crates/vibe-engine/src/render/gpu_encoder/mod.rs:1-12`; ADR-0016). Textures under
  256×256 and other data are compressed on the processor; one command takes at most 1024×1024
  pixels (`gpu_encoder/mod.rs:51-71`). It is the encoder of `TextureCompression::BlockCompression`
  when textures are imported (`crates/vibe-engine/src/render/texture_settings.rs:61-77`; ADR-0008).
- **A scene into the caller's texture.** `SceneRenderer` spawns and extracts a scene and runs the
  same render graph as a game, on the caller's device and into the caller's texture, so the editor
  can show it in its own window (`crates/vibe-engine/src/render/scene_renderer.rs:1-5`, `:59-70`,
  `:181-183`).
- **The editor lens.** During Play in the editor, the scene is extracted from the game's camera,
  then the editor's camera replaces it; the pixel-art grid and the layers that follow the camera
  are kept, and the lens's picture is not metered into the player's exposure
  (`crates/vibe-engine/src/render/editor_lens.rs:1-24`, called at
  `crates/vibe-engine/src/render/extraction.rs:435`, `:390-391`; ADR-0151).
- **The camera view.** At the start of every frame the engine writes `CameraView`, how the active
  camera showed the world in the last picture, so a click is found in what the player saw
  (`crates/vibe-engine/src/render/camera_view.rs:1-23`). `CameraView::ray` turns a point of the
  picture into a ray and `point_of` a point of the world into one of the picture
  (`crates/vibe-renderer/src/camera_view.rs:158`, `:180`; REQ-RND-042).

### What is kept between frames

- **Resources.** A pool keeps textures and buffers across frames. A texture is reused when format,
  size, mip count, sample count and usage match (`graph/executor.rs:526-760`, `:665-674`). Textures
  are handed out in the same order each frame, so passes keep their bind groups
  (`graph/executor.rs:683-691`; test `a_frame_gets_the_resources_of_the_frame_before_in_the_same_order`
  in `graph/pool_tests.rs:5-34`; REQ-RND-035).
- **Passes.** A feature that stays chosen keeps its object and receives the new settings
  (`pipeline_builder/features.rs:382-390`). A pass keeps its node, with its pipelines and its own
  textures, while the sizes, formats and its settings stay the same (`pipeline_builder/frame.rs:32-112`;
  test `a_pass_is_kept_while_the_sizes_and_its_settings_stay`).
- **Rebuild.** Any change of the configuration rebuilds the graph
  (`crates/vibe-engine/src/render/state.rs:276-316`). A resize, or a change of `output.scale`, makes
  new nodes for most passes. The probes and adapting exposure keep theirs
  (`pipeline_builder/scene.rs:82-137`, `pipeline_builder/post.rs:94-149`).

### Where the code does less than the design

`docs/rendering/design.md` names three goals that the graph does not meet on `develop`:

| Goal in the design | Code |
|---|---|
| A pass whose result nobody uses is left out (`design.md:184`) | `compile` keeps every pass that was added (`graph/compiler.rs:411-519`). Passes are left out only when their feature is not chosen. |
| Textures not needed at the same time are used again (`design.md:185`) | Lifetimes are recorded (`graph/compiler.rs:454-475`), but allocation is "simple 1:1 mapping for now" (`graph/compiler.rs:477`). Every transient gets its own texture. |
| A resize does not create passes or pipelines again (`design.md:188`) | Nodes are keyed on the sizes (`pipeline_builder/frame.rs:75-112`), so a resize makes most of them again. |

The [architecture page](record-architecture.md#render-graphs) compares this with current work on
render graphs.

## Passes in frame order

The table lists every feature in the order of `in_order`, with the passes it adds and the setting
that chooses it. The [overview](overview.md#choosing-effects) lists the defaults of each setting.

| # | Feature | Passes | Chosen when |
|---|---|---|---|
| 1 | Sun shadows | `shadows` | `sun_shadows = Cascades(_)` |
| 2 | Lamp shadows | `local_shadows` | `lamp_shadows = SharedMaps { .. }` |
| 3 | Indirect light | `indirect_light` | `indirect_light = Probes` |
| 4 | Reflection probes | `reflection_probes` | a scene has had a reflection probe, and `surface` is not `None` |
| 5 | Air | `air_volume` (compute) | `aerial_perspective = Volume(_)`, and something lit is drawn |
| 5b | Light in the air | `lit_air` (compute) | `lit_air = Volume` |
| 6 | Background | `background` | `surface = None` |
| 7 | Surface depth | `gbuffer` or `depth_prepass` | `surface` is `Deferred` or `Forward` |
| 8 | From depth (always) | `motion_vectors` (compute), `hiz_generate` (compute) | each only when a chosen feature reads it |
| 9 | Occlusion | `ssao` | `occlusion = ScreenSpace(_)` |
| 10 | Game occlusion | the game's passes | `occlusion = Custom(_)` |
| 11 | Contact shadows | none; asks for the depth pyramid | `contact_shadows = ScreenSpace(_)` with sun shadows |
| 12 | Volume light | `volume_light` | `Deferred`, `Probes`, and the scene has probe volumes |
| 13 | Surface light | `skybox`, `opaque` | `surface` is `Deferred` or `Forward` |
| 13b | Level water | `level_water` | the picture has water with `LevelWater` in it, seen from above, and no `debug.mode` |
| – | Game features at `AfterSolid` | the game's passes | `config.added` |
| 14 | Reflections | `ssr` | `reflections = ScreenSpace(_)` |
| 15 | Transparent | `transparent` | `transparent = SortedBlended` |
| 16 | Material views | `unlit_debug` or `wireframe_debug` | `debug.mode` is `Unlit` or `Wireframe` |
| 17 | Sprites | `sprites` | from the first sprite on. With `lens` they come after it (REQ-RND-100) |
| 18 | World text | `world_text` | from the first text in the world on |
| 18b | Lens | `lens` (compute, and one draw for the discs) | the camera has a `CameraLens` and perspective, and no `debug.mode` |
| – | Game features at `BeforeToneMapping` | the game's passes | `config.added` |
| 19 | Smoothing (always) | `taa`, `scale` | `taa` with `Smoothing::Temporal`; `scale` when the render size is not the display size |
| 20 | Exposure | `exposure` | `exposure = Adapting(_)` |
| 21 | Local exposure | `local exposure` | `local_exposure = BilateralGrid(_)` |
| 22 | Bloom | `bloom` | `bloom = Glow(_)` |
| 23 | Debug views | `depth_debug`, `hiz_debug`, `shadow_debug` or `overdraw_debug`, then `debug_scale` | `debug.mode` is Depth, HiZ, ShadowCascades, ShadowAtlas or Overdraw |
| 24 | Tone mapping (always) | `tonemap` | always |
| – | Game features at `AfterToneMapping` | the game's passes | `config.added` |
| 25 | Fast smoothing | `aa` | `smoothing = Fast(_)` |
| 26 | To display | `to_display` | not `Fast`, and a feature asked for the tone-mapped picture |

Sources: `pipeline_builder/features.rs:308-357` for the order and `:133-157`, `:229-245`, `:267`
for the choices; the pass declarations are listed in [Resources](#resources-and-formats).

One test pins a whole order: `the_order_of_the_passes_follows_from_what_they_read_and_write`
(`pipeline_builder.rs:299-316`). With Medium shadows, probes, SSAO, contact shadows, SSR, TAA,
adapting exposure, bloom and `output.scale = 0.5`, the frame runs:

```text
shadows local_shadows indirect_light air_volume gbuffer motion_vectors hiz_generate
ssao skybox opaque ssr transparent taa scale exposure bloom tonemap
```

A second test pins the 2D frame (`background tonemap`) and the default frame without a surface
(`air_volume background transparent tonemap`, `pipeline_builder/background.rs:99-110`). For the
default deferred frame a test checks only that it has six passes; its comment names them as the
air, the G-buffer, the sky, the light of the surfaces, transparent objects and tone mapping
(`pipeline_builder.rs:246-263`). The orders of the default deferred frame, the forward frame and a
new project below follow from the code; no test pins them.

## Diagrams

Boxes are passes, rounded shapes are textures and buffers. An arrow into a pass is a read, an arrow
out of it a write. Dashed boxes are passes that a setting or the scene adds; the
[table above](#passes-in-frame-order) says when. Game features and debug views are left out.

### Deferred

The frame of a new project (`RenderChoices::for_new_project`, `render_choices.rs:150-163`), with
the passes that a scene adds, in three steps.

**1. Maps that do not depend on the camera's picture.** These passes have no inputs in the graph, so
they run first.

```mermaid
flowchart LR
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  shadows["shadows<br/>sun cascades"] --> sm(["shadow_maps<br/>cascades"]):::res
  local_shadows["local_shadows"] --> lm(["lamp_shadow_maps<br/>lamp_shadows"]):::res
  indirect_light["indirect_light<br/>probe update"] --> pr(["probes"]):::res
  sm & lm & pr --> reflection_probes["reflection_probes"]:::optional --> rp(["reflection_probes"]):::res
  air_volume["air_volume<br/>compute"] --> air(["air"]):::res
```

**2. Surfaces and their light.** The picture `hdr` passes from pass to pass along the thick arrows.
The maps of step 1 are read by `opaque` and `transparent`, and the reflection probes also by `ssr`.
`skybox` and `transparent` test against `depth` without writing it, and so do sprites and world text
([Sprites and Text](record-2d-text.md)); `opaque` loads and stores it, which the graph counts as a
write; `ssr` samples it (`pipeline_builder/scene.rs:341-345`, `:366-370`, `:444-447`, `:474-479`).

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  gbuffer["gbuffer"] --> depth(["depth"]):::res
  gbuffer --> gb(["normals, roughness,<br/>base_color, emissive"]):::res
  depth --> mv_pass["motion_vectors<br/>compute"] --> mv(["motion_vectors"]):::res
  depth --> hiz_pass["hiz_generate<br/>compute"] --> hiz(["hiz_pyramid"]):::res
  gb --> ssao["ssao"] --> occ(["occlusion"]):::res
  gb --> volume_light["volume_light"]:::optional --> vl(["volume_light"]):::res
  maps(["maps of step 1"]):::res

  skybox["skybox"] ==> opaque["opaque<br/>deferred light"]
  gb & occ & hiz & vl & maps --> opaque
  opaque ==> ssr["ssr"] ==> transparent["transparent<br/>sorted, lit forward"]
  hiz --> ssr
  maps --> transparent
  transparent ==> sprites["sprites, world_text"]:::optional ==> hdr(["hdr<br/>render size"]):::res
  depth --> skybox & opaque & ssr & transparent & sprites
```

**3. From HDR to the display.**

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  hdr(["hdr<br/>render size"]):::res ==> lens["lens"]:::optional ==> taa["taa"]
  mv(["motion_vectors, depth"]):::res --> taa
  taa ==> scale["scale"]:::optional ==> dhdr(["display_hdr<br/>display size"]):::res
  dhdr --> local_exposure["local exposure"]
  dhdr --> bloom["bloom"]
  dhdr ==> tonemap["tonemap"]
  local_exposure --> tonemap
  bloom --> tonemap
  tonemap ==> output(["output<br/>swapchain"]):::res
```

When the render size equals the display size there is no `scale` pass, and `hdr` and `display_hdr`
are the same texture (`pipeline_builder/frame.rs:361-365`).

### Forward

The same features, with two differences. The surface pass writes only depth (`depth_prepass`)
unless a chosen feature reads normals; then it is a `gbuffer` pass that writes normals and roughness
but not base colour or emission (`pipeline_builder/scene.rs:187-216`). `opaque` draws and lights the
objects in one pass and reads no G-buffer (`pipeline_builder/scene.rs:336-337`). `volume_light` is
never added (`pipeline_builder/features.rs:267`).

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  shadows["shadows"]:::optional --> maps(["shadow maps"]):::res
  indirect_light["indirect_light"]:::optional --> probes(["probes"]):::res
  air_volume["air_volume<br/>compute"] --> air(["air"]):::res
  prepass["depth_prepass<br/>or gbuffer with normals and roughness"] --> depth(["depth"]):::res
  depth --> skybox["skybox"] --> hdr(["hdr"]):::res
  maps & probes & air --> opaque["opaque<br/>draw and light"]
  depth --> opaque --> hdr
  depth & maps & probes & air --> transparent["transparent"] --> hdr
  hdr --> post["taa, exposure, bloom<br/>as chosen"]:::optional --> tonemap["tonemap"]
  hdr --> tonemap --> output(["output"]):::res
```

With `RenderConfig::default()` and `surface = Forward`, the frame is `air_volume, depth_prepass,
skybox, opaque, transparent, tonemap` (inference from the code; no test pins it).

### Without a surface

`Surface::None` replaces the surface passes with `background`, which clears the picture to the
background colour and depth to 1 (`pipeline_builder/background.rs:26-77`). Settings that need the
surfaces of solid objects are refused (`pipeline_config.rs:393-420`).

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  background["background<br/>clear colour and depth"] --> hdr(["hdr"]):::res
  background --> depth(["depth"]):::res
  depth --> transparent["transparent"]:::optional --> hdr
  depth --> sprites["sprites, world_text"]:::optional --> hdr
  hdr --> scale["scale<br/>fixed view, nearest"]:::optional --> dhdr(["display_hdr"]):::res
  hdr --> tonemap["tonemap"]
  dhdr --> tonemap
  tonemap --> output(["output"]):::res
```

`RenderConfig::for_2d()` gives `background, tonemap`; a fixed view of another size adds `scale`
(tests in `pipeline_builder/background.rs:99-110` and `pipeline_builder/post.rs:394-422`).

## Resources and formats

| Resource | Format | Size | Made by | Source |
|---|---|---|---|---|
| `hdr` | Rgba16Float | render size | the engine, imported | `hdr_target.rs:33`, `crates/vibe-engine/src/render/state/targets.rs:29` |
| `display_hdr` | Rgba16Float | display size | the engine, only when sizes differ | `crates/vibe-engine/src/render/state/targets.rs:25-30` |
| `depth` | `output.depth_format`, default Depth32Float | render size | the engine, imported | `pipeline_config.rs:172-180`, `crates/vibe-engine/src/render/state/targets.rs:18-58` |
| `normals` | Rgba16Float | render size | graph, on request | `pass/gbuffer_pass.rs:38` |
| `roughness` | Rgba8Unorm | render size | graph, on request | `pass/gbuffer_pass.rs:41` |
| `base_color` | Rgba8UnormSrgb | render size | `gbuffer`, deferred only | `pass/gbuffer_pass.rs:44` |
| `emissive` | Rgba16Float | render size | `gbuffer`, deferred only | `pass/gbuffer_pass.rs:46` |
| `motion_vectors` | Rg32Float | render size | graph, on request | `pass/motion_vectors_pass.rs:40` |
| `hiz_pyramid` | R32Float, full mip chain | render size | graph, on request | `depth_prepass/mod.rs:29`, `pipeline_builder/frame.rs:443-446` |
| `ldr_output` | Rgba16Float, light after the tone curve | display size | graph, when FXAA or a late feature needs it | `pipeline_builder/frame.rs:432-445` |
| `output` | Bgra8UnormSrgb if offered | window | the swapchain | `context.rs:96-122` |

The [surfaces page](record-surfaces.md#g-buffer) gives what each G-buffer channel holds. The
textures of shadows, probes, the air volume and the post passes are described on their own pages.

The render size is `round(side × output.scale)`, or the size of a fixed view
(`pipeline_config.rs:371-378`). Everything up to and including `taa` runs at render size. `scale`
then draws `hdr` into `display_hdr` with a linear filter, or the nearest pixel for a fixed view
(`pass/scale_pass.rs:27-49`). Exposure, local exposure, bloom and tone mapping run at display size
(`pipeline_builder/frame.rs:251-281`). The scale is a resample, not a temporal upscaler: TAA
resolves at render size first.

The swapchain uses `Fifo` with vsync and, without vsync, `Immediate`, then `Mailbox`
(`context/present_mode.rs:15-42`). It allows two frames of latency
(`desired_maximum_frame_latency = 2`, `context.rs:96-122`). The output is sRGB with 8 bits per
channel; there is no HDR display output ([display page](record-display.md#display-output)).

## Points for a game's own passes

A `GameFeature` in `config.added` runs at one of three points (`game_feature.rs:60-82`):

| Point | Where | Picture it gets |
|---|---|---|
| `AfterSolid` | after `opaque`, before `ssr` | `hdr`, render size |
| `BeforeToneMapping` | after world text and `lens`, before `taa` | `hdr`, render size |
| `AfterToneMapping` | after `tonemap`, before FXAA | `ldr_output`, display size |

`Occlusion::Custom(GameFeature)` takes the place of SSAO and must write `occlusion` at render size
with the openness in red (`slots.rs:102-104`).

A pass of a game starts with `TimedEncoder` (`timing/passes.rs`), like those of the renderer, so that
it has a GPU time on Apple GPUs too.

## Timing

`PassTimer` measures the CPU time of every pass and, where the GPU has timestamp queries, its GPU
time. Where the GPU can write a timestamp between passes, there is one before each pass and one after
the last. Where it cannot, as on Apple GPUs, each render and compute pass writes its own two, and
they are copied after the frame (`Writer` in `timing/gpu.rs`). Results are read back without waiting,
up to four frames in flight (`FRAMES_IN_FLIGHT`). A GPU time is what the pass adds to the frame, and
the times do not overlap (`Written::added` in `timing/passes.rs`). The cost of building and rebuilding the graph has not
been measured.

## Requirements and decisions

The frame graph rests on REQ-RND-029 (passes stop the frame with the name of a missing input),
REQ-RND-035 (resources are reused across frames) and REQ-RND-014 (times of the passes). The
[Renderer Design](design.md) page states the intended architecture.
