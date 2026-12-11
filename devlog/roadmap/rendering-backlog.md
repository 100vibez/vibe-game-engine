# Rendering Backlog

Everything about rendering that is open, in one place, as of 2026-12-05 (issue #204). Issues closed since were marked on 2026-12-09 (#333).

This page is a list, not a plan. It exists so that nothing is forgotten while the design and the plan are made. Nothing here is in an agreed order, and an entry is not a commitment. When the plan exists, each entry becomes an issue, a requirement or a line that is struck out, and this page is removed.

| For | See |
|---|---|
| What the renderer does today | [status/rendering.md](../status/rendering.md) |
| The design it should grow into | [docs/rendering/design.md](../../docs/rendering/design.md) |
| The steps of the design and their state | [render-engine.md](render-engine.md) |

## 1. Where we stand

- The renderer draws Sponza with deferred lighting, kept shadows of the sun, ambient occlusion, reflections on the screen, TAA, automatic exposure, clustered lamps and compressed textures. Each has a test, and the pictures are compared with a path tracer.
- Indirect light comes from probes in a grid. It is the weakest part: 16% away from the reference in Sponza.
- Two rounds of a study on better indirect light gave no candidate that the maintainer accepts. The limits that the first round proposed were withdrawn.
- What a shipped renderer reaches in our scenes is not measured yet.
- The code had about 6,000 lines that no frame uses (#206 removes most of them), two models of settings, and one function of 730 lines that knows every pass. It has no place where a second technique for the same job could be chosen. See section 5.

## 2. Decisions that only the maintainer can take

These block the most. Each has a recommendation.

| # | Question | Recommendation |
|---|---|---|
| 1 | What does "can stand next to shipped renderers" mean in numbers: which scenes, which machine, and by when? | Sponza, on the RTX 2080 Super. Measure first, then set limits. The measurements of other software are not kept in this repository |
| 2 | ~~Does the structure of the code come before new techniques?~~ | Answered on 2026-12-05: yes. The proposal for the borders is ADR-0010, with REQ-RND-029 to REQ-RND-031 (issue #217). Accepted on the same day. All six steps are done (#225, #228, #265, #274, #384, #421, #431) |
| 3 | ~~Will the engine be published as open source?~~ | Answered: the repository is public under the MIT license. Code of NVIDIA (NRD, SHARC) cannot be used, since its license forbids that it ends under an open-source license. Our own denoiser is written from the published descriptions |
| 4 | May candidates for indirect light be tried inside the engine, on a branch that is never merged, before limits are accepted? | Yes. Pictures without textures and anti-aliasing cannot be judged by eye. ADR-0007 needs the maintainer's word for it |
| 5 | ~~Six requirements were built before they were accepted (REQ-RND-015, 020 to 024). Accept them as they are?~~ | Answered on 2026-12-09: 015 and 021 to 024 are accepted and have their status (PR #341). Only REQ-RND-020 still waits for the decision on indirect light |
| 6 | ~~ADR-0004 (text)~~ and ADR-0009 (rays) are still proposed | ADR-0004 is accepted (recorded on 2026-12-09, #334, PR #341). ADR-0009 is still proposed: its part about rays can be accepted, since #184 is measured. The rest waits for #201 |
| 7 | Old code that is public but unused: `RenderWorld`, `RenderPlugin`, `UnlitPipeline` (used by one example and by the editor) | Remove the first two. Keep `UnlitPipeline` until the editor draws with the engine's renderer. Both are removed; `RenderPlugin` in #374 |

## 3. Open issues and pull requests

| # | What | Still makes sense? | Next |
|---|---|---|---|
| #86 | Tracker of the new renderer | Yes, but its list is out of date: it shows #85, #115 and #105 as open or missing | Rewrite it from the plan |
| #89 | Counters for every frame (REQ-RND-013) | Yes. Without them nobody sees when a change adds work | In progress: pull request #337 is open, before step 3 of ADR-0010 (#274) |
| #90 | Time of every pass (REQ-RND-014) | Yes. On Apple GPUs the times of passes overlap, so the whole frame has to be timed by the clock there | After #89 |
| #91 | Benchmarks | Mostly done in `tools/benchmark`. The label "blocked" is wrong | Narrow it to what is left: scenes with many materials, counters, a run in CI |
| #92 | Fetch, view and measure Sponza (REQ-RND-016) | Mostly done. It says "blocked by #83", which is closed | Narrow it to the script that fetches the scene |
| #100 | Make the reference scene clearly faster | It asked for more than 48 FPS. Sponza now runs at 94 FPS on the M5 | Closed by the maintainer's decision of 2026-12-05. What is left is the study of the sun's shadows (section 7) |
| #116 | Comparison with a path tracer (REQ-RND-019) | Closed on 2026-12-09. It has a moving camera (#288) and TAA of a still picture (#305). Reflections on the screen and indirect light alone moved to #201 | Flicker between frames is still not measured, so no limit on flicker can be checked yet |
| #101 | Text as a part of the engine | Yes, and independent of everything else here | Waits for ADR-0004 |
| #165 | Error once per second while the window is not shown on Wayland | Yes. Small defect | Fix |
| #181 | Compressed textures miss a picture limit on the RTX by 0.01 points | Yes. By ADR-0007 the limit stays | Find out why the card gives other numbers |
| #184 | Ray queries on the RTX 2080 Super | Yes. The card reports them. The programs were not run there yet | Run them |
| #168 | Research: cloud machines for more graphics cards | Yes, later | Stays in the backlog |
| #201, PR #202 | Second round of the study on indirect light | Paused by this stock-take. PR #202 withdraws limits that are in `develop` and were rejected | Merge #202. Go on after decisions 1, 2 and 4 |
| #196, PR #199 | Code limits in CI | Done: `scripts/code_standards.py` with a baseline, a required check | A change that removes violations lowers the baseline |

## 4. Requirements

### Written, with their state

| Requirement | State in the file | In fact |
|---|---|---|
| REQ-RND-013 | Implemented | Built (#89) |
| REQ-RND-014 | Implemented | Built (#90). The times were not seen in the overlay of the viewer, which does not exist yet |
| REQ-RND-015 | Implemented | Built in `tools/benchmark`, with scenes with many materials, counters and CI. The test that two runs draw the same pictures is missing |
| REQ-RND-016 | Proposed | Sponza is drawn and measured, and `scripts/fetch_sponza.py` fetches it. The viewer is missing |
| REQ-RND-017 | Implemented | Built. 1.4 ms where 1.2 ms is allowed. The limit stays |
| REQ-RND-019 | Implemented | Built, except indirect light alone (#201) and flicker between frames |
| REQ-RND-020 | Proposed | Built and tested with #156. Waits for the decision on indirect light |
| REQ-RND-021 | Implemented | Built and tested with #156. On smooth scenes of `vibe-reference`, criterion 1 is not met |
| REQ-RND-022, 023 | Verified | Built and tested with #156 |
| REQ-RND-024 | Implemented | Built. 1.1 ms where 1 ms is allowed. The limit stays |
| REQ-RND-027 | Proposed | Nothing built. The rays are measured on both machines (#184) |
| REQ-RND-028 | Rejected | Limits withdrawn in PR #202. New ones come with #201, as a new requirement |

### Promised in the design or in a decision, without a requirement

Each line needs a requirement with limits before its code begins (ADR-0007). They are grouped by the step of the design. The source is the place that makes the promise.

**Structure**

| Candidate | Source |
|---|---|
| Each part that can be replaced has a border. The engine's own version uses the same border, every version passes the same picture tests, and the choice is a setting with a default | `design.md`, "Parts that can be replaced"; ADR-0008 |
| A game adds a feature without changing the engine | `design.md`, "Features" |
| Frame graph: typed resources, an error when it is built that names the pass, passes that nobody reads are left out | `design.md`, "Frame graph" |
| Several views in one frame: split screen, mirrors, the viewport of the editor | `design.md`, "Views" |
| A resize creates textures only, no passes and no pipelines | `design.md`, "Frame graph"; status, "Performance" |
| Every public setting has an effect or is removed | status, "Settings without effect" |
| Forward and deferred give the same picture, and both can be chosen | ADR-0006 |
| Shaders: each piece of maths exists once, variants come from a key, pipelines are kept | `design.md`, "Shaders" |
| Shaders and settings reload while the game runs, and an error keeps the old one | `design.md`, "Shaders" |
| A lost surface or device is recovered. A feature that fails is switched off and reported once | `design.md`, "Robustness"; #165 is one case |

**Scale and speed**

| Candidate | Source |
|---|---|
| A still scene creates no GPU objects and uploads only the data of the view | `design.md`, "Render scene" |
| Targets at 2560×1440 and 60 FPS on a mid-range card: 100,000 objects, 10,000 visible within 2 ms of CPU, 1,000 lights. The design says that they "are adjusted after the first measurements", and they were not | `design.md`, "Targets" |
| Culling and draw commands on the GPU, objects hidden behind others are skipped, levels of detail | `design.md`, "Visibility" |
| Loading in the background with a budget of time and memory, and placeholders until an asset is there | `design.md`, "Assets" |
| No pause longer than a frame when something new appears; pipelines are compiled in the background | `design.md`, "Targets" |
| Reversed depth, and positions relative to the camera | `design.md`, "Large worlds and stable images" |

**Light and picture**

| Candidate | Source |
|---|---|
| Indirect light at the level of shipped engines (REQ-RND-028 after its revision) | #201 |
| Flicker and trails are measured against a reference, with limits | ADR-0006, "What has to follow" |
| Shadow maps of point and spot lights are kept. More than four point lights and 24 spot lights cast shadows | `design.md`, "Light"; status |
| Objects that move block and reflect indirect light | status, "Wrong result" |
| The motion of transparent objects is known to TAA | status; REQ-RND-021, Notes |
| Temporal upscaling | `design.md`; ADR-0006 |
| Skinned meshes, with their pose of the frame before | `design.md` |
| Physical light units | `design.md`, "Light" |
| Reflection probes; fog with light and shadows in it | `design.md`, step 10 |
| Occlusion of reflected light; a rough diffuse model | ADR-0006, "What was not compared" |
| Area lights, a physical atmosphere, refraction, output for HDR displays. No source was studied for any of them | `design.md`, "How a technique is chosen" |
| Depth of field, motion blur, decals, particles, terrain, vegetation, water | `design.md`, step 11 |

**Platforms and tools**

| Candidate | Source |
|---|---|
| A base level that stays within the limits that WebGPU guarantees, can be forced on desktop, and runs in CI. At most four bind groups; the code asks for eight today | `design.md`, "Platforms and quality" |
| The picture tests pass in a browser | `design.md`, step 12 |
| ASTC or ETC2 for phones and the web | ADR-0008 |
| Stages B, C and D of the reference scene | `design.md`, "The reference scene" |
| DirectX 12 is measured. AMD and Intel cards are measured | measurement of 2026-12-04; #168 |
| Controls in the editor for features and quality | roadmap, "During all steps" |
| A debug view of how full the clusters of lights are | roadmap, step 7 |
| Lights of glTF files are imported | ADR-0001 |

## 5. Code

From a review on 2026-12-05 that read the code and ran nothing. Lines are approximate.

### Unused, safe to remove

No frame and no example uses these. Together about 6,000 lines. Pull request #206 removes the rows marked with it, about 4,600 lines.

| What | Lines |
|---|---|
| `scene/` (`GpuScene` and its buffers). #206 | 2,480 |
| `culling/gpu_cull.rs` and its shader. #206. The setting `features.gpu_culling` is removed too (#228) | 1,100 |
| The second way to run the graph, with `ResourceRegistry`, `RenderPassContext` and `ComputePassContext`. Removed (#228), with the sampler types that only it used | 900 |
| `graph/aliasing.rs`. #206 | 700 |
| The presets in `settings.rs`, and the fields of `RenderSettings` that nothing reads. Removed with the whole type (#228) | 530 |
| `TexturedPipeline` and its shader, the empty `Renderer`, two constants. #206. `BrdfLut::generate_cpu` stays for now | 270 |
| Nine values of `DebugVisualization`, `Node::on_resize`, `Node::outputs`, `PipelineTemplate::Hybrid`, `quality.post_process`, `output.hdr`, `output.target_format`. Removed (#228), and `temporal` with them | |

The crate began with `#![allow(dead_code)]`, which is why the compiler never reported any of this. The line is removed (#228). The compiler then reported nine more items: four functions for bind groups, and five fields that were stored and never read. They are removed. What it cannot report stays: public items that no frame uses, such as `BrdfLut::generate_cpu`, and unit tests that assert nothing about the engine.

### The same thing twice

- ~~Two models of settings~~: `RenderSettings` is removed (#228). It was built from `RenderPipelineConfig` in every frame. With them: two `BloomSettings`, two enums for tone mapping, two for anti-aliasing, three for quality.
- 140 lines for the sky's bind group, once in the pass for solid objects and once in the pass for transparent ones.
- 16 shaders each have their own vertex stage for a triangle that covers the screen.
- Functions copied between shaders: `oct_decode` four times, `oct_encode`, `luminance`, `linearize_depth` twice each.
- Constants for the same texture format under five names.

### What stands in the way of parts that can be replaced

1. ~~One function of 730 lines, `build_forward_plus_pipeline`, knows every pass~~: it is cut into one function for each pass, in `pipeline_builder/`, (#265), and the functions are features since #384, chosen and ordered by `FrameFeatures`. A second technique for a job is a variant of its slot and a feature, chosen in `FrameFeatures::update` (#405, #412). A game adds its own feature at a named point, and its own version of ambient occlusion, since step 6 of ADR-0010 (#431, REQ-RND-030).
2. ~~Features are switches (`ssao: bool`), not choices~~: `RenderConfig` has one setting for each slot, whose enum lists the versions of its job (#405).
3. ~~Passes hand textures to each other by name, and buffers of 4 bytes force their order~~: what they hand over is typed (`PassOutputs`), and the graph orders the passes by it (#274). What stays: `PassResources` still has 28 fields, and the matrices of the camera, the sky and the light of the view are loose in it, not in the read-only struct of the view.
4. ~~Contact shadows, clusters, cascades, fog, probes and the sky are all inside one shader of 1,150 lines~~: the shader of surfaces is joined from a shared part and one file for each chosen version of the five slots that reach into it, and its layouts hold their bindings only (#421). What stays: clusters, fog and the sky are in the shared part, since they are not slots.
5. What the default frame is, is said in one place, `RenderConfig::default` (#405), and a test draws it. What stays: every slot is 'none' by default, as before, while lighting is deferred. Whether a game should get more without asking is open.
6. ~~The four debug passes are part of every frame graph~~: only the chosen debug view is in the frame (#412).

### Limits of the code

30 files of the renderer have more than 500 lines, 91 functions more than 50 lines, and 13 are nested deeper than four levels. Since #196, `scripts/code_standards.py` checks this in CI against a baseline, so the numbers can only fall. `devlog/code-health.md` is from January and describes files that are gone.

### Small things

- Two `unwrap()` while the BRDF table is read back from the GPU (`brdf_lut.rs`).
- `VIBE_DEBUG_MODE` is read in two places.
- A pass that fails writes a warning in every frame.
- Anti-aliasing with FXAA cannot be configured, and `SMAA` silently means FXAA.

## 6. Documents

Done with #204: the plans, designs and reviews of January are in `devlog/archive/rendering-2026-01/`, and stale statements in the status page, the roadmap, three requirements and three decision records are corrected.

Still open:

- `docs/rendering/overview.md` and `materials.md` do not describe compressed textures.
- `docs/rendering/basics.md` says that an entity needs a `Material` to be drawn. A model does not.
- `crates/vibe-renderer/README.md`, the first lines of `lib.rs`, and `pass/mod.rs` name modules that are gone and call the renderer a forward one. To be corrected together with the removal of the unused code.
- `examples/multi-light-demo/README.md` promises shadows that the example does not switch on.
- Three pages claim to say what the renderer does today: the status page, `docs/rendering/overview.md` and the column "Vibe" of the feature matrix. The status page is the source; the others should point to it.
- The design has a column "Today" for its targets that was never filled from the measurements.
- The known problems on the status page have no issues.
- `devlog/code-health.md` is to be replaced by what #196 produced: `scripts/code_standards_baseline.json`, which `scripts/code_standards.py` keeps.

## 7. Studies

A technique is chosen by a study before it is built (ADR-0005).

| Topic | State |
|---|---|
| Ambient occlusion | Done, except in motion |
| Compressed textures | Done |
| Casting rays | First round done on the M5. The RTX is missing (#184) |
| Indirect light and its noise | Open again (#201). Not tried yet: a cache of light in the world, as Wright 2022 and SHARC have; the real ReBLUR in place of our imitation of it; candidates inside the engine with textures |
| Shadows of the sun | Built before its study |
| Temporal anti-aliasing and motion | Built before its study, and studied since: [anti-aliasing](../research/study-anti-aliasing.md) (#290) and [temporal upscaling](../research/study-temporal-upscaling.md) (#275, a proposal). Flicker is not measured against a reference |
| Shading, light units and exposure | Partly: the energy of rough surfaces is done |
| Geometry and shading architecture | Deferred is measured on two machines. A visibility buffer is not compared |
| Reflections and many lights with rays | Not started |
| Area lights, atmosphere, refraction, HDR displays | Not started, no sources read |

## 8. Questions for the design and the plan

Not answers. These are what the plan has to settle, in the order in which they depend on each other.

1. **The goal in one sentence, with a date.** A renderer for which game, on which machines, compared with what? Everything else is cut to fit it.
2. **The measure.** What a shipped renderer reaches in our scenes on the RTX machine, with the numbers that catch what the eye sees. Without it, limits are guesses, as the first round of the study showed.
3. **The borders in the code.** Which parts can be replaced, what the interface of each is, and how a setting chooses one. This is section 5, and step 5 of the design. Techniques that are built before it will be built twice.
4. **The tools.** Counters (#89, in progress), times (#90), and flicker in the comparison; the comparison has a moving camera since #288. They decide whether a limit can be checked at all.
5. **Then the techniques, one study at a time:** indirect light first, since it is the furthest from the reference.
