# Rendering Backlog

Everything about rendering that is open, in one place. It was first written on 2026-12-05 (issue #204) and rewritten on 2026-12-12 (#471), after each requirement was checked against the code.

This page is a list, not a plan. It exists so that nothing is forgotten while the design and the plan are made. Nothing here is in an agreed order, and an entry is not a commitment. When the plan exists, each entry becomes an issue, a requirement or a line that is struck out, and this page is removed.

| For | See |
|---|---|
| What the renderer does today | [status/rendering.md](../status/rendering.md) |
| The design it should grow into | [docs/rendering/design.md](../../docs/rendering/design.md) |
| The steps of the design and their state | [render-engine.md](render-engine.md) |
| Every requirement and its status | `scripts/docs.sh`, which generates `docs/requirements/catalog.md` |

## 1. Where we stand

- **What the renderer draws:** Sponza with deferred lighting, kept shadows of the sun, ambient occlusion, reflections on the screen, TAA, automatic exposure, clustered lamps, compressed textures and indirect light from probes. Each has a picture test, and the pictures are compared with a path tracer.
- **Its weakest part is indirect light:** 16% away from the reference in Sponza. Two rounds of a study on better indirect light gave no candidate that the maintainer accepts (#201).
- **The borders in the code are done (ADR-0010, all six steps):**
  - every job of the frame is a slot with versions, chosen by one setting of `RenderConfig`;
  - the frame graph orders the passes by what they read and write;
  - the shader of surfaces holds only the chosen versions;
  - a game adds its own features and its own ambient occlusion through the same interface (REQ-RND-029 and REQ-RND-030, both verified).
- **The tools of step 1 exist:**
  - counts of every frame, checked in CI (REQ-RND-013);
  - CPU and GPU times of every pass (REQ-RND-014);
  - benchmarks that can be repeated (REQ-RND-015);
  - the comparison with a path tracer (REQ-RND-019);
  - the rules for a change that restructures (REQ-RND-031).
- **Not measured yet:** what a shipped renderer reaches in our scenes.

## 2. Decisions that only the maintainer can take

| # | Question | State |
|---|---|---|
| 1 | What does "can stand next to shipped renderers" mean in numbers: which scenes, which machine, and by when? | Open. Recommendation: Sponza, on the RTX 2080 Super. Measure first, then set limits. The measurements of other software are not kept in this repository |
| 2 | ~~Does the structure of the code come before new techniques?~~ | Yes (2026-12-05). ADR-0010 is done (#225, #228, #265, #274, #384, #421, #431) |
| 3 | ~~Will the engine be published as open source?~~ | Yes, under the MIT license. Code of NVIDIA (NRD, SHARC) cannot be used |
| 4 | May candidates for indirect light be tried inside the engine, on a branch that is never merged, before limits are accepted? | Open. Recommendation: yes. Pictures without textures and anti-aliasing cannot be judged by eye. ADR-0007 needs the maintainer's word for it. Blocks #201 |
| 5 | ~~Accept the requirements that were built before they were accepted?~~ | 015 and 021 to 024 were accepted on 2026-12-09 (#341). On 2026-12-12 (#471): REQ-RND-020 accepted and verified, REQ-RND-034 verified with its measurement by hand, REQ-RND-016 and REQ-RND-035 accepted |
| 6 | ADR-0009 (rays) is still proposed. ADR-0004 (text) is accepted (#334) | ADR-0009: the measurements on the RTX are done (#184, #364). Accepting its part about rays is open |
| 7 | ~~Old code that is public but unused~~ | Removed (`RenderWorld`, `RenderPlugin` in #374). `UnlitPipeline` stays until the editor draws with the engine's renderer (#321) |

## 3. Open issues

| # | What | Next |
|---|---|---|
| #86 | Tracker of the new renderer | Kept up to date with the steps of the design |
| #201 | Second round of the study on indirect light | Waits for decisions 1 and 4 |
| #268 | Four features for parity with shipped engines: temporal upscaling, light and reflections with rays, virtualised geometry, virtual shadow maps | Parent of #283 and #285. Order: upscaling first |
| #283 | The temporal pass upscales | The study is done (#276, #290). It proposes the algorithm of FSR 3.1. Requirements first |
| #285 | Spatial upscaling, as a baseline for #283 | After #283 |
| #382 | Frames after the first make no GPU objects (REQ-RND-035) | Done, except that `objects-10000` is 4.4% slower on an RTX 2080 Super. Find the cause, or measure on another GPU |
| #462 | Six optional fields of a material are left out of its text in a runtime scene | Open |
| #322 | Draw the pose between two fixed steps of physics (REQ-PHYS-003) | Needs a decision between two ways |
| #373 | What the engine needs for 2D games | A decision record, not started |
| #474 | Tests for the criteria of requirements that no test checks yet | Found by #471 |
| #475 | The GPU tests of text pass without a GPU | Found by #471 |

Closed since the first version of this page: #89 (counts), #90 (times per pass), #91 (benchmarks), #92 (fetching Sponza), #100 (a faster reference scene), #101 (text), #116 (the path tracer), #165 (Wayland), #168 (cloud machines), #181 (compressed textures on the RTX, fixed in #344), #184 (rays on the RTX), #196 (code limits in CI).

## 4. Requirements

### Rendering requirements that are not verified

All other rendering requirements are verified: every criterion has a test.

| Requirement | Status | What is missing |
|---|---|---|
| REQ-RND-013, counts of every frame | Implemented | The comparison with a capture of a GPU debugger is not recorded |
| REQ-RND-014, times of every pass | Implemented | Criterion 6 waits for the viewer of REQ-RND-016 |
| REQ-RND-016, Sponza | Accepted | Fetched and measured. The viewer, one place for sun and sky, and the credits are missing |
| REQ-RND-017, cheaper ambient occlusion | Implemented | 1.4 ms in Sponza, where 1.2 ms is allowed. The limit stays |
| REQ-RND-018, kept shadow maps | Implemented | No test yet checks with the counters that a still frame draws no shadow map |
| REQ-RND-019, comparison with a path tracer | Implemented | Criteria 5 and 9 in part: only light and occlusion are compared, and flicker is not |
| REQ-RND-021, motion of objects in TAA | Implemented | The study of anti-aliasing finds criterion 1 not met |
| REQ-RND-024, clustered lamps | Implemented | 1.1 ms for 1,024 lamps, where 1 ms is allowed |
| REQ-RND-025, compressed textures | Implemented | Criteria 6, 8 and 9 are not met on every machine |
| REQ-RND-026, compressed textures in memory | Implemented | Criteria 1 and 3 are checked by inspection only |
| REQ-RND-027, rays on the GPU | Proposed | Nothing built. Waits for ADR-0009 |
| REQ-RND-031, the same pictures and speed | Implemented | The set of pictures has none without transparent objects |
| REQ-RND-035, a still frame makes nothing | Implemented | Criterion 6: `objects-10000` is 4.4% slower, where 3% is allowed (#382) |
| REQ-RND-028, limits for indirect light | Rejected | Replaced by the second round of the study (#201) |

REQ-RND-029 criterion 8 has three settings without a test (#474).

### All requirements of the engine

After the check of every file against the code (#471), on 2026-12-12:

| Status | Count |
|---|---|
| Verified | 141 |
| Implemented | 23 |
| Accepted | 8 |
| Proposed | 20 |
| Rejected | 1 |

27 verified requirements have a case inside a criterion that no test checks, and 10 others are `Implemented` because a whole criterion has none. Each file names its gap under *Verification*, with #474, where the tests are written.

### Promised in the design or in a decision, without a requirement

Each line needs a requirement with limits before its code begins (ADR-0007). They are grouped by the step of the design.

**Structure**

| Candidate | Source |
|---|---|
| ~~Each part that can be replaced has a border, and the choice is a setting with a default~~ | Done: REQ-RND-029 |
| ~~A game adds a feature without changing the engine~~ | Done: REQ-RND-030 |
| ~~Frame graph: typed resources, and an error when it is built that names the pass~~ | Done: REQ-RND-029, criterion 7. Passes that nobody reads are still not left out by the graph |
| Several views in one frame: split screen, mirrors, the viewport of the editor | `design.md`, "Views" |
| A resize creates textures only, no passes and no pipelines | `design.md`, "Frame graph". Today a resize makes the passes again (a pass is kept for one size) |
| ~~Every public setting has an effect or is removed~~ | REQ-RND-029, criterion 8. Three settings have no test yet (#474) |
| Forward and deferred give the same picture, and both can be chosen | ADR-0006. Both can be chosen (`Surface`) |
| Shaders: each piece of maths exists once, variants come from a key, pipelines are kept | `design.md`, "Shaders". The shader of surfaces has a key (#421). Other functions are still copied (section 5) |
| Shaders and settings reload while the game runs, and an error keeps the old one | `design.md`, "Shaders" |
| A lost surface or device is recovered. A feature that fails is switched off and reported once | `design.md`, "Robustness". A lost surface is recovered since #165 |

**Scale and speed**

| Candidate | Source |
|---|---|
| ~~A still scene creates no GPU objects~~ and uploads only the data of the view | The first half is done (REQ-RND-035, #382). Of the second half: the contents of a buffer that did not change are not sent again (#387) |
| Targets at 2560×1440 and 60 FPS on a mid-range card: 100,000 objects, 10,000 visible within 2 ms of CPU, 1,000 lights. The design says that they "are adjusted after the first measurements", and they were not | `design.md`, "Targets" |
| Culling and draw commands on the GPU, objects hidden behind others are skipped, levels of detail | `design.md`, "Visibility" |
| Loading in the background with a budget of time and memory, and placeholders until an asset is there | `design.md`, "Assets". Loading is in the background with a budget since REQ-ASSET-009 |
| No pause longer than a frame when something new appears; pipelines are compiled in the background | `design.md`, "Targets" |
| Reversed depth, and positions relative to the camera | `design.md`, "Large worlds and stable images" |

**Light and picture**

| Candidate | Source |
|---|---|
| Indirect light at the level of shipped engines | #201 |
| Flicker and trails are measured against a reference, with limits | ADR-0006, "What has to follow" |
| More than four point lights and 24 spot lights cast shadows; their maps are kept | `design.md`, "Light" |
| Objects that move block and reflect indirect light | status, "Wrong result" |
| The motion of transparent objects is known to TAA | status; REQ-RND-021, Notes |
| Temporal upscaling | #283; ADR-0006 |
| Skinned meshes, with their pose of the frame before | `design.md` |
| Physical light units | `design.md`, "Light" |
| Reflection probes; fog with light and shadows in it | `design.md`, step 10 |
| Occlusion of reflected light; a rough diffuse model | ADR-0006, "What was not compared" |
| Area lights, a physical atmosphere, refraction, output for HDR displays. No source was studied for any of them | `design.md`, "How a technique is chosen" |
| Depth of field, motion blur, decals, particles, terrain, vegetation, water | `design.md`, step 11 |
| A game's own code for the slots inside the shader of surfaces (shadows, indirect light) | `features.md`, step 6, "What is not decided here" |

**Platforms and tools**

| Candidate | Source |
|---|---|
| A base level that stays within the limits that WebGPU guarantees, can be forced on desktop, and runs in CI. At most four bind groups; the shader of surfaces uses seven | `design.md`, "Platforms and quality" |
| The picture tests pass in a browser | `design.md`, step 12 |
| ASTC or ETC2 for phones and the web | ADR-0008 |
| Stages B, C and D of the reference scene | `design.md`, "The reference scene" |
| DirectX 12 is measured. AMD and Intel cards are measured | measurement of 2026-12-04; study of cloud machines (#168) |
| Controls in the editor for features and quality | roadmap, "During all steps" |
| A debug view of how full the clusters of lights are | roadmap, step 7 |
| Lights of glTF files are imported | ADR-0001 |

## 5. Code

### The same thing twice

- The default bind group of the sky, once in the pass for solid objects and once in the pass for transparent ones (`create_default_ibl_bind_group`).
- 17 shaders each have their own vertex stage for a triangle that covers the screen.
- Functions copied between shaders:
  - `oct_decode` is in `ssao.wgsl`, `ssr_raymarch.wgsl` and `ssr_resolve.wgsl`, besides `octahedral.wgsl`, which the shader of surfaces and the probes use since #421;
  - `oct_encode` is in `gbuffer.wgsl` and `octahedral.wgsl`;
  - `luminance` is in `tonemapping.wgsl` and `bloom.wgsl`;
  - `linearize_depth` is in `motion_vectors.wgsl` and `shadow_cascades_debug.wgsl`.

### What stands in the way of parts that can be replaced

All done in ADR-0010. What is left:

- `PassResources` has 28 fields. The matrices of the camera, the sky and the light of the view are loose in it, not in the read-only struct of the view. Textures can be found by their handles since #439; the fixed fields of `PassOutputs` can move to that.
- Clusters, fog and the sky are in the shared part of the shader of surfaces, since they are not slots.
- Every slot is "none" by default while lighting is deferred. Whether a game should get more without asking is open.

### Limits of the code

`scripts/code_standards.py` checks every file of the workspace in CI against a baseline (`scripts/code_standards_baseline.json`), so the numbers can only fall: 34 files over 500 lines, 71 functions over 50 lines, 61 nested deeper than four levels (2026-12-12).

### Small things

- Two `unwrap()` while the BRDF table is read back from the GPU (`brdf_lut.rs`).
- A pass that fails writes a warning in every frame.
- ~~`VIBE_DEBUG_MODE` is read in two places~~: one place, `render/state.rs`.
- ~~FXAA cannot be configured, and `SMAA` silently means FXAA~~: `Smoothing::Fast(FxaaSettings)`, and `SMAA` is gone.

## 6. Documents

Done with #204 and #441: the plans of January are in `devlog/archive/rendering-2026-01/`, and the READMEs that no longer matched the code are corrected.

Still open:

- `docs/rendering/overview.md` does not mention compressed textures.
- The first lines of `crates/vibe-renderer/src/lib.rs` call the renderer a forward one.
- `examples/multi-light-demo/README.md` promises shadows that the example does not switch on.
- Three pages claim to say what the renderer does today: the status page, `docs/rendering/overview.md` and the column "Vibe" of the feature matrix. The status page is the source; the others should point to it.
- The design has a column "Today" for its targets that was never filled from the measurements.
- The known problems on the status page have no issues.
- `devlog/code-health.md` is from January. What replaces it is `scripts/code_standards.py` and its baseline.

## 7. Studies

A technique is chosen by a study before it is built (ADR-0005).

| Topic | State |
|---|---|
| Ambient occlusion | Done, except in motion |
| Compressed textures | Done |
| Casting rays | Done on the M5 and on the RTX 2080 Super (#184, #364) |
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
3. ~~**The borders in the code.**~~ Done: ADR-0010.
4. **The tools.** Counts, times and the comparison with a moving camera exist. Flicker is not measured, so no limit on flicker can be checked yet.
5. **Then the techniques, one study at a time:** temporal upscaling has its study (#283), and indirect light is the furthest from the reference.
