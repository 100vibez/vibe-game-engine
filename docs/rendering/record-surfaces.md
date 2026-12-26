# Surfaces

This page belongs to the [Renderer Record](record.md). It covers how solid objects reach the
picture up to their light: the lists of visible objects and their draws, the depth pre-pass and the
G-buffer, motion vectors and the depth pyramid. Deferred and forward lighting, the clusters of lamps
and the parts they share are on [Lighting the Surfaces](record-surface-light.md); the BRDF,
materials, light types, light units and the BRDF table are on
[Shading and Materials](record-shading.md). It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`, `docs/`, `devlog/` or `tools/`, which are relative to the repository root.

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6
  cpu["CPU, before the graph<br/>object table, frustum lists, lamp clusters"] --> q{"a feature reads normals?"}
  q -->|no| pre["depth_prepass<br/>opaque list, depth only"]
  q -->|yes| gb["gbuffer<br/>opaque and masked lists"]
  pre & gb --> depth(["depth"]):::res
  gb --> nr(["normals, roughness"]):::res
  gb -->|Deferred| be(["base_color, emissive"]):::res
  depth --> mv["motion_vectors"]:::optional --> mvt(["motion_vectors"]):::res
  depth --> hiz["hiz_generate"]:::optional --> pyr(["hiz_pyramid"]):::res
  skybox["skybox"] --> opaque["opaque<br/>Deferred: full-screen light<br/>Forward: draw and light"]
  nr & be & depth --> opaque --> hdr(["hdr"]):::res
```

The surface feature adds `gbuffer` when a later feature reads normals, else `depth_prepass`
(`pipeline_builder/scene.rs:173-217`). `motion_vectors` and then `hiz_generate` run only when a
feature reads them (`pipeline_builder/compute.rs:32-92`); dashed boxes are such passes. `skybox`
is added before `opaque` (`pipeline_builder/scene.rs:326-328`). From the code (inference; tests
of the order are on the [frame page](record-frame.md#passes-in-frame-order)):

| Configuration | Surface passes |
|---|---|
| `RenderConfig::default()`, Deferred | `gbuffer` (four targets), `skybox`, `opaque` |
| The default with `surface = Forward` | `depth_prepass`, `skybox`, `opaque` |
| New project: Deferred, SSAO, SSR, contact shadows, TAA (`render_choices.rs:150-163`) | `gbuffer`, `motion_vectors`, `hiz_generate`, `skybox`, `opaque` |

## Culling and draw submission

### How it works

One storage buffer holds a 272-byte `ModelUniformPbr` row for each draw object, a second the
numbers of the visible rows; shaders read `objects[visible_rows[instance_index]]`
(`objects.rs:1-9`, `:147-173`; `pbr/uniforms.rs:107`). Only changed rows are uploaded
(`objects.rs:288-295`). A mesh is split into chunks of at most 16,384 triangles by a median split
along the longest axis, each a draw object with its own bounds (`mesh.rs:374-413`;
`crates/vibe-engine/src/render/state/scene_objects.rs:270-282`).

For each list, every row's bounding sphere is tested against six planes from the view-projection
matrix (`objects.rs:385-406`, `culling/frustum.rs:331`); the AABB test (`culling/frustum.rs:354`)
is not used for objects. The same test serves object depth, object motion, lamp shadows, probe
capture and cascades (`object_depth.rs:108-111`, `pass/motion_vectors_pass.rs:425-430`,
`pass/local_shadow_pass.rs:128-131`, `reflection_probes/capture.rs:155-159`,
`csm/cascade.rs:155-158`). Each camera gets `opaque`, `masked` and `transparent` lists
(`objects.rs:132-137`): an alpha cutoff makes a material masked, base-colour alpha below 1
transparent (`crates/vibe-engine/src/render/state/scene_objects.rs:58-66`). Opaque and masked
batches go near to far by distance minus radius, transparent rows far to near
(`objects.rs:333-383`).

A batch shares vertex and index buffer, index range, material bind group, kind and sidedness,
compared by pointer (`objects.rs:74-94`), and is one `draw_indexed` over a range of instances
(`objects/draw.rs:72`). There are no indirect or multi-draw calls and no bindless textures; each
material has its own bind group (`pbr/bindings.rs:73-109`).

### Defaults and settings

None. A frame reserves `3 + 2 × MAX_CASCADES + MAX_LOCAL_SHADOW_LAYERS` lists
(`crates/vibe-engine/src/render/state.rs:454-455`): 35 (inference, by arithmetic from
`csm/cascade.rs:12`, `local_shadows.rs:19`).

### Inputs, outputs and limits

A vertex has position f32x3, normal f32x3, uv f32x2 and tangent f32x4 (`vertex.rs:13-55`), 48
bytes, with no skinning and no quantized attribute (inference). Indices are Uint32
(`objects/draw.rs:46`). The objects layout binds the table at 0 and the visible rows at 1
(`objects.rs:486-504`). Lists use the jittered projection
(`crates/vibe-engine/src/render/state.rs:449-461`).

### Requirements and decisions

REQ-RND-035 (a still frame makes no GPU objects), REQ-RND-040 (blended objects in depth order) and
REQ-RND-002 (meshes at their world position), verified. ADR-0035 (a sampler for each texture),
ADR-0154 (thin glass drawn once per colour channel). GPU frustum tests, occlusion culling and
levels of detail are open (`devlog/roadmap/render-engine.md:113-115`); the design wants them
(`docs/rendering/design.md:158-167`).

### Tests and measured costs

Ten frustum tests (`culling/frustum.rs:385-496`); `large_meshes_are_split_into_compact_chunks`
(`mesh.rs:530`); draw and object counts (`crates/vibe-engine/tests/frame_counts.rs:118`, `:308`),
checked in CI by `vibe-benchmark counts --check tools/benchmark/counts.json`. Counts only: 933 draw
calls, and 7,776 for `materials-64`, after #505 (`docs/requirements/rendering/REQ-RND-035.md:37`);
9,555 calls and 204,258,530 triangles in 300 frames of the M5 lamp fixture
(`devlog/measurements/2026-12-m5-lamps/README.md:60`). No measurement of the CPU time of culling.

### Known limits

A long, thin chunk keeps a large sphere (inference). Nothing hidden behind other objects is skipped,
and there are no levels of detail. Equal meshes made separately do not batch, because keys compare
pointers (inference). `pbr/mod.rs:10`, `:21` name "GPU-driven indirect rendering" and a
"Group 7: GPU Scene"; neither exists.

### Research

- **Technique and its age.** The code cites Gribb and Hartmann for the planes and Arvo 1990 for the
  bounds (`culling/frustum.rs:13-16`, `objects/bounds.rs:29-30`); neither was read, and the
  research gives no origin for frustum culling.
- **State of the art.** GPU culling and indirect draws are on the
  [architecture page](record-architecture.md#gpu-driven-rendering). On headsets in 2026,
  GPU-driven drawing without culling cost 18 % on Quest 2 and 3 % on Quest 3, and culling gave
  "+5% net gain" on Quest 3 in a hard scene [da Silva 2026](record-sources.md#dasilva2026).
- **Gap to 2027–2030.** With up to 35 lists per frame, CPU tests per chunk are expected to become
  the bottleneck as scenes grow (inference). Without a CPU measurement, the gap is not known.
- **Directions.**
  1. Two-phase occlusion culling of chunks: draw what was visible last frame, rebuild the pyramid,
     test the rest, draw what was missed [Haar and Aaltonen 2015](record-sources-e-l.md#haar2015).
     Needs indirect draws, and "indirect-first-instance" for a non-zero first instance
     [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Risks: a GPU-written instance list per batch
     and a second draw of the chunks found visible late (inference).
  2. For tile-based GPUs, occlusion tests inside one pass: a small occluder depth and bounding boxes
     whose fragments set a bit, then compacted indirect draws; splitting a pass costs a depth round
     trip of "> 0.5 ms" there [da Silva 2026](record-sources.md#dasilva2026). Risk: conservative
     results at low resolution.
  3. Measure CPU culling first, since no number exists (inference).

  The maintainer decides.

## Depth pre-pass

### How it works

`depth_prepass` draws the opaque list into depth only, with no colour target
(`pass/depth_prepass.rs:90-96`, `:284-285`): clear to 1, compare `Less`, write
(`pass/depth_prepass.rs:105-111`, `:268-276`). One pipeline culls back faces, one is double-sided
(`pass/depth_prepass.rs:93-111`). It runs only when no feature reads normals
(`pipeline_builder/scene.rs:189-191`); SSAO, SSR, deferred lighting and volume light read them
(`pipeline_builder/scene.rs:235`, `:321`, `:426`; `pipeline_builder/volume_light.rs:25`). So it
never runs with `Surface::Deferred`, and with `Forward` SSAO or SSR replace it with a two-target
`gbuffer` (inference).

### Defaults and settings

None of its own. `output.depth_format` defaults to Depth32Float (`pipeline_config.rs:176`).

### Inputs, outputs and limits

Depth at render size, standard (0 near, 1 far), from a right-handed projection with depth 0 to 1
(`camera.rs:228-245`). Group 0 is a four-field prefix of the camera uniform
(`shaders/depth_prepass.wgsl:5-11`), group 1 the objects (`pass/depth_prepass.rs:74`). Masked
objects are left out; in forward lighting the masked pipeline of `opaque` writes their depth
(`pass/opaque_pass.rs:97-103`, `:150-155`).

### Requirements and decisions

None names it. The design calls "Forward with a depth pass" the first version
(`docs/rendering/design.md:249`). Reversed depth is open (`devlog/roadmap/render-engine.md:61`).

### Tests and measured costs

`test_depth_prepass_format`, and `test_depth_prepass_name`, which compares a string with itself
(`pass/depth_prepass.rs:319-328`). No measurement; the RTX scenes read normals, so they ran
`gbuffer` (inference).

### Known limits

The module says SSAO and SSR read its depth (`pass/depth_prepass.rs:8-9`); with either on, the
G-buffer pass runs instead. Masked pixels get no early rejection (inference).

### Research

- **Technique and its age.** No origin paper was found. Forward+ calls the pre-pass "critical to
  minimize the cost of final shading" [Harada et al. 2012](record-sources-e-l.md#harada2012); "Clustered
  forward shading requires a pre-z pass" [Olsson et al. 2012](record-sources-m-z.md#olsson2012).
- **State of the art.** On tile-based mobile GPUs a pre-pass "doesn't help ... much at all" and
  "would double our draw call count and double our triangle count"
  [Aaltonen 2024](record-sources.md#aaltonen2024); such GPUs shade only visible primitives per
  tile [Apple 2026s](record-sources.md#apple2026s). "Just use a floating-point depth buffer with
  reversed-Z". With near 0.1, far 10K and 10K linearly spaced test depths, a standard projection
  into float32 left 45 % of them indistinguishable with a precomposed view-projection matrix and
  77 % with separate matrices; reversed-Z left none [NVIDIA 2026t](record-sources-m-z.md#nvidia2026t). An upscaler
  strongly recommends an inverted, infinite depth buffer [AMD 2026t](record-sources.md#amd2026t).
- **Gap to 2027–2030.** Standard depth with near 0.1 and far 1000 (`camera.rs:133-138`) loses
  precision far away (inference).
- **Directions.**
  1. Reversed-Z Depth32Float; no API prerequisite. Risk: compares, clear values and pyramid
     reductions must change together (inference).
  2. The pre-pass for forward lighting on immediate-mode GPUs, with masked objects, and none on
     Apple and mobile GPUs. Risk: a policy per kind of GPU to test.

  The maintainer decides.

## G-buffer

### How it works

`gbuffer` draws the opaque, then the masked list (`pass/gbuffer_pass.rs:463-470`), into four colour
targets with `Surface::Deferred` and two otherwise (`pass/gbuffer_pass.rs:96-106`). Its fragment
shader samples all five material textures unconditionally with the camera's LOD bias, 0 when frames
are mixed (`shaders/gbuffer.wgsl:112-118`; `crates/vibe-engine/src/render/extraction.rs:212`);
discards below the alpha cutoff (`:126-129`); widens roughness by curvature (`:137`); turns back-face
normals around (`:151`); scales emission by the camera's exposure "so that bright glows fit"
(`:153-154`); and staggers the sRGB rounding of ground detail (`:169-175`, ADR-0155).

| Target | Format | Bytes | Channels | Clear | Made when |
|---|---|---|---|---|---|
| `normals` | Rgba16Float | 8 | xy: mapped normal; zw: flat normal; octahedral, view space | 0 | a feature reads normals |
| `roughness` | Rgba8Unorm | 4 | r: roughness; gba: F0 = mix(0.04, base colour, metallic) | r = 0.5, "Roughness of the sky" | a feature reads normals |
| `base_color` | Rgba8UnormSrgb | 4 | rgb: base colour; a: metallic | 0 | Deferred |
| `emissive` | Rgba16Float | 8 | rgb: emission × strength × exposure; a: material occlusion | 0 | Deferred |
| `depth` | `output.depth_format`, Depth32Float | 4 | standard depth | 1 | always |

Sources: `pass/gbuffer_pass.rs:37-48`, `:421-452`; `shaders/gbuffer.wgsl:154`, `:164-177`;
`pipeline_builder/frame.rs:376-381`; `pipeline_builder/scene.rs:192-195`. All are at render size:
24 bytes of colour and 4 of depth per pixel (inference, by arithmetic).

**Normal encoding.** `oct_encode` divides the normal by `|x| + |y| + |z|` and folds the lower half
outward into the square −1 to 1 (`shaders/gbuffer.wgsl:80-85`); each normal is two float16 values.
`oct_decode` reverses it (`shaders/octahedral.wgsl:10-17`), and deferred light turns it to world
space with the transposed view (`shaders/surface/deferred.wgsl:21-24`).

**Readers.** Deferred light reads all targets and depth, but only red of `roughness`
(`shaders/surface/deferred.wgsl:35-50`). SSR reads F0 (`shaders/ssr_resolve.wgsl:232`, `:249`).

### Defaults and settings

No setting of its own. `Surface::Deferred` is the default of `RenderConfig`, `RenderChoices` and a
new project (`pipeline_config.rs:238`, `slots.rs:20-32`, `render_choices.rs:126`, `:150-163`).

### Inputs, outputs and limits

Groups 0 camera, 1 objects, 2 material (`pass/gbuffer_pass.rs:84-88`); depth `Less` with write;
back faces culled unless double-sided (`pass/gbuffer_pass.rs:126-138`). There is no velocity,
material-ID or shading-model channel (inference from the targets); other surface data "need another
way" (`docs/rendering/design.md:250`).

### Requirements and decisions

ADR-0006, choice 4: a first pass stores "normals, roughness, reflectance, colour, and glow"
(`docs/decisions/ADR-0006-light-and-frame.md:46-48`). ADR-0155. REQ-RND-012 (double-sided materials
show both sides), verified; REQ-RND-087 and REQ-RND-088 (decals in the G-buffer), proposed.

### Tests and measured costs

`test_gbuffer_formats`, and `test_gbuffer_pass_name`, which checks a string
(`pass/gbuffer_pass/tests.rs:4`, `:11`). `templates_render_the_same_scene` holds forward and
deferred within 0.002 (`crates/vibe-engine/tests/render_features/pipeline.rs:154-168`);
`req_rnd_057_deferred_and_forward_widen_alike` (`crates/vibe-engine/tests/render_features/highlights.rs:76`).

| Machine | Scene | Deferred | Forward | Source |
|---|---|---|---|---|
| RTX 2080 Super, Vulkan, 1920×1080, `68e11d2`, 2026-12-04 | `objects-10000` / `lights-1024` | 0.62 / 0.46 ms | 0.52 / 0.33 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:3`, `:21`, `:96` |
| same machine, `26b978d` | Sponza | 0.86 ms | 0.73 ms | same, `:137`, `:164` |
| Apple M5, `3d02491`, uncompressed textures | Sponza | 2.57 ms | 2.57 ms | same, `:150`, `:164` |

Medians of three runs, each pass alone (same, `:87`, `:156`). Forward runs write two targets
(inference).

### Known limits

One shading model. Material occlusion shares a target with emission. `oct_encode` is in two files
(`devlog/roadmap/rendering-backlog.md:173-174`).

### Research

- **Technique and its age.** Deferred shading began as a 1988 hardware design that resolved, per
  pixel, the visible triangle's normal, Z and a material index before Phong shading
  [Deering et al. 1988](record-sources.md#deering1988). "G-buffer" is from 1990: "Each G-buffer
  contains one geometric property such as the depth or the normal vector of each pixel"
  [Saito and Takahashi 1990](record-sources-m-z.md#saito1990). The code cites a 2014 survey for the
  octahedral map, which it calls "the best overall method" [Cigolle et al. 2014](record-sources.md#cigolle2014).
- **State of the art.**
  - Maximum angular error: 0.94° oct16, 0.059° oct24, 0.0037° oct32, 0.026° three float16
    [Cigolle et al. 2014](record-sources.md#cigolle2014). Two float16 values give about oct24
    precision at the size of oct32 (inference).
  - A 2024 mobile renderer uses 64 bits: RGB10A2 (10+10-bit oct normal, 10-bit material ID, 2-bit
    mode) and RGBA8; the light pass fetches materials by ID. Forward had shown "on average 60% extra
    pixel shader waves due to quad overdraw"; the slide on the change notes "0.5ms faster!" next to
    a GPU profile, without naming the device or the scene
    [Aaltonen 2024](record-sources.md#aaltonen2024) (slide 13).
  - Tile-based GPUs can keep the G-buffer on chip: Metal [Apple 2026s](record-sources.md#apple2026s),
    [Apple 2026t](record-sources.md#apple2026t); Vulkan extensions
    [Khronos 2026s](record-sources-e-l.md#khronos2026s), [Khronos 2026t](record-sources-e-l.md#khronos2026t);
    an experimental pixel local storage in one WebGPU implementation, with a total size limit
    "currently set at 16" [Dawn 2026](record-sources.md#dawn2026). WebGPU and wgpu 31 have nothing of the kind
    [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026), [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026). On a
    headset, "Full screen 8 byte in 4 byte out passes cost almost 1 ms"
    [da Silva 2026](record-sources.md#dasilva2026).
- **Gap to 2027–2030.** 28 bytes per pixel against 12 in the 2024 layout, about 58 MB written and
  read at 1920×1080 (inference). One shading model, no ID, no on-chip path on WebGPU.
- **Directions.**
  1. A slimmer portable layout: one oct normal in 10:10 (core WebGPU) or 16:16 normalized bits
     (needs "texture-formats-tier1" [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026)), with shading-model and
     material IDs. Risks: artefacts in mirror reflections at low precision
     [Cigolle et al. 2014](record-sources.md#cigolle2014); new limits for the 0.002 test.
  2. Material IDs with material fetch in the light pass, which overlaps
     [visibility buffers](record-architecture.md#visibility-buffer-and-deferred-texturing) and
     [bindless resources](record-architecture.md#bindless-resources). Risk: a 128-bit indexed load
     cost 0.5 ms in a full-screen pass at native resolution on a low-end mobile GPU, a Mali G57 MP2
     [Aaltonen 2024](record-sources.md#aaltonen2024) (slide 17).
  3. A tile-memory path for Apple GPUs. Needs a wgpu extension that does not exist; not portable.

  The maintainer decides.

## Motion vectors

### How it works

A compute pass reprojects each pixel's depth with `prev_view_proj × inverse(unjittered view_proj)`,
computed in 64 bits because in 32 "a camera at rest seems to move by up to a twentieth of a pixel"
(`pass/motion_vectors_pass.rs:280-285`), and stores `prev_uv − current_uv`
(`shaders/motion_vectors.wgsl:52-62`). A raster pass then draws objects flagged `moving`, not
transparent and in view, with `model` and `previous_model`, depth read-only `LessEqual` with a
constant bias of −4, over the loaded target (`pass/motion_vectors_pass.rs:336-340`, `:350-471`;
`shaders/object_motion.wgsl`). The jitter has 16 Halton (2, 3) positions
(`crates/vibe-engine/src/render/state.rs:366`, `:477`; `taa/jitter.rs:50-53`).

### Defaults and settings

Only temporal smoothing asks for it (`pipeline_builder/post.rs:31-36`): on in a new project, off in
`RenderConfig::default()` (`render_choices.rs:126-163`). It runs right after the surface pass and
before `hiz_generate` (`pipeline_builder/compute.rs:32-36`).

### Inputs, outputs and limits

Reads depth and the object table. Writes `motion_vectors`, Rg32Float at render size with storage
usage, in UV units (`pass/motion_vectors_pass.rs:40`, `pipeline_builder/frame.rs:369-374`). The
uniform has 96 bytes (`pass/motion_vectors_pass/tests.rs:9`).

### Requirements and decisions

REQ-RND-021 (TAA is smooth in motion), verified. ADR-0022 (the renderer draws between the last two
steps of the simulation). Open: motion of transparent objects (`devlog/roadmap/rendering-backlog.md:142`).

### Tests and measured costs

`pass/motion_vectors_pass/tests.rs:4-27`; `crates/vibe-engine/tests/render_features/temporal.rs:142`,
`:153`, `:290`; `crates/vibe-engine/tests/render_features/changes.rs:210`. RTX 2080 Super, Vulkan,
1920×1080, `68e11d2`, three runs of four scenes, no median published: 0.17 to 0.26 ms deferred,
0.19 to 0.25 ms forward
(`devlog/measurements/2026-12-rtx-2080-super/benchmark/68e11d2-{deferred,forward}-vulkan-run{1,2,3}.json`,
lines 33-34, 118-119, 203-204, 288-289).

### Known limits

The module says Rg16Float (`pass/motion_vectors_pass.rs:7`, `:91`); the format is Rg32Float (`:40`).
Transparent objects get no motion. `linearize_depth` is not called (inference from
`shaders/motion_vectors.wgsl:22`).

### Research

- **Technique and its age.** Reverse reprojection gives the vertex shader the transform of the
  previous frame [Nehab et al. 2007](record-sources-m-z.md#nehab2007). Camera motion from depth, with
  stored vectors only for moving objects, is in a 2020 survey [Yang et al. 2020](record-sources-m-z.md#yang2020);
  the engine uses this split (inference).
- **State of the art.** Vendor upscalers take RG32 or RG16 float vectors and call poor ones "the
  most common cause of visual artifacts"; one asks for "at least 16 jitter phases (32 or more is
  preferred)" [NVIDIA 2026d](record-sources-m-z.md#nvidia2026d). Another wants "all opaque, alpha-tested
  and alpha-blended objects" to write vectors and takes reactive and transparency masks
  [AMD 2026t](record-sources.md#amd2026t); a third takes R16G16_FLOAT without jitter
  [Intel 2026s](record-sources-e-l.md#intel2026s). A 2026 talk calls 3× upscaling "the direction
  games are moving" [Craig 2026](record-sources.md#craig2026) (p.17). Vectors are dilated with "a small 4-tap dilation
  window" [Yang et al. 2020](record-sources-m-z.md#yang2020).
- **Gap to 2027–2030.** No vectors for blended objects, 17 phases, close to the minimum of 16, no reactive mask,
  standard depth. In UV units Rg16Float steps 0.94 pixels at 1920 for motion over half the screen,
  and at most 0.015 pixels below 1/64 of the screen; Rg32Float takes about 16.6 MB at 1080p against 8.3 MB
  (inference, by arithmetic). Storage writes of rg16float need "texture-formats-tier1"
  [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026), not exposed by wgpu 31
  [wgpu crates 2026](record-sources-m-z.md#wgpu-crate-sources-2026), likely why the engine uses Rg32Float (inference).
- **Directions.**
  1. Object velocity as an Rg16Float target of the G-buffer pass (core WebGPU); the table holds
     `previous_model`. Risks: another target within WebGPU's default of 32 colour bytes per sample
     [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026); forward lighting needs its own path.
  2. Keep both passes; add Rg16Float where available, vectors for transparent objects and a
     reactive mask. Risk: two code paths.
  3. Ready the inputs for upscalers: reversed depth, 32 or more phases, dilation by nearest depth
     ([temporal upscaling](record-architecture.md#temporal-upscaling-and-frame-generation); TAA is
     on the [post-processing page](record-post.md)). Vendor libraries are native, outside wgpu.

  The maintainer decides.

## Depth pyramid (Hi-Z)

### How it works

`hiz_generate` copies depth into level 0 with a full-screen triangle and `textureLoad`
(`depth_prepass/hiz.rs:329`, `:355-391`; `shaders/hiz_copy_depth.wgsl:29-38`). For each further
level it copies the level before into a scratch R32Float texture, then 8×8 workgroups write the
minimum of each 2×2 block, reading 1 outside (`depth_prepass/hiz.rs:330-351`, `:527-602`;
`shaders/hiz_generate.wgsl:20-56`). Under standard depth the minimum is the nearest depth.

### Defaults and settings

None. Contact shadows, SSR and the HiZ debug view ask for it (`pipeline_builder/scene.rs:289`,
`:427`; `pipeline_builder/debug.rs:42`): in a new project, not by default (inference).

### Inputs, outputs and limits

`hiz_pyramid`: R32Float at render size, `floor(log2(max(w, h))) + 1` levels, 11 at 1920×1080
(`pipeline_builder/frame.rs:410-421`, `:443-446`; count by arithmetic). 16-bit floats are "too
coarse" near 1 (`depth_prepass/mod.rs:25-29`). One copy and one dispatch per level; parameters for
at most 16 levels (`depth_prepass/hiz.rs:160-161`).

### Requirements and decisions

None names it. Culling with it is in the backlog (`devlog/roadmap/rendering-backlog.md:129`).

### Tests and measured costs

`depth_prepass/hiz/tests.rs:4`, `:16`; `depth_views_are_the_right_way_up` and
`the_level_of_the_hiz_view_is_a_setting` (`crates/vibe-engine/tests/render_features/debug_views.rs:17`, `:36`).

| Machine | Scene | Deferred | Forward | Source |
|---|---|---|---|---|
| RTX 2080 Super, `68e11d2` | `objects-10000` / `lights-1024` | 0.84 / 0.81 ms | 0.83 / 0.81 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:93` |
| RTX 2080 Super, `26b978d` | Sponza | 0.74 ms | 0.74 ms | same, `:166` |
| Apple M5, `3d02491` | Sponza | 0.71 ms | 0.72 ms | same, `:150`, `:166` |

Outside Sponza it is one of the three slowest passes, "each about 1 ms" (same, `:11`).

### Known limits

- The module says it serves "GPU occlusion culling" (`depth_prepass/mod.rs:3-8`); nothing culls with
  it. SSR, contact shadows and the debug view read it.
- `generate_mip` gets the source size as the destination size (`depth_prepass/hiz.rs:331-350`), so
  the bounds check passes and about 4 times the needed threads run; their writes fall outside
  (inference). A level of odd size can lose its last row or column (inference, not tested).
- A minimum pyramid cannot serve occlusion culling, which needs the farthest depth (inference).

### Research

- **Technique and its age.** The 1993 Z pyramid combines four values "by choosing the farthest Z";
  a polygon is hidden "If the nearest Z value of the polygon is farther away than this sample"; in
  animation the objects visible in the previous frame are drawn first
  [Greene et al. 1993](record-sources-e-l.md#greene1993).
- **State of the art.** A 2015 GPU-driven pipeline built its pyramid from the min/max data of the
  console's compressed depth (HTILE) in 0.06 ms at 1080p on Xbox One
  [Haar and Aaltonen 2015](record-sources-e-l.md#haar2015) (slides 51, 54). A vendor downsampler reduces "a
  4096x4096 texture to 1x1 in a single dispatch call" with min, max or mean, omitting the last row
  or column of odd sizes [AMD 2026s](record-sources.md#amd2026s). Reducing first to the previous
  power of two is conservative, with "slightly less efficient culling for odd input sizes"
  [Kapoulkine 2021](record-sources-e-l.md#kapoulkine2021). A 2025 light grid skips hidden cells with
  the pyramid [Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025).
- **Gap to 2027–2030.** 0.71 to 0.84 ms against 0.06 ms on other hardware, which started from
  hardware depth metadata; the copy per level and the oversized dispatch are likely causes
  (inference, not measured). No farthest-depth pyramid.
- **Directions.**
  1. Fix it: no scratch copy, dispatch sized to the destination, conservative odd sizes; or one
     dispatch for all levels. R32Float storage is core WebGPU [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026);
     one dispatch needs coherent storage, native only in wgpu [wgpu crates 2026](record-sources-m-z.md#wgpu-crate-sources-2026).
     Risk: low.
  2. Also keep the farthest depth, in the same pass, for the culling directions above (inference).

  The maintainer decides.
