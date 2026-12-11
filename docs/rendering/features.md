# Features and slots

How step 4 of [ADR-0010](../decisions/ADR-0010-borders-in-the-renderer.md) is built: the trait of a feature, the slots with their settings, and the order of the work. The ADR decided the shape and left the names "to the first pull request that adds it". This page settles them before the code, so that the pull requests of step 4 only carry them out.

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
- **Smoothing** includes the step from the render size to the display size, which today is the pass `scale` after temporal anti-aliasing. FXAA reads the tone mapped picture, so `Fast` also gives a second feature, `FastSmoothing`, after tone mapping, as today. A game switches between `Temporal` and `Fast` by changing the setting. Today it can switch without a new frame (`set_anti_aliasing`); afterwards the frame is put together again, and temporal anti-aliasing starts its history again when it is chosen anew.
- **Exposure in stops** (`output.exposure`) stays a setting of the frame, not of a slot: it applies to both versions.
- **The debug views** become one feature at the end of the frame, which adds the pass of the chosen view only (`debug.mode`). Until #384 their four passes were part of every frame.
- **Shared products made on request**: normals and roughness (by the surface), the depth pyramid and motion vectors (by the feature `FromDepth`, right after the depth of the surface). Each is made when some feature's `reads` asks for it, and not otherwise. Ambient occlusion does not read the pyramid, so a frame with ambient occlusion and nothing else that reads it no longer makes the pyramid; its picture is the same in every byte.
- **2D games.** ADR-0014 (proposed) asks that every slot of 3D can be "none", the surface too. The enums allow it: `Surface::None` is added with the first requirement of 2D, and a frame then still has its targets.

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
| 9. Shaders contain the chosen versions only | Step 5 |
| 10. Every value read as a setting can be reached, and a change takes effect | `settings.rs` |

## Order of the pull requests

1. **The trait and the frame builder.** `RenderFeature`, `Reads`, `FrameBuilder`. The 22 functions become 16 features, built from today's configuration by one function, `FrameFeatures::update`, which also holds their order. Which textures are made on request comes from `reads`. Features own their passes, and `KeptPasses` goes. No public setting changes.
2. **The configuration.** `RenderConfig` with one enum for each slot replaces `RenderPipelineConfig`. Every example, test and tool that sets `features.*` changes in the same pull request. The shadows of the sun and of lamps, one switch until then, become two slots. The `enabled` fields inside the settings of a version stay for one more pull request; the engine sets them from the slot.
2b. **Settings reach the features.** Each feature keeps its passes while its version stays chosen and the size is the same, and is told new settings when they change. `on_settings_changed` in every frame, the special case for tone mapping and the `enabled` fields go. A change of a setting then costs no new pipeline, which also makes switching `smoothing` while the game runs cheap.
3. **The debug views** become a feature that is only in the frame while a view is chosen. This came with 2b, since the views read the chosen view through the hook that 2b removes.
4. **The checks of REQ-RND-029** that did not exist yet: a version not chosen adds nothing (5), the default frame (2), every version through the same picture tests (4).

All four are done (#390, #405, #412, and the checks in the pull request that closes #384).

The first two are the large ones. 3 and 4 may join them if they stay small.

## Open questions

- **The default frame.** This page keeps today's defaults, so that nothing changes. Whether a game should get shadows, ambient occlusion and temporal anti-aliasing without asking is for the maintainer, after step 4, with pictures.
