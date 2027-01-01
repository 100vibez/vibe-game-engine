# Lighting the Surfaces

This page belongs to the [Renderer Record](record.md). It covers how the solid objects drawn on the
[Surfaces](record-surfaces.md) page get their light: the full-screen pass of deferred lighting, the
forward pass that draws and lights in one, the clusters of lamps that both read, and the parts they
share: the camera, the surface shader, its bind groups and the live reload of shaders. The BRDF,
materials, light types, light units and the BRDF table are on
[Shading and Materials](record-shading.md). It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`, `docs/`, `devlog/` or `tools/`, which are relative to the repository root.

```mermaid
flowchart TD
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6
  cl["CPU: lamp clusters<br/>16 × 9 × 24, every frame"] --> lists(["lamps, lamp_lists"]):::res
  gb(["G-buffer and depth<br/>from the Surfaces page"]):::res --> def["opaque, Deferred<br/>one full-screen triangle"]
  objs(["object table, depth"]):::res --> fwd["opaque, Forward<br/>draws and lights"]
  lists --> def & fwd
  skybox["skybox"] --> def & fwd
  def & fwd --> hdr(["hdr"]):::res
```

`skybox` is added before `opaque` (`pipeline_builder/scene.rs:326-328`). `Surface::Deferred` or
`Surface::Forward` chooses which `opaque` runs (`pass/opaque_pass.rs:97-103`).

## Deferred lighting

### How it works

With `Surface::Deferred`, `opaque` draws one full-screen triangle (`pass/opaque_pass/deferred.rs:43`,
`:98-125`). Each pixel skips the sky (depth 1), rebuilds its world position from depth
by the way from the camera (`shaders/place_of_depth.wgsl`), decodes both normals, rebuilds the surface and calls the shared `light_of`
(`shaders/surface/deferred.wgsl:26-54`, `shaders/surface/shared.wgsl:542`). Alpha gets the
luminance of the mirrored light, for SSR (`shaders/surface/deferred.wgsl:53`). A missing target
stops the frame with the names of pass and input (`pipeline_builder/scene.rs:376-387`).

### Defaults and settings

The default; see [G-buffer](record-surfaces.md#g-buffer).

### Inputs, outputs and limits

Group 2 holds the four targets as unfilterable textures at bindings 2 to 5 and depth at 6
(`pass/opaque_pass/deferred.rs:127-147`); groups 0, 1, 2, 3, 5 and 6 are bound, 4 is empty
(`pass/opaque_pass/deferred.rs:25-33`, `pass/opaque_pass.rs:304-315`). Output: `hdr`,
Rgba16Float, loaded, no depth attachment.

### Requirements and decisions

ADR-0006, choice 4: "A second one computes the light for the whole screen"
(`docs/decisions/ADR-0006-light-and-frame.md:48`); its condition of a desktop measurement (`:100`)
was met on an RTX 2080 Super (`:105`). ADR-0010 and REQ-RND-029 (each job has a slot).

### Tests and measured costs

`deferred_lighting_makes_only_its_own_pipeline`: one pipeline, against four for forward; needs a
GPU (`pass/opaque_pass/tests.rs:35`).

| Machine | Scene | `opaque` deferred | `opaque` forward | Source |
|---|---|---|---|---|
| RTX 2080 Super, `68e11d2` | `objects-10000` / `lights-1024` | 0.76 / 0.93 ms | 2.50 / 1.23 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:94` |
| RTX 2080 Super, `26b978d` | Sponza | 3.09 ms (runs 3.09, 1.19, 3.31) | 2.07 ms | same, `:160`, `:171` |
| Apple M5, `3d02491` | Sponza | 3.46 ms | 6.46 ms | same, `:150`, `:160` |
| Apple M5, still camera, 1920×1080 | Sponza | 3.1 ms; frame 10.8 ms | 6.7 ms; frame 14.0 ms | `docs/decisions/ADR-0006-light-and-frame.md:50-53` |

On the RTX, whole frames are 0.5 to 2.3 % faster with deferred in four scenes and 10.6 % in Sponza
(same README, `:9`); the spread of the deferred Sponza runs leaves the pass order "not sure" (`:171`).

### Known limits

One shading model. Glass and transparent objects are lit forward. A visibility buffer is not
compared (`devlog/roadmap/rendering-backlog.md:223`).

### Research

- **Technique and its age.** That of the [G-buffer](record-surfaces.md#g-buffer), 1988 and 1990.
- **State of the art.** A 2024 mobile renderer chose deferred because it "minimizes geometry based
  fluctuation" [Aaltonen 2024](record-sources.md#aaltonen2024). An Apple sample does both phases
  in one pass, while Macs with immediate-mode GPUs need "at least two render passes"
  [Apple 2026t](record-sources.md#apple2026t). A 2016 hybrid lit opaque objects forward and wrote
  a thin G-buffer for later passes [Sousa and Geffroy 2016](record-sources-m-z.md#sousa2016).
- **Gap to 2027–2030.** The surface goes through memory every frame, which tile memory could avoid
  where the API allows it (inference).
- **Directions.** Those of the [G-buffer](record-surfaces.md#g-buffer) and of the
  [architecture page](record-architecture.md#visibility-buffer-and-deferred-texturing). The
  maintainer decides.

## Forward lighting

### How it works

With `Surface::Forward`, `opaque` draws the opaque list without writing depth, then the masked
list writing it, since the pre-pass leaves masked objects out (`pass/opaque_pass.rs:97-103`,
`:150-155`, `:357-362`). Fragments run `fs_solid` of the same surface shader with replace blending
(`pbr/forward.rs:64-243`, `shaders/surface/forward.wgsl:166-168`).

### Defaults and settings

`RenderConfig::surface = Surface::Forward`; never a default (`pipeline_config.rs:238`).

### Inputs, outputs and limits

`hdr` is loaded; alpha holds the mirrored luminance (`shaders/surface/forward.wgsl:168`). Depth is
loaded and compared `LessEqual` (`pbr/forward.rs:129`). Groups 0, 1, 3, 5, 6 are bound once, the
objects at 2 and the material at 4 (`pass/opaque_pass.rs:351-362`). With every feature on, the
pass binds the 16 sampled textures the device allows (`docs/requirements/rendering/REQ-RND-087.md:77`).

### Requirements and decisions

ADR-0006: "`PipelineTemplate::ForwardPlus` still works"
(`docs/decisions/ADR-0006-light-and-frame.md:57`). ADR-0010, REQ-RND-029.

### Tests and measured costs

`test_hdr_format`, `test_opaque_pass_name` (`pass/opaque_pass/tests.rs:5`, `:10`); times in the
table of [Deferred lighting](#deferred-lighting).

### Known limits

Each triangle that passes the depth test is shaded again (`docs/rendering/design.md:249`).
`pass/opaque_pass.rs:14-23` says the pass runs before the skybox, which is added first;
`pbr/forward.rs:316-320` says the IBL layout is not in the default pipeline, where it is group 5.

### Research

- **Technique and its age.** Tiled forward shading [Olsson and Assarsson 2011](record-sources-m-z.md#olsson2011);
  Forward+, light lists per tile in compute after a pre-pass [Harada et al. 2012](record-sources-e-l.md#harada2012);
  clustered forward [Olsson et al. 2012](record-sources-m-z.md#olsson2012).
- **State of the art.** A 2024 mobile renderer left forward for deferred over quad overdraw and
  pre-pass cost [Aaltonen 2024](record-sources.md#aaltonen2024); a 2016 design lit forward from
  clusters and wrote a thin G-buffer [Sousa and Geffroy 2016](record-sources-m-z.md#sousa2016).
- **Gap to 2027–2030.** Forward was slower in Sponza on both machines
  (`docs/decisions/ADR-0006-light-and-frame.md:50-53`;
  `devlog/measurements/2026-12-rtx-2080-super/README.md:9`); it is the alternative.
- **Directions.**
  1. Keep it as the alternative; measure per class of scene before changing a default on
     tile-based GPUs (inference).
  2. Forward that also writes a thin G-buffer for screen passes. Risk: a third way to keep equal.

  The maintainer decides.

## Light culling (clusters)

### How it works

On the CPU, every frame, during extraction (`crates/vibe-engine/src/render/extraction/buffers.rs:174-178`).
Each lamp is a ball in view space (`light_clusters.rs:49-56`). The view has 16 columns, 9 rows
and 24 slices (`light_clusters.rs:14-20`): slice 0 from the near plane to 0.5 m, slices 1 to 23
logarithmic from 0.5 m to the farthest lamp reach (`light_clusters.rs:63-72`, `:112-119`). In each
slice the cut ball's widest circle is projected to a range of tiles (`light_clusters.rs:123-164`).
An orthographic camera counts slices from the nearest lamp (`light_clusters.rs:95-108`). The list
gives each block an offset and a count, then lamp numbers, with no maximum per block
(`light_clusters.rs:167-185`). The shader finds its block in `lamps_near` and sums in
`calculate_lamps` (`shaders/surface/shared.wgsl:443-461`, `:464-494`); `ALL_LAMPS` lets probe
capture read every lamp (`:440`).

### Defaults and settings

None; the grid is fixed and must match the shader (`light_clusters.rs:13`,
`shaders/surface/shared.wgsl:16-18`).

### Inputs, outputs and limits

Group 1: lamps at binding 1, lists at 2, both storage (`pbr/bindings.rs:33-58`). The lists start
with 1 MiB, "64 lamps in each of their 3,456 blocks", grow when outgrown and are written only when
changed (`crates/vibe-engine/src/render/extraction/buffers.rs:38-45`, `:120-123`, `:262-275`).

### Requirements and decisions

REQ-RND-024 (a thousand lamps) and REQ-RND-058 (orthographic camera from any distance), verified.
ADR-0006: clusters on the CPU (`docs/decisions/ADR-0006-light-and-frame.md:113`). The design wants
a compute step (`docs/rendering/design.md:229`); a view of cluster fill is in the backlog
(`devlog/roadmap/rendering-backlog.md:163`).

### Tests and measured costs

`light_clusters.rs:246`, `:278`, `:300`, `:316` (among them
`a_lamp_without_a_limit_reaches_everything`); `pbr/surface_shader.rs:359` (lamps are read only
through the lists). Apple M5, Metal, deferred, 1920×1080, 20 December 2026: 1,024 unshadowed point
lights of 20 cd and range 3.375 m, each reaching six objects, added to `objects(2_500)`, raised the
frame time by 0.736 ms (median of six path means), clustering and shading together, against a
limit of 1.0 ms
(`devlog/measurements/2026-12-m5-lamps/README.md:1`, `:5`, `:9`, `:49-50`). An earlier 1.1 ms is
not comparable (`:10-13`). Spot lights, forward lighting and other GPUs are unmeasured (`:68`).

### Known limits

CPU work grows with the lamps, every frame. A lamp without a limit fills every cluster. The target
is a thousand unshadowed lamps.

### Research

- **Technique and its age.** Tiled shading buckets lights into screen tiles
  [Olsson and Assarsson 2011](record-sources-m-z.md#olsson2011). Clusters split depth exponentially "such
  that the clusters become as cubical as possible"; a frame with about 2,400 lights took 17 ms
  against 26 ms with tiled shading (Fig. 1) on a GTX 480 (§5), and "the crossover point ... is at
  most around 2k lights"
  [Olsson et al. 2012](record-sources-m-z.md#olsson2012). A 2016 design clustered on the CPU, "1 job per
  depth slice", logarithmic, "16 x 8 x 24" [Sousa and Geffroy 2016](record-sources-m-z.md#sousa2016).
  Both are cited in `light_clusters.rs:4-5`; the engine follows the 2016 design closely (inference).
- **State of the art.**
  - A GPU froxel grid in two passes, skipping hidden cells with the pyramid, cut the time to build
    the grid in the authors' demo "from over 0.6ms to under 0.2ms"
    [Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025) (p.53).
  - Tiled lists scale "only linearly with light count per tile". A 2025 method picks lights per
    tile by reservoir sampling in pixel shaders. On an Adreno 830 at 2256×1080, in a test scene lit
    by the sun, its direct lighting with one sample per pixel took 0.51 ms, 0.35 ms more than
    sun-only lighting (p.56); its big-tile sampling took 0.02 ms in a scene with 500 lights (p.58);
    denoising with TAA is work in progress (p.44)
    [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025).
  - With ray tracing, 941 area lights on screen, all casting shadows, took 5.51 ms for all direct
    shadowing and shading on PS5 at 1080p with one sample per pixel
    [Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025) (p.66). Resampling for "millions of
    dynamic light sources" is from [Bitterli et al. 2020](record-sources.md#bitterli2020).
    Stochastic light ranges make the cost "sublinear" [Tokuyoshi and Harada 2016](record-sources-m-z.md#tokuyoshi2016).
- **Gap to 2027–2030.** 2025 work counts shadowed and area lights at a fixed cost per pixel; the
  engine targets unshadowed lamps and rebuilds the grid on the CPU (inference).
- **Directions.**
  1. Clusters in compute: counts, a prefix sum, packed lists, hidden cells skipped with the
     pyramid. Core WebGPU; subgroups optional. Risks: GPU time instead of CPU time; a cap per
     cluster may be needed.
  2. Keep the CPU, rebuild only what changes, and bound unlimited lamps with stochastic ranges.
     Baseline: 0.736 ms for 1,024 lamps on the M5.
  3. Stochastic tile-based selection on the G-buffer and lamp shadows
     [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025). Needs a deferred shadow pass and a
     denoiser. Risks: noise, ghosting.
  4. Ray-traced stochastic direct light. Ray queries are native only in wgpu and absent from
     WebGPU [wgpu crates 2026](record-sources-m-z.md#wgpu-crate-sources-2026), [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026).
     Risk: no web path, high fixed cost.

  The maintainer decides.

## Supporting parts

- **Camera.** Right-handed projection, depth 0 to 1; fov 60°, near 0.1, far 1000 by default
  (`camera.rs:133-138`, `:228-245`). The camera uniform has 288 bytes
  (`pbr/uniforms.rs:15-42`, which calls `w` padding). `camera_position.w` carries the texture LOD bias: the engine writes it while
  frames are mixed (`crates/vibe-engine/src/render/extraction/buffers.rs:168-172`), it is 0 today
  (`crates/vibe-engine/src/render/extraction.rs:207-212`), and `shaders/gbuffer.wgsl:114-118`
  samples with it. Exposure defaults to EV100 15 (`camera.rs:142-184`).
  REQ-RND-001, -039, -042, -058 verified; ADR-0135 (orthographic cameras).
- **Surface shader.** Nine choices and three entries, Forward, Deferred and Text
  (`pbr/surface_shader.rs:25-57`). `source()` joins `shared.wgsl`, fog and octahedral code, one file
  per choice, forward-only texture mapping and curvature, then the entry
  (`pbr/surface_shader.rs:63-159`). A test validates every key with every entry
  (`pbr/surface_shader.rs:369`).
- **Bind groups.** 0 camera; 1 lighting, lamps, lamp lists; 2 objects (forward) or G-buffer
  (deferred); 3 contact and sun shadows; 4 material, five textures with a sampler each; 5 IBL;
  6 fog, occlusion, lamp shadows, probes, air, reflection probes, volumes (`pbr/bindings.rs:17-172`,
  `pbr/surface_shader.rs:163-217`). The roadmap wants at most four (`devlog/roadmap/render-engine.md:62`);
  bindless is on the [architecture page](record-architecture.md#bindless-resources).
- **Kept bind groups.** Kept by layout and bound objects, dropped when a run no longer asks for them
  (`pass/kept_bind_groups.rs:1-128`); REQ-RND-035.
- **Live reload.** A debug build started with `VIBE_SHADER_SOURCES` reads shaders from the sources,
  remakes the passes whose files changed and keeps the last good text on an error
  (`shader_files.rs:1-14`, `:33`); REQ-RND-074 (implemented), ADR-0121.
- **Object depth.** A program can ask for the depth of a picture outside the frame graph
  (`object_depth.rs:20`, `:108-136`); ADR-0020, REQ-RND-037.
- **Stale documents.** `material.rs:355-358` keeps a 192-byte `ModelUniform` beside the 272-byte
  row in use. `docs/rendering/features.md:158` names `pbr_forward.wgsl`, now composed from
  `shaders/surface/`.
