# Features and slots

How steps 4 to 6 of [ADR-0010](../decisions/ADR-0010-borders-in-the-renderer.md) are built: the trait of a feature, the slots with their settings, the shader of surfaces cut along the slots, a game's own features, and the order of the work. The ADR decided the shape and left the names "to the first pull request that adds it". This page settles them before the code, so that the pull requests only carry them out.

It serves REQ-RND-029 (each job has a slot, chosen by a setting with a default) and prepares REQ-RND-030 (a game adds its own feature), which is step 6.

## What is there on `develop` of 2026-12-10

- The frame is put together by 22 functions in `pipeline_builder/`, called in the order of the list `PASSES`. Each adds one pass, or nothing when the configuration does not ask for it.
- What the passes hand to each other has typed handles in `FrameTargets`, and the graph orders the passes by them (#274). A pass that misses an input stops the frame when it is put together.
- The configuration is `RenderPipelineConfig`: nine switches in `FeatureToggles`, a template (deferred or forward), and settings for shadows, ambient occlusion, reflections, bloom, FXAA, the output and debugging.
- What the builder must know before the first pass is computed from the switches in advance: whether normals and roughness are written (`Plan::needs_gbuffer`) and whether the depth pyramid is made (`Plan::hiz_enabled`).
- When the configuration or the size changes, the graph and all passes are made again. `KeptPasses` hands two of them over to the new graph, because they measured something over many frames: the automatic exposure and the probes of indirect light.
- Each pass is told the settings in every frame (`on_settings_changed`).
- The four debug views are passes of every frame, switched on by a setting.

## Other engines

What four shipped engines do for the same questions, from their documentation and source code (December 2026). It was checked where a choice of this page could have gone another way.

| Question | Unity (URP, Unity 6) | Unreal Engine 5 | Godot 4 | Bevy (0.14 to 0.16) |
|---|---|---|---|---|
| How a technique is chosen | Renderer features on a list, each switched on or off | A setting with one value for each technique: `r.AmbientOcclusion.Method` (SSAO, GTAO), `r.ReflectionMethod` (none, Lumen, SSR), `r.DynamicGlobalIlluminationMethod` (none, Lumen, SSGI, plugin), `r.AntiAliasingMethod` (off, FXAA, TAA, MSAA, TSR) | Switches (`ssao_enabled`, `ssr_enabled`, `sdfgi_enabled`) and a few enums (`screen_space_aa`, `scaling_3d_mode`) | A plugin and a component on the camera for each effect |
| Do the engine's own effects use the interface of a game? | Ambient occlusion is a renderer feature, like a game's. The passes of opaque objects and post-processing are not | No. Extensions of a view add passes at fixed points; the value "plugin" of indirect light hands the job to a plugin | No. A game adds effects; the built-in ones cannot be replaced | Yes. Ambient occlusion and TAA are nodes of the render graph, added and ordered the same way as a game's node |
| Where a game adds a pass | 18 points, before and after shadows, prepasses, G-buffer, deferred lights, opaque objects, sky, transparent objects and post-processing | Before post-processing, and at points inside it (search index of Epic's API, not read in full) | After the depth pass, after opaque objects, after the sky, before and after transparent objects | Between any two nodes, such as after tone mapping |
| How a pass says what it reads | `UseTexture`, `SetRenderAttachment` in the render graph | Parameters of the pass in the render dependency graph | Flags on the effect: `needs_motion_vectors`, `needs_normal_roughness` | Components of the view, such as the textures of the prepass |
| What survives a resize or a change of settings | The feature object. History textures are made again when their size changes | Textures carried between graphs on request | The effect's own fields | Textures of the size of the view are made again. The state of the automatic exposure is kept: "so that the animation stays continuous" |

What this page takes from them:

- **One setting for each job, with "none" among its versions,** as Unreal's methods: the slots.
- **The engine's own versions through the same interface,** as Bevy for all of them and Unity for ambient occlusion: `RenderFeature`. Godot and Unreal show the cost of the other way: an effect that a game cannot replace.
- **A feature says ahead what it reads that is made only on request,** as Godot's `needs_normal_roughness`: `reads`.
- **A feature keeps what it measured, and drops what has the old size,** as Bevy does with the exposure and the history of TAA: features own their passes, and `KeptPasses` goes.
- **The points for a game's own feature** that all four have in some form are after opaque objects, before tone mapping and after it. They are the three of ADR-0010, for step 6.

Sources: [Unity `ScriptableRendererFeature`](https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@17.0/api/UnityEngine.Rendering.Universal.ScriptableRendererFeature.html), [Unity `RenderPassEvent`](https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@17.0/api/UnityEngine.Rendering.Universal.RenderPassEvent.html), [Unity: SSAO is a renderer feature](https://docs.unity.com/en-us/engine/6000.0/manual/lighting-overview/lighting/shadows-in-urp/post-processing-ssao/ssao), [Unity: history textures](https://docs.unity3d.com/kr/6000.0/Manual/urp/render-graph-add-textures-to-camera-history.html), [Unreal render dependency graph](https://dev.epicgames.com/documentation/en-us/unreal-engine/render-dependency-graph-in-unreal-engine), [Unreal `FSceneViewExtensionBase`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FSceneViewExtensionBase), Unreal's settings as the 5.4.4 source defines them, quoted by a [wiki that is not Epic's](https://indxzero.github.io/ue544cvarwiki/articles/r.dynamicglobalilluminationmethod), [Godot `CompositorEffect`](https://docs.godotengine.org/en/stable/classes/class_compositoreffect.html), [Godot `Environment`](https://docs.godotengine.org/en/stable/classes/class_environment.html), [Bevy `Node3d`](https://docs.rs/bevy/0.16.0/bevy/core_pipeline/core_3d/graph/enum.Node3d.html), [Bevy SSAO](https://github.com/bevyengine/bevy/blob/v0.15.0/crates/bevy_pbr/src/ssao/mod.rs), [Bevy automatic exposure](https://github.com/bevyengine/bevy/blob/v0.15.0/crates/bevy_core_pipeline/src/auto_exposure/buffers.rs).

## The trait

```rust,ignore
/// A part of the picture. It adds passes to a frame.
pub trait RenderFeature: Send + Sync + 'static {
    /// A name for logs, timings and errors.
    fn name(&self) -> &'static str;

    /// What this feature reads that earlier features make only on request.
    /// Asked of all features before any of them builds.
    fn reads(&self) -> Reads {
        Reads::NOTHING
    }

    /// Adds the passes of this feature. `targets` offers what earlier features made
    /// and takes what this one makes.
    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets);
}
```

- **`name`.** It names the feature in the error of a missing input, in the counters and in the times of passes.
- **`reads`.** Some things are made only when a later feature reads them: normals and roughness, the depth pyramid, motion vectors. The surface has to know before it builds whether to write normals, and today `Plan` guesses it from the switches. `reads` asks the features instead. `Reads` is a set of flags. This is the one place where a feature looks ahead of the order of the slots.
- **`build`.** It is the same as the functions of `pipeline_builder/` today. It is called once each time the frame is put together, in the order of the slots. It declares what its passes read and write, with the handles of `FrameTargets`, and calls `FrameBuilder::need` for each input that it cannot do without.
- **`&mut self`.** A feature is a value that lives as long as it stays chosen. Its passes and what they measured belong to it. A pass is made the first time it runs, as today, and is kept by the feature when the frame is put together again for another size or another setting. The feature decides what it keeps: a texture of the old size is dropped, a measured exposure is kept. `KeptPasses` goes away.
- **No `needs`.** The ADR's sketch has a function that asks what the machine offers. No feature needs anything that every machine of the engine lacks yet. It is added with the first one that does, such as rays for indirect light (ADR-0009).

### Settings

Each version has its settings as a value of its own, inside the setting of its slot (see below). When the configuration changes:

1. A slot that keeps its version gets the new settings through `configure`, a function of the version's own type, not of the trait. The feature keeps its state.
2. A slot that gets another version drops the old feature and makes the new one.
3. The frame is put together again, which costs a compile of the graph and no pipelines for features that are kept.

`on_settings_changed` in every frame goes away. So does the special case in `update_pipeline_config` that changes tone mapping without putting the frame together again: that is now cheap, and one path is simpler than two.

### The frame builder

`FrameBuilder` is today's `Frame` of `pipeline_builder/frame.rs` under a public name. Features add passes through it (`add`, `add_display`, `need`). It gives a feature:

- the sizes of the frame (render size and display size) and the formats;
- the graph, to declare textures and buffers;
- the view and the scene, read-only, as today's `ViewBuffers` and `SceneBuffers`.

## The slots

The order is fixed and written in one place. The setting of each slot is an enum: one variant for each version of the engine, with its settings. "None" is a version like any other: it adds no pass and costs nothing. A variant for a game's own version comes with step 6 (REQ-RND-030), together with the named points between slots.

| # | Slot | Setting | Versions | Reads | Makes |
|---|---|---|---|---|---|
| 1 | Shadows of the sun | `sun_shadows` | `Cascades(CsmConfig)`, `None` | The scene | `shadow_maps`, `cascades` |
| 2 | Shadows of lamps | `lamp_shadows` | `SharedMaps { resolution }`, `None` | The scene | `lamp_shadow_maps`, `lamp_shadows` |
| 3 | Indirect light | `indirect_light` | `Probes`, `SkyOnly` | The scene | `probes` |
| 4 | Surface, first half | `surface` | `Deferred`, `Forward` | The scene, the view | depth, and on request normals, roughness; base colour and emission for `Deferred` |
| 5 | Ambient occlusion | `occlusion` | `ScreenSpace(SsaoSettings)`, `None` | Depth, normals | `occlusion` |
| 6 | Contact shadows | `contact_shadows` | `ScreenSpace(ContactShadowSettings)`, `None` | The depth pyramid | Nothing: the surface's shader reads the pyramid (step 5 makes this a border of shader functions) |
| 7 | Surface, second half | (the same) | | Everything above | The lit picture of solid objects, with the sky |
| 8 | Reflections | `reflections` | `ScreenSpace(SsrSettings)`, `SkyOnly` | Lit picture, depth, normals, roughness, depth pyramid | Writes into the lit picture |
| 9 | Transparent objects | `transparent` | `SortedBlended`, `None` | Lit picture, depth, the lights | Writes into the lit picture |
| 10 | Smoothing | `smoothing` | `Temporal`, `Fast(FxaaSettings)`, `None` | Lit picture, depth, motion | The picture at full size |
| 11 | Exposure | `exposure` | `Adapting(AutoExposure)`, `Fixed` | Picture at full size | `exposure` |
| 12 | Bloom | `bloom` | `Glow(BloomSettings)`, `None` | Picture at full size, exposure | `bloom` |
| 13 | Tone mapping | `tonemapping` | `None`, `Reinhard`, `ACES`, `Filmic`, `AgX` | Picture, bloom, exposure | The picture for the display |

Notes on the table:

- **The surface is two features from one setting**, `SurfaceDepth` and `SurfaceLight`, because shadows, occlusion and contact shadows have to come between its depth and its light. The one function that turns the configuration into features makes both. The pass of the sky belongs to the second.
- **Contact shadows** add no pass. They make the surface read the depth pyramid and switch the effect on in its shader. Today they need the shadows of the sun; the slot says so with `need`.
- **Texts in the world** are a feature after the transparent objects, without a setting ([ADR-0021](../decisions/ADR-0021-text-in-the-world.md)). It is in the frame from the first such text on (`FrameFeatures::draw_world_text`); a game that shows none has no pass and no shader for it.
- **Smoothing** includes the step from the render size to the display size, which today is the pass `scale` after temporal anti-aliasing. FXAA reads the tone mapped picture, so `Fast` also gives a second feature, `FastSmoothing`, after tone mapping, as today. A game switches between `Temporal` and `Fast` by changing the setting. Today it can switch without a new frame (`set_anti_aliasing`); afterwards the frame is put together again, and temporal anti-aliasing starts its history again when it is chosen anew.
- **Exposure in stops** (`output.exposure`) stays a setting of the frame, not of a slot: it applies to both versions.
- **The debug views** become one feature at the end of the frame, which adds the pass of the chosen view only (`debug.mode`). Until #384 their four passes were part of every frame.
- **Shared products made on request**: normals and roughness (by the surface), the depth pyramid and motion vectors (by the feature `FromDepth`, right after the depth of the surface). Each is made when some feature's `reads` asks for it, and not otherwise. Ambient occlusion does not read the pyramid, so a frame with ambient occlusion and nothing else that reads it no longer makes the pyramid; its picture is the same in every byte.
- **2D games.** [ADR-0014](../decisions/ADR-0014-2d-games.md) asks that every slot of 3D can be "none", the surface too. With `Surface::None`, the feature `Background` stands in the place of the two features of the surface and clears the targets ([ADR-0039](../decisions/ADR-0039-a-frame-without-3d-objects.md)).

### The configuration

```rust,ignore
let mut config = RenderConfig::default();             // the defaults, in one function
config.occlusion = Occlusion::ScreenSpace(QualityTier::High.ssao_settings());
config.reflections = Reflections::SkyOnly;
config.smoothing = Smoothing::Temporal;
```

- `RenderConfig` replaces `RenderPipelineConfig`. `FeatureToggles` and `PipelineTemplate` go. The settings that belong to one version move into its variant; `enabled` fields inside settings (`SsaoSettings::enabled`, `SsrSettings::enabled`, `ContactShadowSettings::enabled`) go, since the variant says it.
- What stays outside the slots: the output (render scale, depth format, exposure in stops) and debugging.
- `QualityTier` keeps giving ready sets of settings for a version.
- **The defaults are those of today**, in `RenderConfig::default()`: deferred surface, ACES, everything else "none", "sky only" or "fixed". The pictures of the tests that use the defaults stay the same. Which frame a game gets without saying anything is a separate question (the backlog, item 5 of "What stands in the way"), answered on its own with pictures.

## What is checked

Every pull request of step 4 restructures without changing a picture, so REQ-RND-031 applies to each: `scripts/same_pictures.sh` equal in every byte, the speed procedure of criterion 5, and `counts.json` unchanged or changed as intended.

| REQ-RND-029 | Checked by |
|---|---|
| 1. One field for each slot | Review of `RenderConfig` |
| 2. Defaults in one function, a test draws the default frame | `RenderConfig::default`, a picture test |
| 3. No version named outside its module, except where a setting becomes a feature | Review; the function that turns the configuration into features is the one place |
| 4. Each version drawn by the same picture tests | The tests of `render_features/` run for each version of a slot |
| 5. A version not chosen adds no pass, texture or pipeline | A unit test on the frame that is put together, for each slot |
| 6. A setting changed while the game runs shows in the next frame, and kept features keep what they measured | `settings.rs`, and a test that changes the setting of bloom while the exposure adapts |
| 7. A missing input is reported with the names | Done in #377; a test for each `need` |
| 8. Every public setting has an effect that a test shows | `settings.rs`, extended to every setting that remains |
| 9. Shaders contain the chosen versions only | `the_shader_of_a_surface_contains_the_chosen_versions_only` and `every_shader_of_a_surface_is_valid_and_its_layouts_hold_exactly_its_bindings` in `pbr/surface_shader.rs`; see [step 5](#step-5-the-shader-of-surfaces) |
| 10. Every value read as a setting can be reached, and a change takes effect | `settings.rs` |

## Order of the pull requests

1. **The trait and the frame builder.** `RenderFeature`, `Reads`, `FrameBuilder`. The 22 functions become 16 features, built from today's configuration by one function, `FrameFeatures::update`, which also holds their order. Which textures are made on request comes from `reads`. Features own their passes, and `KeptPasses` goes. No public setting changes.
2. **The configuration.** `RenderConfig` with one enum for each slot replaces `RenderPipelineConfig`. Every example, test and tool that sets `features.*` changes in the same pull request. The shadows of the sun and of lamps, one switch until then, become two slots. The `enabled` fields inside the settings of a version stay for one more pull request; the engine sets them from the slot.
2b. **Settings reach the features.** Each feature keeps its passes while its version stays chosen and the size is the same, and is told new settings when they change. `on_settings_changed` in every frame, the special case for tone mapping and the `enabled` fields go. A change of a setting then costs no new pipeline, which also makes switching `smoothing` while the game runs cheap.
3. **The debug views** become a feature that is only in the frame while a view is chosen. This came with 2b, since the views read the chosen view through the hook that 2b removes.
4. **The checks of REQ-RND-029** that did not exist yet: a version not chosen adds nothing (5), the default frame (2), every version through the same picture tests (4).

All four are done (#390, #405, #412, and the checks in the pull request that closes #384).

The first two are the large ones. 3 and 4 may join them if they stay small.

## Step 5: the shader of surfaces

REQ-RND-029, criterion 9: "The shader of a surface contains the code of the chosen versions only." ADR-0010, "4. Shaders", decides the border: a set of WGSL functions with fixed names and arguments, one file for each version, joined into the shader of a surface. This section settles the files, the names and how the bindings follow. Issue #421.

### What is there on `develop` of 2026-12-11

- `pbr_forward.wgsl` (1,152 lines), with `probes.wgsl` and `probe_common.wgsl` joined to its end, is the shader of every lit surface. Three passes compile it: the opaque pass (`fs_solid`), deferred lighting (the same text with `deferred.wgsl`, `fs_deferred`) and transparent objects (`fs_main`).
- Five slots reach into it. A version that is not chosen is still compiled, bound and run, and made to do nothing by what it is given:

| Slot | Its code in the shader | Its bindings | When it is not chosen |
|---|---|---|---|
| Sun shadows | `sample_csm` and two helpers | group 3: 6 maps, 7 comparison sampler, 8 cascades | `CsmUniform::disabled()`: no cascade, so all light arrives |
| Lamp shadows | `sample_local_shadow`, `point_shadow_face` | group 6: 2 maps, 3 matrices; and the sampler of the sun at group 3, 7 | No lamp has a layer, so the code is not reached; a 1×1 map is bound |
| Contact shadows | `contact_shadow_ray_march` and two helpers | group 3: 3 settings, 4 depth pyramid; 5 a sampler that no code uses | `enabled = 0` in its settings |
| Ambient occlusion | Two lines in `light_of` | group 6: 1 | A 1×1 white texture |
| Indirect light | `light_from_probes` in `probes.wgsl`, and its use in `light_around` | group 6: 4 to 8 | `ProbeGrid::enabled = 0`, from `ProbeResources::none` |

- The opaque and the transparent pass each keep their own set of these stand-ins: a 1×1 depth texture, a 1×1 map array, a buffer of disabled cascades, a buffer of lamp matrices and a resource set of empty probes.
- Fog, the lights, their clusters, the sky's light and the material are not slots. They stay in the shared part.

### Other engines

From their documentation and source code (December 2026):

| Engine | How a lit shader gets an optional technique | The bindings of a technique that is off |
|---|---|---|
| Bevy | Text: `#ifdef` of `naga_oil` up to 0.18, `@if` of WESL since 0.20, from flags of `MeshPipelineKey` | Up to 0.16 always declared, with a stand-in image. Since May 2026 (#23982) the layout of the view is made on demand from `MeshPipelineViewLayoutKey` (bits for ambient occlusion, contact shadows, irradiance volumes and more), and a binding is declared under the same `@if` as its code. The reason given: the old layout "uses too many bindings even if features like ssr, environment map are unused" |
| Unity URP | Keywords (`multi_compile`, `shader_feature`): one program for each combination. Programs of a feature that a project does not use are stripped (`_MAIN_LIGHT_SHADOWS`, `_SCREEN_SPACE_OCCLUSION`) | Not documented |
| Unreal 5 | Permutations (`TShaderPermutationDomain`), compiled as defines; `ShouldCompilePermutation` leaves out those not needed | A resource that the compiled permutation does not bind is cleared from the pass (`ClearUnusedGraphResources`) |
| Godot 4 | Defines for large modes, specialization constants for small ones, and since 4.4 an ubershader that reads them from push constants while the specialized pipeline compiles. Ambient occlusion, contact shadows and reflections are flags in a uniform buffer, read at run time | Always bound; a black texture when ambient occlusion is off |

What WGSL and wgpu allow:

- **A binding belongs in the layout only if an entry point uses it.** WebGPU checks each binding that is "statically used by entryPoint", and a variable is statically used if its name appears in a function that the entry point calls. A file that is not joined, or a function that is not called, needs no binding.
- **Constants that a pipeline overrides (`override`) do not help.** A binding read inside `if` on such a constant is statically used whatever its value. naga 30 replaces the constant and folds expressions, but does not remove a branch that cannot be taken, so its code reaches Metal.
- **WGSL has no conditional compilation.** WESL's `@if` is a proposal (gpuweb #5140). Joining files is what remains in WGSL itself.

What this section takes from them: **text, as all four do for their large choices, and a layout made from the same key, as Bevy does since May 2026.** Not Godot's run-time flags, since our choice changes only when the frame is put together, and not Unreal's and Unity's lists of precompiled permutations, since five slots with two versions give 32 shaders at most, and a frame makes one of them when it is put together.

### The border

Each of the five slots has one function that the shared part calls, and one file for each version that defines it. Every file declares the bindings it uses, at fixed numbers. Names are of what the function answers, not of the technique:

| Slot | Function | Versions (files in `shaders/surface/`) | Bindings of the version that has some |
|---|---|---|---|
| Sun shadows | `fn sun_reaches(position: vec3<f32>, normal: vec3<f32>) -> f32` | `sun_cascades.wgsl`, `sun_none.wgsl` | group 3: 6 maps, 7 comparison sampler, 8 cascades |
| Lamp shadows | `fn lamp_reaches(lamp: Lamp, position: vec3<f32>, normal: vec3<f32>, to_lamp: vec3<f32>) -> f32` | `lamps_shared_maps.wgsl`, `lamps_none.wgsl` | group 6: 2 maps, 3 matrices, 9 a comparison sampler of its own |
| Contact shadows | `fn contact_reaches(position: vec3<f32>, normal: vec3<f32>, to_light: vec3<f32>) -> f32` | `contact_screen_space.wgsl`, `contact_none.wgsl` | group 3: 3 settings, 4 depth pyramid |
| Ambient occlusion | `fn screen_occlusion_at(pixel: vec2<i32>) -> f32` | `occlusion_screen_space.wgsl`, `occlusion_none.wgsl` | group 6: 1 |
| Indirect light | `fn light_around(position, normal, viewer, reflected: vec3<f32>, roughness: f32) -> Surroundings` | `indirect_probes.wgsl` (with `probes.wgsl`), `indirect_sky_only.wgsl` | group 6: 4 to 8 |

- **"None" returns what the stand-ins give today:** `1.0` for the four that answer how much arrives, and the light of the sky alone for indirect light. The code of the other versions is moved, not changed, except for the checks that only the stand-ins needed (below).
- **The lamp's test for a layer moves into `lamp_reaches`,** so that the shared part only multiplies by its answer.
- **Lamp shadows get their own comparison sampler** (group 6, 9), so that they no longer read the sampler of the sun. It is the same sampler object, so the result is the same.
- **The shared part** is `pbr_forward.wgsl` without the code above: the camera, lights and their clusters, the BRDF, the light of the sky, fog, the material, `light_of`. `oct_encode` and `oct_decode` (in `probe_common.wgsl`) stay shared, since deferred lighting reads its normals with them. The entry points are in two files: `surface_forward.wgsl` (`vs_main`, `fs_solid`, `fs_main`) and the present `deferred.wgsl`.
- **The binding numbers stay as they are,** so that a layout with some numbers missing is still valid, and nothing is renumbered.

### The key, the shader and the layouts

```rust,ignore
/// Which version of each slot the shader of a surface contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceShader {
    pub sun_shadows: bool,
    pub lamp_shadows: bool,
    pub contact_shadows: bool,
    pub occlusion: bool,
    pub probes: bool,
}

impl SurfaceShader {
    /// The text, joined from the shared part, the file of each chosen version and the
    /// entry points of `entry`.
    pub fn source(self, entry: SurfaceEntry) -> String;
    /// The entries of groups 3 and 6, with the bindings of the chosen versions only.
    pub fn shadow_entries(self) -> Vec<wgpu::BindGroupLayoutEntry>;
    pub fn effect_entries(self) -> Vec<wgpu::BindGroupLayoutEntry>;
}
```

- `FrameFeatures::update` makes the key from the configuration, the one place that turns settings into features. It becomes part of the settings of the two features that draw surfaces, `SurfaceLight` and `SortedBlended`. Their kept passes are kept while the key stays the same (`KeptPass<OpaquePass, SurfaceSettings>`, `KeptPass<TransparentPass, SurfaceShader>`), so choosing another version makes new pipelines for those two passes, and changing a setting of a version does not, as today.
- The bind groups are made from the same key. A resource of a version that is not chosen is not asked for. The stand-ins of both passes go, and so does `ProbeResources::none()`. `CsmUniform::disabled()` stays: the pass of the sun's shadows starts from it. The `enabled` fields of `ContactShadowUniform` and `ProbeGrid` were 0 only in a stand-in, so they go with the checks of them in the shader.
- `PBR_FORWARD_SHADER`, a public constant, goes; `SurfaceShader::source` takes its place.

### What changes in a picture

Nothing should, but it cannot be promised. The "none" versions return exactly what the stand-ins give, so the same arithmetic remains. Metal, however, compiles with relaxed or fast math, which wgpu does not change (wgpu #10867 asks for a setting): it may contract and reorder the arithmetic that remains in another way, once the code around it is gone. This is the case that REQ-RND-031, criterion 3, was written for: a change that touches a shader may differ by 1 of 255 in a channel, with a mean difference of at most 0.01%. The pull request reports which pictures are equal in every byte and which are not.

### What is checked

| What | Checked by |
|---|---|
| Criterion 9 | A unit test joins the shader for each of the 32 keys and each entry, and finds in the text the names of the chosen versions only (`sun_shadow_maps`, `local_shadow_maps`, `contact_shadow`, `screen_occlusion`, `probe_grid`) |
| Every shader is valid | The same test parses and validates each with naga, without a GPU |
| The layouts fit the shaders | The same test compares, for each key, the bindings that naga finds in groups 3 and 6 with the entries of the layout |
| Pictures and speed | REQ-RND-031: `scripts/same_pictures.sh`, and the speed procedure of criterion 5 |
| What a frame makes | `tools/benchmark/counts.json`, changed as far as the stand-ins that go were counted |

### Order of the pull requests

1. **This section** (docs).
2. **The cut.** The files, `SurfaceShader`, the layouts from the key, the stand-ins and `enabled` fields that go, and the test of criterion 9. It moves WGSL more than it writes any, so it is one pull request. Every criterion of REQ-RND-029 then has its test, so the requirement becomes Verified, and step 5 is done.

Both are done (#423, and the pull request that closes #421). What the cut found:

- **Transparent objects take ambient occlusion "none" always.** Their pass bound a white texture in its place even when ambient occlusion was chosen, since the occlusion of the picture belongs to the surfaces behind them. `FrameFeatures::update` says so where it makes their key.
- **The objects and their materials** (groups 2 and 4, the vertex shader, normal maps) moved with the entry points into `surface/forward.wgsl`, so deferred lighting no longer declares them. `oct_encode` and `oct_decode` moved into `octahedral.wgsl`, joined to the surfaces and to the probes' own shaders.
- **Pictures** (`scripts/same_pictures.sh`): 27 of 29 are equal in every byte. `default` and `no-indirect-light`, the two with indirect light "sky only", differ in one pixel of 230,400 each, by 1 of 255: the arithmetic that remains is arranged differently by Metal once the code of the probes is gone. That is within criterion 3 of REQ-RND-031, and `--shader` passes.
- **What a frame makes** (`counts.json`): on the first frame, 8 buffers, 6 textures and 4,032 uploaded bytes fewer, the stand-ins of the two passes. The work of every later frame and the pipelines are the same.

### What is not decided here

- **The material.** Textures of a material and its flags stay as they are: a material is not a slot.
- **A shader library** (modules, variants from a key, pipelines kept across frames), step 4 of the design. It can replace the joining later without changing a border.
- **A feature of a game that adds code to the shader of surfaces.** Step 6 adds features with their own passes; one with its own shader code needs a border of its own, decided then.

Sources: [Bevy `mesh_view_bindings.rs` on main](https://github.com/bevyengine/bevy/blob/main/crates/bevy_pbr/src/render/mesh_view_bindings.rs), [the same in 0.16](https://github.com/bevyengine/bevy/blob/v0.16.0/crates/bevy_pbr/src/render/mesh_view_bindings.rs), [Bevy #23982](https://github.com/bevyengine/bevy/pull/23982), [Bevy #25088 (WESL)](https://github.com/bevyengine/bevy/pull/25088), [Unity: declaring keywords](https://docs.unity.com/en-us/engine/6000.7/manual/materials-and-shaders/shaders/writing-custom/shader-writing/sl-multiple-program-variants/declare), [URP stripping](https://docs.unity.com/en-us/engine/current/manual/materials-and-shaders/built-in/shaders-in-universalrp/shader-stripping/features-and-keywords), [Unreal `FShaderPermutationBool`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/RenderCore/FShaderPermutationBool), [Unreal `ClearUnusedGraphResources`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/RenderCore/ClearUnusedGraphResources), [Godot #90400 (ubershader)](https://github.com/godotengine/godot/pull/90400), [Godot `render_forward_clustered.cpp`](https://github.com/godotengine/godot/blob/master/servers/rendering/renderer_rd/forward_clustered/render_forward_clustered.cpp), [WebGPU: statically used](https://www.w3.org/TR/webgpu/#gpuprogrammablestage), [WGSL: statically accessed](https://www.w3.org/TR/WGSL/#statically-accessed), [WGSL: reassociation and fusion](https://www.w3.org/TR/WGSL/#reassociation-and-fusion), [naga 30 `pipeline_constants.rs`](https://github.com/gfx-rs/wgpu/blob/v30.0.2/naga/src/back/pipeline_constants.rs), [gpuweb #5140](https://github.com/gpuweb/gpuweb/issues/5140), [Apple `fastMathEnabled`](https://developer.apple.com/documentation/metal/mtlcompileoptions/fastmathenabled), [Apple `MTLMathMode.relaxed`](https://developer.apple.com/documentation/metal/mtlmathmode/relaxed), [wgpu #10867](https://github.com/gfx-rs/wgpu/issues/10867).

## Step 6: a game's own features

REQ-RND-030: "A game SHALL be able to add its own feature to the frame, and to fill a slot with its own version, through the interface that the engine's features use, without a change to any crate of the engine." ADR-0010 names the points ("after solid objects, before tone mapping, after tone mapping") and gives each slot "one variant for a feature from outside". This section settles how a game hands over its feature, where each point is, how a feature changes the picture, and what becomes public. Issue #431.

### What is there on `develop` of 2026-12-11

- `RenderFeature` (`name`, `reads`, `build`), `Reads`, `FrameBuilder`, `FramePlan` and `FrameTargets` are public. So are `Node`, `NodeContext` and `PassResources`, which a pass gets when it runs, and the graph's `RenderPassBuilder` and handles.
- **Private to the crate** (`pub(crate)`), and used by every feature of the engine:
  - `KeptPass`, `Slot` and `Version`, with which a feature keeps its passes;
  - `FrameBuilder::add_kept`, `add_display` and `add_into_display`, which add a pass;
  - `FrameBuilder::graph`, through which features declare the textures their passes make.
- **The features** are made only by `FrameFeatures::update`, from enums that list the engine's versions. There is no place for a feature of a game.
- **A pass finds the views of the textures by fixed fields:**
  - textures of the graph are in `PassResources::targets` (`hdr`, `depth`, `normals`, and so on), filled for the handles of `FrameTargets`;
  - textures that a pass makes and keeps are in `PassResources::outputs` (`occlusion`, `bloom`, and so on), filled by that pass.
  - A texture with no field cannot be found, so a game's own texture cannot.

### Other engines

From their documentation and source code (December 2026):

| Question | Bevy (0.18, and main) | Unity URP (Unity 6) | Godot 4 | Unreal 5 |
|---|---|---|---|---|
| How a game adds a pass, and where | A node between two nodes of the graph (0.18). On main, a system ordered `.before()` or `.after()` one of the engine | A renderer feature on the renderer's list; each pass has one of 18 events (`AfterRenderingOpaques`, `BeforeRenderingPostProcessing`, ...) | A `CompositorEffect` with one of five points, the last before all post-processing. None after tone mapping | A scene view extension with hooks (`PrePostProcessPass`, `SubscribeToPostProcessingPass` with `Tonemap`, `FXAA`, ...) |
| Several at one point | No fixed order without an explicit one | Order in which they were added (a stable sort by event) | Order of the list | `GetPriority()`, higher first |
| A game's version of a built-in technique | No way. The texture of ambient occlusion is bound only with the engine's own component, whose fields are private | No public way. `ssaoTexture` has an `internal` setter; the lit shaders read a global with a fixed name | No way. The built-in pass makes the texture after the last point where a game could write it | Indirect light only: the method "plugin" hands the G-buffer, depth and the picture to the game. The interface is in a private header |
| How it finds the textures | Typed: `ViewPrepassTextures` (depth, normals, motion), `ViewTarget` | Typed handles: `UniversalResourceData` (`activeColorTexture`, `cameraDepthTexture`, `cameraNormalsTexture`) | Typed getters for colour and depth, others by name | Typed: `FSceneTextures`, `FPostProcessMaterialInputs` |
| A pass that changes the picture | `post_process_write` swaps two textures; the pass reads one and writes the other | Writes a new texture and sets `cameraColor` to it; reading and writing one texture in one pass is not allowed | Writes in place, one pixel at a time, in a compute shader | Returns a new texture |
| Where the game keeps it | A component on the camera | On the renderer's asset; `SetActive(false)` skips it | A `Compositor` on the camera or the environment | The game holds the extension; it ends when the game lets it go |

What this section takes from them:

- **Named points, in the order of a list:** as Unity and Godot.
- **Typed handles:** as all four.
- **A pass that changes the picture writes a new texture and puts its handle in the place of the old one:** as Unity and Bevy. This keeps reading and writing apart without a copy.
- **The game holds its feature, and the configuration names it:** as Unreal.

Where it goes further: a version of a slot from a game is official for every slot whose border is a texture. Only Unreal has one, for one slot.

### A game's feature in the configuration

```rust,ignore
let outline = GameFeature::new(Outline::new(color));   // the game keeps a copy of the handle
let mut config = RenderConfig::default();
config.added.push(Added { point: Point::BeforeToneMapping, feature: outline.clone() });
config.occlusion = Occlusion::Custom(GameFeature::new(ConstantOcclusion(0.5)));
```

- **`GameFeature`** holds the game's `RenderFeature` behind an `Arc<Mutex<..>>`.
  - It is `Clone`, and two are equal when they hold the same feature. A configuration with the same features is therefore the same configuration, as it must be, since every change of the configuration puts the frame together again.
  - The feature keeps its passes inside itself, with `KeptPass`, like the engine's. They are kept while the game keeps the handle, across sizes and changes of other settings.
- **`RenderConfig::added`** is a list of `Added { point, feature }`. Features at one point add their passes in the order of the list.
- **Removing a feature from the configuration** removes its passes from the next frame, and the textures that the frame made for it (criterion 5). Resources it keeps itself last as long as the game holds the handle.

### The points

| Point | Comes after | Comes before | The picture there |
|---|---|---|---|
| `AfterSolid` | The light of solid objects and the sky (`SurfaceLight`) | Reflections, transparent objects | `targets.hdr`, at the render size |
| `BeforeToneMapping` | Transparent objects and texts in the world | Smoothing, exposure, bloom and tone mapping | `targets.hdr`, at the render size |
| `AfterToneMapping` | Tone mapping | Fast smoothing (FXAA) | `targets.ldr_output`, for the display |

- **"Before tone mapping" is before all of post-processing,** as in Unity, Godot and Unreal. An effect there is smoothed by temporal anti-aliasing and measured by the exposure, like the rest of the scene.
- **A feature that changes the picture** makes a texture (`FrameBuilder::create_texture`), draws into it from the picture, and puts it in the place of the picture (`FrameTargets::replace_picture`). The features after it read the new one. `replace_picture` keeps `display_hdr` in step where it is the same handle as `hdr`.
- **A feature after tone mapping** asks for the tone mapped picture (`Reads::tone_mapped`), as FXAA does. When no fast smoothing writes the output after it, the frame ends with a copy of the picture into the output. That pass is there only then.

### A game's version of a slot

```rust,ignore
pub enum Occlusion {
    ScreenSpace(SsaoSettings),
    /// A version of the game. It puts its texture in `targets.occlusion`.
    Custom(GameFeature),
    #[default]
    None,
}
```

- **The border of a slot is what it delivers** (ADR-0010). A game's version delivers the same: for ambient occlusion, a texture in `targets.occlusion` at the render size, with the open part in red.
- **The shader of surfaces** then contains `occlusion_screen_space.wgsl`, which reads that texture. The key of step 5 says "a texture is delivered", whoever made it.
- **Now: ambient occlusion,** for criterion 3.
- **Later, the same way:** the slots whose border is a texture or a buffer (reflections, bloom, exposure). Each comes with its own test, when a game needs it.
- **The slots whose border is a function in the shader of surfaces** (shadows of the sun and of lamps, contact shadows, indirect light) need a game to bring WGSL for that function and its bindings. That is not decided here.

### Textures by their handles

- **`FrameBuilder::create_texture(name, desc)`** makes a texture that lives for one frame and that the graph makes and frees.
- **`FrameBuilder::declare_texture(name)` and `declare_buffer(name)`** declare one that a pass makes and keeps, as the shadow maps of the sun. They take the place of the graph's `declare_pass_texture` and `declare_pass_buffer`, which the engine's features reach today through the private field `graph`.
- **`PassResources::texture(handle)`** gives the view of a texture of the frame from its handle:
  - for a texture of the graph, the graph's own;
  - for one that a pass makes and keeps, what that pass gave with `PassResources::give(handle, view)`.
  - Only the textures that the pass declares, as read or written, are found. Another is not ordered before the pass, and the graph may give its memory to another texture in between. Unity's render graph refuses such a read in the same way.
  - The name is not `view`, which `PassResources` already uses for the buffers of the camera.
- **`PassResources::texture_object(handle)`** gives the texture itself, for a texture of the graph. The pyramid of depth needs it, to copy between its levels.
- **A game's pass reads depth and normals** by `texture(targets.depth)` and `texture(targets.normals)`: the same handles as the engine's features (criterion 4).
- **The engine's ambient occlusion gives its texture with `give`,** so that the surface finds the occlusion of either version by `texture(targets.occlusion)`. The other fields of `PassOutputs` can move the same way later. They are not changed here.

### A kept pass and the handles of one frame

A pass is kept across frames that are put together again (`KeptPass`), but the handles are numbered again each time. Switching on temporal anti-aliasing, for one, adds the texture of motion before all others. So a pass cannot keep the handles from when it was made: it gets them each time it runs.

- **`FrameBuilder::add_pass(pass, targets, node, init, run)`**: `init` makes the node the first time, and `run` draws with it. `run` is made again each time the frame is put together, and holds the handles of that frame. This is Unity's render function with its pass data.
- **`add_kept`** is `add_pass` whose `run` is the node's own `Node::run`, for a node that reads only the fixed fields of `PassResources`. `add_display` and `add_into_display` stay as they are.
- **`TargetViews::handles`** is the `FrameTargets` that the pass was added with. A node of `add_kept` finds the handles of its frame there, as the surface finds ambient occlusion by `texture(handles.occlusion)`. `add_pass` is for the handles that `FrameTargets` has no field for, such as a texture of the game's own.
- **`FrameBuilder::add_compute`** does the same for a compute pass. The motion vectors and the pyramid of depth, which add their passes through the graph itself today, use it.

### What becomes public

For criterion 6: "No item that [the engine's features] use is private to the crate."

- `KeptPass` and `Slot` (as `KeptNode`, the node that a pass keeps), and `Version`;
- `FrameBuilder::add_kept`, `add_display` and `add_into_display`; `add_pass`, `add_compute`, `create_texture`, `declare_texture` and `declare_buffer`, new;
- `PassResources::texture`, `texture_object` and `give`, and `TargetViews::handles`, new;
- `FrameTargets::replace_picture`, `GameFeature`, `Added` and `Point`, with the game's features.

The engine's features stay in `pipeline_builder/`, and stay private themselves: only what they use has to be public. No feature reaches the graph, the plan or the shared resources of `FrameBuilder` through its fields. The test of criterion 6 is the file of picture tests. It is in `vibe-engine`, so it can use nothing else.

### What is checked

| REQ-RND-030 | Checked by |
|---|---|
| 1, 2 | A picture test for each point. An effect that tints the picture by a known colour shows that colour, and without it the picture is the same as before |
| 3 | A version of ambient occlusion that writes a constant. With 1 the picture is that of "none" (within the limit of REQ-RND-031 for shaders, since the shader then reads a texture); with 0 the surfaces that only the sky lights turn darker, and those in the sun do not |
| 4 | The effects of 1 and 2 read depth and normals with `texture(targets.depth)` and `texture(targets.normals)`, and bring their own WGSL |
| 5 | The counts of a frame, after the feature is taken out of the configuration, equal those of a frame that never had it |
| 6 | The tests are in `crates/vibe-engine/tests/render_features/game_features.rs`, which uses the public API only |

REQ-RND-031 applies to every pull request: the engine's own frames do not change (`scripts/same_pictures.sh` in every byte), nor does their speed.

### Order of the pull requests

1. **This section** (docs).
2. **The public interface.** What becomes public, `add_pass`, `add_compute`, the textures by their handles, and the engine's ambient occlusion through `give`. No picture changes.
3. **The game's features.** `GameFeature`, `Added`, `Point`, `Occlusion::Custom`, `replace_picture`, the copy at the end, and the tests of REQ-RND-030. Then REQ-RND-030 is Verified, and ADR-0010 is done.

### What the code showed

- **The engine hands its own textures to the graph by handle:** the display, the picture, the picture at the size of the display, and depth. It now uses the handles that the frame started with (`CompiledPipeline::resources`). The handles at the end of the frame would name the game's texture after `replace_picture`.
- **The engine's HDR texture holds the picture only up to the first feature that replaces it.** What reads the picture after the frame, as `HeadlessRenderer::render_hdr` does, sees it from before that feature. The display is not affected.
- **A feature belongs to one renderer.** Its passes keep pipelines made on the device of that renderer, so two renderers each get a feature of their own. The documentation of `GameFeature` says so.
- **Two more public methods:** `FrameBuilder::picture_desc` and `tone_mapped_desc`. They describe a texture that can take the place of the picture. A texture without the usages of the engine's picture (temporal smoothing and reflections copy from it) would fail later in the frame, far from the feature that made it.
- **The copy to the display at the end** is the AA pass with smoothing off, which already copied the tone mapped picture when FXAA was switched off while the game ran.

### What is not decided here

- **A game's code in the shader of surfaces,** for the slots whose border is a function there (above).
- **A game's version of the surface,** such as a visibility buffer. ADR-0010 says it replaces several slots at once and that the order of slots would then have to become data.
- **Several views in one frame.** REQ-RND-030 leaves them out.

Sources: [Bevy 0.18](https://bevy.org/news/bevy-0-18/), [Bevy 0.19 migration](https://bevy.org/learn/migration-guides/0-18-to-0-19/), [Bevy `ssao/mod.rs`](https://github.com/bevyengine/bevy/blob/a9abe93e56020054d6af1ac1d080b4fc38f24b91/crates/bevy_pbr/src/ssao/mod.rs), [Bevy `ViewTarget::post_process_write`](https://github.com/bevyengine/bevy/blob/a9abe93e56020054d6af1ac1d080b4fc38f24b91/crates/bevy_render/src/view/mod.rs), [Unity injection points](https://docs.unity.com/en-us/engine/6000.0/manual/render-pipelines/universal-render-pipeline/customizing-urp/inject-a-render-pass/custom-pass-injection-points), [Unity `UniversalResourceData`](https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@17.0/api/UnityEngine.Rendering.Universal.UniversalResourceData.html), [Unity: reading and writing a texture](https://docs.unity3d.com/Manual/urp/render-graph-read-write-texture.html), [Godot `CompositorEffect`](https://docs.godotengine.org/en/latest/classes/class_compositoreffect.html), [Godot `RenderSceneBuffersRD`](https://docs.godotengine.org/en/latest/classes/class_renderscenebuffersrd.html), [Godot compositor](https://docs.godotengine.org/en/latest/tutorials/rendering/compositor.html), Unreal's `SceneViewExtension.h`, `PostProcessMaterialInputs.h` and `IndirectLightRendering.cpp` in its source at `1247d3d` (Epic's repository, which needs an account linked to Epic).

## Open questions

- **The default frame.** This page keeps today's defaults, so that nothing changes. Whether a game should get shadows, ambient occlusion and temporal anti-aliasing without asking is for the maintainer, after step 4, with pictures.
