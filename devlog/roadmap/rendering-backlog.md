# Rendering Backlog

Everything about rendering that is open, in one place. It was first written on 2026-12-05 (issue #204), rewritten on 2026-12-12 (#471), after each requirement was checked against the code, and brought up to date on 2026-12-16 (#933), against `develop` and the issues. On 2026-12-25 only the lines that named issues closed on that day were changed (#1107).

This page is a list, not a plan. It exists so that nothing is forgotten while the design and the plan are made. Nothing here is in an agreed order, and an entry is not a commitment. When the plan exists, each entry becomes an issue, a requirement or a line that is struck out, and this page is removed. A line without an issue has none on purpose: the issues of a step are written shortly before it starts.

| For | See |
|---|---|
| What the renderer does today | [status/rendering.md](../status/rendering.md) |
| The design it should grow into | [docs/rendering/design.md](../../docs/rendering/design.md) |
| The steps of the design and their state | [render-engine.md](render-engine.md) |
| Every requirement and its status | `scripts/docs.sh`, which generates `docs/requirements/catalog.md` |

## 1. Where we stand

- **What the renderer draws:** Sponza with deferred lighting, kept shadows of the sun, ambient occlusion, reflections on the screen, TAA, automatic and local exposure, clustered lamps, compressed textures and indirect light from probes. Light has physical units, and the sky without a picture is lit by its sun, with aerial perspective and fog lit by the sun and the sky. Reflection probes and volumes of probes light rooms. Orthographic cameras, sprites and tile maps make 2D games (ADR-0014). Each has a picture test, and light and occlusion are compared with a path tracer.
- **Its weakest part is indirect light:** 16% away from the reference in Sponza. Two rounds of a study on better indirect light gave no candidate that the maintainer accepts ([study](../research/study-rays-and-indirect-light.md), section 9). The study is not continued (2026-12-25); the faults of the indirect light that is built are repaired under #1353.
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
| 1 | What does "can stand next to shipped renderers" mean in numbers: which scenes, which machine, and by when? | Open. Recommendation: Sponza, on the RTX 2080 Super. Measure first, then set limits. The measurements of other software are not kept in this repository. #931 does it for the levels of the demo, on the M5 and the RTX machine |
| 2 | ~~Does the structure of the code come before new techniques?~~ | Yes (2026-12-05). ADR-0010 is done (#225, #228, #265, #274, #384, #421, #431) |
| 3 | ~~Will the engine be published as open source?~~ | Yes, under the MIT license. Code of NVIDIA (NRD, SHARC) cannot be used |
| 4 | May candidates for indirect light be tried inside the engine, on a branch that is never merged, before limits are accepted? | Open. Recommendation: yes. Pictures without textures and anti-aliasing cannot be judged by eye. ADR-0007 needs the maintainer's word for it. It blocked the second round of the study (#201, closed on 2026-12-25) and is asked again when limits or a new technique for indirect light are taken up |
| 5 | ~~Accept the requirements that were built before they were accepted?~~ | 015 and 021 to 024 were accepted on 2026-12-09 (#341). On 2026-12-12 (#471): REQ-RND-020 accepted and verified, REQ-RND-034 verified with its measurement by hand, REQ-RND-016 and REQ-RND-035 accepted |
| 6 | ADR-0009 (rays) is still proposed. ADR-0004 (text) is accepted (#334) | ADR-0009: the measurements on the RTX are done (#184, #364). Accepting its part about rays is open |
| 7 | Old code that is public but unused | `RenderWorld` and `RenderPlugin` were removed in #374. The editor draws with the engine's renderer since #321, and only `examples/physics-demo` still uses `UnlitPipeline`. No issue removes it yet |

## 3. Open issues

The open issues of the renderer on 2026-12-16, checked with `gh`. The issues closed on 2026-12-25 are struck out, with where their content lives now. The work in progress is tracked in #1353 (the light of the moving picture is stable) and then #1329 (the finish of the picture); the steps are in [render-engine.md](render-engine.md).

| # | What | Next |
|---|---|---|
| ~~#86~~ | Tracker of the new renderer | Closed on 2026-12-25: [render-engine.md](render-engine.md) says the same and is kept current |
| ~~#201~~ | Second round of the study on indirect light | Closed on 2026-12-25, not continued. The topic stays open in sections 4 and 7; an issue is opened when limits or a new technique are taken up |
| ~~#268~~ | Four features for parity with shipped engines: temporal upscaling, light and reflections with rays, virtualised geometry, virtual shadow maps | Closed on 2026-12-25: a parent with no work of its own. Upscaling is #283. The other three have no issue yet; the record of the renderer describes them ([architecture](../../docs/rendering/record-architecture.md), [shadows](../../docs/rendering/record-shadows.md)) |
| #283 | The temporal pass upscales | The study is done (#276, #290). It proposes the algorithm of FSR 3.1. Backlog, not claimed: built in one pull request after the repairs of temporal smoothing (#1328), and judged with `vibe-benchmark stability` |
| ~~#285~~ | Spatial upscaling, as a baseline for #283 | Closed on 2026-12-25 into #283, which compares the two once (ADR-0005) |
| #483 | REQ-RND-016, Sponza | The maintainer accepts the differences of criterion 5, and a person uses the keys of the viewer |
| ~~#705~~ | Unlit and Wireframe views for the editor | Done: ADR-0146, REQ-RND-082, REQ-RND-083 |
| ~~#762~~ | Light and shadows in the fog | Done: ADR-0174, REQ-RND-094 |
| ~~#764~~ | The bounced light of a lamp that moves | Measured. Closed on 2026-12-25 into #1353: #1322, #1324, #1325 and #1330 |
| ~~#765~~ | Hide the repeats of a texture on large surfaces | Done: ADR-0192, REQ-RND-085. What it leaves open is #1528 |
| #770 | The air of aerial perspective is shadowed | The volume of ADR-0174 holds the fog only |
| #818 | Decals | Backlog |
| #861 | Play in the Viewport: shared textures with DirectX 12 and Vulkan | Vulkan on Linux is built (#1251, ADR-0169). DirectX 12 waits for a Windows machine (#1373) |
| ~~#863~~ | Sometimes 22 to 35 s to the first picture | Closed on 2026-12-25: not seen again in 14 launches on 2026-12-21 |
| ~~#905~~ | The study of highlights of normal maps, from the start | Closed on 2026-12-25: the study is not repeated. REQ-RND-057 still misses limits A to D |
| #931 | Time per frame of each level of the demo, with limits from shipped engines | A written plan before any run |

Closed since the first version of this page: #89 (counts), #90 (times per pass), #91 (benchmarks), #92 (fetching Sponza), #100 (a faster reference scene), #101 (text), #116 (the path tracer), #165 (Wayland), #168 (cloud machines), #181 (compressed textures on the RTX, fixed in #344), #184 (rays on the RTX), #196 (code limits in CI). The bugs and gaps that the tests of #474 found (#488 to #498) are closed.

Closed since 2026-12-12, among others:

- 2D (ADR-0014, tracker #803): #624 to #632, #638, #654 to #657, #706, #788, #791, #799, #801, #849, #880, #898.
- Light and sky: #658 (physical units), #741 (exposure), #746, #769 and #756 (sky, ground and aerial perspective), #967 and #999 (local exposure), #969 (bloom), #995 (lit fog), #872 (the sun's shadows from far away).
- Probes: #763 (reflection probes), #832, #838, #843, #892, #893 and #1004 (volumes of probes).
- Materials and models: #557, #593, #627, #759, #819.
- Tools: #774 (pipelines compiled when used), #926 (shaders read from the sources).

## 4. Requirements

### Rendering requirements that are not verified

All other rendering requirements are verified: every criterion has a test.

| Requirement | Status | What is missing |
|---|---|---|
| REQ-RND-013, counts of every frame | Implemented | The comparison with a capture of a GPU debugger is not recorded |
| REQ-RND-016, Sponza | Implemented | Criterion 5 in part: the metal doors are too dark, and the maintainer has not accepted the other differences. Nobody has used the keys of the viewer by hand yet |
| REQ-RND-017, cheaper ambient occlusion | Implemented | 1.4 ms in Sponza, where 1.2 ms is allowed. The limit stays |
| REQ-RND-019, comparison with a path tracer | Implemented | Criteria 5 and 9 in part: only light and occlusion are compared, and flicker is not |
| REQ-RND-025, compressed textures | Implemented | Criteria 6, 8 and 9 are not met on every machine |
| REQ-RND-027, rays on the GPU | Accepted | Checked hardware and compute foundation, raster snapshot and optional sized-lamp shadows (ADR-0170, #1260). Full-scene accuracy/timing and base probe migration remain |
| REQ-RND-047 to 049, light units, a sky lit by its sun, a picture of the sky set by its illuminance | Implemented | Each criterion names a test or a review. The status was not moved to `Verified` |
| REQ-RND-057, highlights of normal maps | Implemented | Limits A to D of the study are missed with the way that was built (ADR-0098). The study is not repeated (maintainer, 2026-12-25); the question is opened again if `vibe-benchmark stability` shows highlights that flicker in a film |
| REQ-RND-059, the glow of a model file | Implemented | Criterion 6 was inspected again with the original glass under REQ-RND-081 (#820) |
| REQ-RND-060 to 062, reflection probes | Implemented | Each criterion names a test, a review or a measurement by hand. The status was not moved to `Verified` |
| REQ-RND-073, volumes of probes | Implemented | Criterion 9 is measured by hand. The status was not moved to `Verified` |
| REQ-RND-074, shaders read from the sources | Implemented | Criterion 4 is checked by inspection. The status was not moved to `Verified` |
| REQ-RND-028, limits for indirect light | Rejected | New limits were to come with the second round of the study, which is not continued (2026-12-25). No limits for indirect light are set |

### All requirements of the engine

`python3 scripts/requirements_index.py --check` prints how many requirements have each status. The numbers are not written here, because every pull request that verifies a requirement would change them.

Every file was checked against the code on 2026-12-12 (#471). The tests that the check found missing were written in #474. They found bugs, and some gaps needed a change of the code or a feature before they could be tested. Each had its own issue (#488 to #498); all are closed. Each requirement names what is still open under *Verification*.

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
| ~~Every public setting has an effect or is removed~~ | Done: REQ-RND-029, criterion 8 (#474) |
| Forward and deferred give the same picture, and both can be chosen | ADR-0006. Both can be chosen (`Surface`) |
| Shaders: each piece of maths exists once, variants come from a key, pipelines are kept | `design.md`, "Shaders". The shader of surfaces has a key (#421). Other functions are still copied (section 5) |
| ~~Shaders and settings reload while the game runs, and an error keeps the old one~~ | Done for shaders in a build for development: REQ-RND-074. A changed setting gives the picture of a fresh start (`settings::*`) |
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
| Indirect light at the level of shipped engines | The [study](../research/study-rays-and-indirect-light.md), section 9. No issue until it is taken up |
| Flicker and trails are measured against a reference, with limits | ADR-0006, "What has to follow" |
| More than four point lights and 24 spot lights cast shadows; their maps are kept | `design.md`, "Light" |
| Objects that move block and reflect indirect light | status, "Wrong result" |
| The motion of transparent objects is known to TAA | status; REQ-RND-021, Notes |
| Temporal upscaling | #283; ADR-0006 |
| Skinned meshes, with their pose of the frame before | `design.md` |
| ~~Physical light units~~ | Done: REQ-RND-047 |
| ~~Reflection probes~~; fog with light and shadows in it | Reflection probes: REQ-RND-060 to 062. Fog lit by the sun and the sky: REQ-RND-077. Lamps and shadows in the fog: REQ-RND-094. Shadows in the air of the sky: #770 |
| Occlusion of reflected light; a rough diffuse model | ADR-0006, "What was not compared" |
| Area lights, refraction, output for HDR displays. No source was studied for any of them. The physical atmosphere is done: REQ-RND-048, 054 to 056 | `design.md`, "How a technique is chosen" |
| ~~Depth of field~~ (REQ-RND-099); motion blur, decals (#818), particles, terrain, vegetation, water | `design.md`, step 11 |
| Lights in 2D, decided in ADR-0078. No issue yet | #800 |
| A game's own code for the slots inside the shader of surfaces (shadows, indirect light) | `features.md`, step 6, "What is not decided here" |

**Platforms and tools**

| Candidate | Source |
|---|---|
| A base level that stays within the limits that WebGPU guarantees, can be forced on desktop, and runs in CI. At most four bind groups; the shader of surfaces uses seven | `design.md`, "Platforms and quality" |
| The picture tests pass in a browser | `design.md`, step 12 |
| ASTC or ETC2 for phones and the web | ADR-0008 |
| Stages B, C and D of the reference scene | `design.md`, "The reference scene" |
| DirectX 12 is measured. AMD and Intel cards are measured | measurement of 2026-12-04; study of cloud machines (#168) |
| ~~Controls in the editor for features and quality~~ | Done: Project Settings (ADR-0045) and REQ-RND-052 |
| A debug view of how full the clusters of lights are | roadmap, step 7 |
| Lights of glTF files are imported | ADR-0001; REQ-RND-059, Notes |

## 5. Code

### The same thing twice

- The default bind group of the sky, once in the pass for solid objects and once in the pass for transparent ones (`create_default_ibl_bind_group`).
- 16 shaders each have their own vertex stage for a triangle that covers the screen.
- Functions copied between shaders:
  - `oct_decode` is in `ssao.wgsl`, `ssr_raymarch.wgsl` and `ssr_resolve.wgsl`, besides `octahedral.wgsl`, which the shader of surfaces and the probes use since #421;
  - `oct_encode` is in `gbuffer.wgsl` and `octahedral.wgsl`;
  - `luminance` is in `tonemapping.wgsl` and `bloom.wgsl`.

### What stands in the way of parts that can be replaced

All done in ADR-0010. What is left:

- `PassResources` has 35 fields. The matrices of the camera, the sky and the light of the view are loose in it, not in the read-only struct of the view. Textures can be found by their handles since #439; the fixed fields of `PassOutputs` can move to that.
- Clusters, fog and the sky are in the shared part of the shader of surfaces, since they are not slots.
- Every slot is "none" by default while lighting is deferred. Whether a game should get more without asking is open.

### Limits of the code

`scripts/code_standards.py` checks every file of the workspace in CI against a baseline (`scripts/code_standards_baseline.json`), so the numbers can only fall: 30 files over 500 lines, 59 functions over 50 lines, 50 nested deeper than four levels, and three `unwrap()` in two files (2026-12-16).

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
- The column "Today" of the design's targets is from the assessment of 2026-12-03. It still says that loading is on the main thread, which REQ-ASSET-009 changed.
- Some known problems on the status page have no issue. The page says which have one.
- `devlog/code-health.md` is from January. What replaces it is `scripts/code_standards.py` and its baseline.

## 7. Studies

A technique is chosen by a study before it is built (ADR-0005).

| Topic | State |
|---|---|
| Ambient occlusion | Done, except in motion |
| Compressed textures | Done |
| Casting rays | Done on the M5 and on the RTX 2080 Super (#184, #364) |
| Indirect light and its noise | Two rounds, no accepted candidate; the second is not continued (2026-12-25). Not tried yet: a cache of light in the world, as Wright 2022 and SHARC have; the real ReBLUR in place of our imitation of it; candidates inside the engine with textures |
| Shadows of the sun | Built before its study. ADR-0117 changed the cascades of a camera far from the scene |
| Temporal anti-aliasing and motion | Built before its study, and studied since: [anti-aliasing](../research/study-anti-aliasing.md) (#290) and [temporal upscaling](../research/study-temporal-upscaling.md) (#275, a proposal). Flicker is not measured against a reference |
| Shading, light units and exposure | Partly: the energy of rough surfaces (ADR-0006), light units and the exposure of the camera (ADR-0040), local exposure (ADR-0125). Shading models are not compared |
| Geometry and shading architecture | Deferred is measured on two machines. A visibility buffer is not compared |
| Reflections and many lights with rays | Not started |
| Highlights of normal maps | Compared in two rounds and built (ADR-0098). Limits A to D are missed. The study is not repeated (maintainer, 2026-12-25) |
| Lights in 2D | Done (#800, ADR-0078). Not built, and no issue yet |
| Atmosphere | The sky, its ground and aerial perspective were chosen from published sources in ADR-0040, ADR-0072 and ADR-0074. Shadows in the air of the sky are open (#770) |
| Area lights, refraction, HDR displays | Not started, no sources read |

## 8. Questions for the design and the plan

Not answers. These are what the plan has to settle, in the order in which they depend on each other.

1. **The goal in one sentence, with a date.** A renderer for which game, on which machines, compared with what? Everything else is cut to fit it.
2. **The measure.** What a shipped renderer reaches in our scenes on the RTX machine, with the numbers that catch what the eye sees. Without it, limits are guesses, as the first round of the study showed.
3. ~~**The borders in the code.**~~ Done: ADR-0010.
4. **The tools.** Counts, times and the comparison with a moving camera exist. Flicker is not measured, so no limit on flicker can be checked yet.
5. **Then the techniques, one study at a time:** temporal upscaling has its study (#283), and indirect light is the furthest from the reference.

For the demo, #931 measures each level against limits taken from shipped engines on the same machines. It may answer question 2 for those scenes.
