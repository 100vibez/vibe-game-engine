# Indirect Light

This page belongs to the [Renderer Record](record.md). It covers the diffuse light that arrives
from the surroundings: the probes of indirect light and their reading per pixel in scenes with
probe volumes. Reflection probes, how the surface shader combines the light of the surroundings,
ambient occlusion and reflections on the screen are on
[Reflections and Occlusion](record-reflections.md). It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`. Research claims link to the [sources](record-sources.md).
`RenderConfig::default()` has `IndirectLight::SkyOnly` (`pipeline_config.rs:237`); a new project
has `IndirectLight::Probes` (`render_choices.rs:154`). The diagram shows the passes of both pages.

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  il["indirect_light<br/>compute: rays, update"]:::optional --> probes(["probes<br/>light, depth, states"]):::res
  probes --> rp["reflection_probes<br/>one cube side a frame"]:::optional --> cubes(["reflection_probes<br/>cube array"]):::res
  gbuffer["gbuffer"] --> gb(["depth, normals, roughness"]):::res
  gb --> hiz["hiz_generate"] --> pyr(["hiz_pyramid"]):::res
  gb --> ssao["ssao"]:::optional --> occ(["occlusion<br/>R8Unorm"]):::res
  gb & probes --> vl["volume_light"]:::optional --> vlb(["volume_light"]):::res
  gb & occ & probes & cubes & vlb --> opaque["opaque<br/>light_of"]
  opaque ==> ssr["ssr<br/>trace, resolve"]:::optional ==> hdr(["hdr"]):::res
  pyr & cubes --> ssr
```

## Probe light

### How it works

A grid of probes covers the scene. Each probe measures the light from all directions with rays
through a simplified copy of the scene, in compute shaders, without ray tracing hardware
(`gi/mod.rs:4-7`). The method is that of Majercik et al. 2019 and 2021; probes average until they
are exact and then stop, and rays use a software BVH (`gi/mod.rs:9-13`).

- **Per probe.** Octahedral maps of light (8×8 texels) and depth (16×16, mean and mean square
  distance), each with a one-texel border, and a state of 32 bytes (`gi/probes/resources.rs:13-17`;
  `shaders/probe_update.wgsl:91-103`; `shaders/probe_common.wgsl:69-78`).
- **Grid.** Spacing is the cube root of the scene volume over 4096, clamped to 0.5–2.5 m and grown
  by 5% until at most 4096 probes fit. A larger scene gets a 22×8×22 grid at 2.5 m that follows
  the camera (`gi/grid.rs:62-94`; `gi/follow.rs:40-95`; ADR-0100). Cells keep their buffer slot
  while the grid moves (`shaders/probe_common.wgsl:97-105`).
- **Probes at surfaces.** Added on 27 December 2026: where the grid follows the camera, rays from
  the camera find the surfaces around it, and cells there get up to 7,744 probes, shared with the
  volumes (`gi/surfaces.rs`, `shaders/probe_look.wgsl`, `shaders/probes_surfaces.wgsl`;
  REQ-RND-110, ADR-0191).
- **Rays.** At most 1024 probes a frame, 96 rays each (`gi/grid.rs:10`, `:12`), in spherical Fibonacci
  directions turned by the probe's own count of measurements (`shaders/probe_common.wgsl:181-221`;
  ADR-0138). A miss reads the sky cube. A hit gives emission plus albedo times direct and bounced
  light: up to 4 directional lights with a shadow ray each, one lamp chosen by weighted reservoir
  sampling among at most 64, and the probes read at the hit (`shaders/probe_trace.wgsl:57`,
  `:173-212`, `:236-256`). Each object has one average colour and glow (`gi/bvh.rs:13-47`).
- **Ray scene.** Still, non-transparent objects
  (`crates/vibe-engine/src/render/state/scene_objects.rs:261`, `objects.rs:428-435`), simplified
  by vertex clustering to 400,000 triangles in all (`gi/proxy.rs:14-24`). Binned SAH BVH, 12 bins, leaves of up to 4
  triangles, a stack of 32 in the shader (`gi/bvh.rs:7-11`; `shaders/probe_trace.wgsl:8`).
- **Glowing surfaces.** Besides the 96, each probe sends 8 rays to points on glowing triangles, chosen
  by a tree over them; both kinds share the light by the balance heuristic (`gi/glow.rs`,
  `shaders/probe_trace.wgsl`; REQ-RND-102, ADR-0181). The glowing body of a lit lamp is left out
  (`crates/vibe-engine/src/render/lamp_body.rs`).
- **Bodies at a lamp.** The ray to a lamp passes the objects that `ExcludeFromLampShadow` leaves
  out of its shadow; every other ray meets them. Each such lamp has a set with one bit for each
  object of the ray scene, so a changed mark needs no new BVH (`gi/probes/scene.rs`; REQ-RND-090).
- **Update.** A texel is the cosine-weighted mean of the rays. The average that surfaces get takes it
  with weight `4/(samples+8)`, and after a change of light goes on as if it had 4 samples. The
  rays of the probes read only what was measured last, a layer of its own, so that old light does
  not go round (`shaders/probe_update.wgsl`; ADR-0184). Distances have a count of their own.
- **Shown set.** Surfaces read a third set, whose light goes towards the measured one by a small
  step in each frame (`shaders/probe_mix.wgsl`, `gi/even.rs`; REQ-RND-105, ADR-0184).
- **Out of walls.** A probe with more than 25% back-face hits is inside and moves through the
  closest back face; one too close to a front face moves away; offsets stay below 0.45 spacing,
  with at most 5 moves (`shaders/probe_update.wgsl:7-9`, `:155-185`; ADR-0107).
- **Choice.** Three small passes list the probes of a frame: those that were not measured 140 times
  yet, in turn. The list lies at the head of the buffer of the rays, and each probe counts its own
  measurements behind the three sets of states (`shaders/probe_choose.wgsl`,
  `shaders/probe_turns.wgsl`, `gi/probes/choose.rs`; ADR-0213).
- **Lamps and suns that change.** The light at rest stays, and what changed is measured beside it in
  five layers that hold differences; the picture is the sum. The rays of a layer look only at its
  lights and read only its own last light. After enough rounds a layer is added to the light at
  rest (`gi/layers.rs`, `gi/probes/changes.rs`, `shaders/probe_layers.wgsl`,
  `shaders/probe_layer_memory.wgsl`; ADR-0213, REQ-RND-143).
- **Rest.** After 140 measurements per probe the grid rests, and once the shown light arrived the
  compute passes are skipped (`gi/grid.rs`, `gi/probes/mixed.rs`).
- **Reading.** All 8 probes of the cell (ADR-0097), weighted by closeness, a backface term,
  Chebyshev visibility cubed and a crush of weights below 0.2, at a point moved by
  `(normal*0.2 + to_viewer*0.8) * 0.225 * spacing` (`shaders/probes.wgsl:35-68`, `:180`). A read
  gives light around the normal and around the reflected direction
  (`shaders/surface/indirect_probes.wgsl:27`).
- **Changes.** A change of the sky, of what glows, or of more than 64 lights at once measures all light
  anew and keeps the history; a grid move starts only new cells; a change of the ray
  scene or of the volumes makes every probe begin anew (`gi/grid.rs:142-197`; ADR-0138). The
  lists of lights hold no exposure, so a change of exposure is no change of light.
- **Transition and arrivals.** When probes begin anew, the old ones are copied, and for 118 frames
  surfaces read both; the new ones reach weight 0.6 after 29 frames and 1.0 after 90 more
  (`gi/transition.rs:1-34`; ADR-0140). A scene change within 29 frames of the last is followed as
  a change of light; probes begin anew once, without a transition, after 29 quiet frames or 118 in
  all (`gi/arrivals.rs:1-16`; ADR-0140 amendment).

### Defaults and settings

`IndirectLight` is `SkyOnly` (code default, `pipeline_config.rs:237`) or `Probes` (new project,
`render_choices.rs:154`); no fields, no tiers (`slots.rs:87-94`). It is off by default because a
closed room without lamps becomes dark (`docs/decisions/ADR-0006-light-and-frame.md:42`).

### Inputs, outputs and limits

In: BVH, lighting uniform, sky cube, lamps (`gi/probes.rs:239-247`). Out: the graph texture
`probes` (`pipeline_builder/scene.rs:128-129`), standing for grid uniform, states, and light and
depth atlases in `Rgba16Float`, 64 probes a row, 9 layers of light and 2 of depth (`gi/probes/resources.rs:13-41`, `:163`).
Surfaces read group 6, bindings 4–8 (`shaders/surface/probe_bindings.wgsl:4-8`). Limits: 4096 grid
probes (`gi/grid.rs:14`); 1024 probes × 96 rays a frame; 4 directional lights and 64 lamps a ray.

### Requirements and decisions

Verified: REQ-RND-020 (indirect light reaches only what it can reach), -053, -063, -066, -069, -071,
-080. Proposed: REQ-RND-027 (rays by the hardware where it is there), ADR-0009 (two ray back ends).
Rejected: REQ-RND-028. REQ-RND-102 and -105 are implemented. Accepted: ADR-0006 section 3, ADR-0097, -0100, -0107, -0138, -0140 with its
amendment.

### Tests and measured costs

Unit tests in `gi/grid/tests.rs`, `gi/follow.rs`, `gi/transition/tests.rs`, `gi/arrivals/tests.rs`;
GPU tests in `crates/vibe-engine/tests/render_features/`, such as
`the_sky_does_not_light_a_closed_room` (`indirect_light.rs`), `lamp_bodies.rs`, `probe_grid.rs`, `thin_floor.rs`.

| What | Machine | Number | Source |
|---|---|---|---|
| Pass alone, Sponza | Apple M5 | 0.2 ms | `docs/requirements/rendering/REQ-RND-020.md:41` |
| Pass alone, two scenes, 1920×1080, 2026-12-04 | RTX 2080 Super, Vulkan | 0.67–0.81 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:95` |
| 8 probes read instead of 4 | Apple M5, 2560×1440 | +0.76 to +0.85 ms | `docs/decisions/ADR-0097-every-probe-of-the-cell-counts.md:51-52` |
| Pass during edits, median, prototype | RTX 2080 Super, Vulkan (`:42`, `:320`) | 413–450 µs | `docs/decisions/ADR-0140-the-picture-passes-from-the-old-probes-to-the-new-ones.md:364` |

### Known limits

- Moving objects receive indirect light but neither block nor reflect it
  (`docs/decisions/ADR-0006-light-and-frame.md:111`). Walls need a thickness (`docs/rendering/ibl.md:40-42`).
- The following grid is 52.5 m wide; ground outside gets sky alone (`docs/rendering/ibl.md:130`).
  In Sponza the mean difference from the path tracer is 16% (`docs/decisions/ADR-0006-light-and-frame.md:44`).
- **Memory.** 6,752 bytes for a probe: 4 layers of light with 64 texels of 8 bytes, 2 of depth with
  256, 3 states of 32 bytes, and the shown light once more, 512 bytes (`gi/probes/resources.rs`).

- **Against a path tracer in plain rooms** (2026-12-23, issue #1306, base colour 0.5, one lamp):
  bounced light is within 6% in a closed room, whatever the distance of the lamp to a surface
  (0.05–2 m), its range (4–1000 m), or the spacing of the probes. Dark surfaces lose up to a quarter
  (issue #1320), and metal walls bounce 3.5 times too much (issue #1319).

### Research

- **Technique and its age.** Dynamic diffuse global illumination (DDGI): octahedral irradiance and
  distance maps per probe, updated by rays, read with a Chebyshev test,
  [Majercik 2019](record-sources-m-z.md#majercik2019); production extensions in
  [Majercik 2021](record-sources-m-z.md#majercik2021). The code also cites
  [Cigolle et al. 2014](record-sources.md#cigolle2014) (read for the surfaces page) and Wald 2007
  (`shaders/octahedral.wgsl:3`, `gi/bvh.rs:113-114`); Wald 2007 was not read.
- **State of the art.**
  - Adaptive hysteresis, probe states with sleeping (a 30–50% average gain) and scrolling volumes
    [Majercik 2021](record-sources-m-z.md#majercik2021); ray budgets apart from probe count
    [Datta 2023](record-sources.md#datta2023); DDGI as a cache for resampling
    [Majercik 2022](record-sources-m-z.md#majercik2022).
  - Shipped 2024–2025 systems keep probes as a cache under a finer gather. A shipped game, as
    described in [Leblanc 2025](record-sources-e-l.md#leblanc2025), uses 5 cascades of 16×16×8 probes
    (about 10k) and updates 1024 a frame on three consoles in 0.66–1.24 ms in one queue (512 on the
    smallest console); its slides say "Probe interpolation always leaks".
    [Sousa 2025](record-sources-m-z.md#sousa2025) reads probes last, after the screen and a hashed
    world cache; all its GI costs about 1.9–2.11 ms on consoles in one queue, 1.4–1.82 ms with async
    compute. [Apers 2024](record-sources.md#apers2024) pairs surfels with probes, at most about 100k.
  - Successors: screen-space radiance caches [Wright 2022](record-sources-m-z.md#wright2022),
    [Boissé 2022](record-sources.md#boisse2022); distance fields
    [Wijetunga 2024](record-sources-m-z.md#wijetunga2024); surfels [Halen 2021](record-sources-e-l.md#halen2021);
    radiance cascades [Sannikov 2023](record-sources-m-z.md#sannikov2023), sparse in 3D at 8.6 and
    11.5 ms a frame for two scenes on an RTX 3080 Laptop GPU, without the G-buffer and shadow rays
    [Freeman 2026](record-sources-e-l.md#freeman2026); learned, precomputed fields for mostly static
    scenes [Iwanicki 2024](record-sources-e-l.md#iwanicki2024), [Coomans 2026](record-sources.md#coomans2026);
    ZH3 [Roughton 2024a](record-sources-m-z.md#roughton2024a).
  - Rays: the engine's study finds hardware rays 4.5–5.7 times as fast as its software BVH for
    bounces (`devlog/measurements/2026-12-rtx-2080-super-rays/README.md:10`). In wgpu, ray queries
    are experimental and native only; the changelog adds acceleration structures on Metal in
    v29.0.0, while the feature documentation lists Vulkan only [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026),
    [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026). Browser WebGPU has no ray queries
    [WebGPU CR 2026](record-sources-m-z.md#webgpu-cr-2026).
- **Gap to 2027–2030.** The sources have adaptive hysteresis, ray budgets, cascades of about 10k to
  at most about 100k probes and moving rigid objects in the ray scene; the engine has none, and its
  probes are its only diffuse indirect light, where shipped systems use them as a fallback
  (inference).
- **Directions.**
  1. Add the 2021 set: states, adaptive hysteresis, a ray budget, cascades. Compute only. Risk:
     leaks remain; cascades raise memory.
  2. Probes as a cache under a per-pixel gather. Needs fast rays and a denoiser. Risk: noise and
     cost: in one queue, all GI takes about 1.7–2.11 ms in [Sousa 2025](record-sources-m-z.md#sousa2025)
     and the per-pixel diffuse GI 2.65–7.12 ms in [Leblanc 2025](record-sources-e-l.md#leblanc2025).
  3. Two ray back ends behind one interface (REQ-RND-027). Risk: the wgpu feature is experimental.
  4. A cheaper second scene for long rays (distance fields). Risk: small detail is lost.

  The maintainer decides.

## Light of probe volumes per pixel

### How it works

A `ProbeVolume` is a user box with denser probes (`gi/volumes.rs:1-7`; ADR-0119), measured before
the grid's (`shaders/probe_common.wgsl:136-151`). It counts fully in its box and fades per axis to 0
one spacing outside (`shaders/probe_common.wgsl:153-159`). At most two cages are read: the first
covering volume, then the next one or the grid (`shaders/probes_volumes.wgsl:5-91`).

In deferred frames, `volume_light` reads the probes at every second pixel in each direction, in
three entry points, each with a cage known to the compiler; one kernel for all three runs a third
slower (`shaders/volume_light.wgsl:1-16`). `upsample` brings the samples to each pixel with
weights for plane and normal; the pixels of a workgroup share the samples that they read, and a
pixel reads one, two or four of them (`shaders/volume_light.wgsl`, issue #1324). During a
transition the two sets of probes are mixed first (`shaders/probe_mix.wgsl`, ADR-0140); three more
pipelines read the copy when its probes stand at other places (`pass/volume_light_pass.rs`).

### Defaults and settings

No settings. `ProbeVolume` defaults to a 10 m cube at 1.0 m spacing; spacing is 0.25–2.5 m
(`gi/volumes.rs:23-24`, `:50-57`). The pass runs in deferred frames with probes, once the scene has
had a volume (`pipeline_builder/features.rs:264-268`, `:289`).

### Inputs, outputs and limits

In: depth, normals, probes (`pipeline_builder/volume_light.rs:31-36`). Out: a buffer with an 8-byte
header and 12 bytes a pixel, two lights in RGB9E5 and their share in a half float
(`pass/volume_light_pass.rs:15-18`), read at group 6, binding 16
(`shaders/surface/probes_screen.wgsl:13`). At most 8 volumes and 4096 of their probes, nearest the
camera first (`gi/volumes.rs:15-21`).

### Requirements and decisions

REQ-RND-073 (a room gets denser probes, blended into the grid): Implemented. ADR-0119: Accepted.

### Tests and measured costs

`gi/volumes/tests.rs`, `gi/volumes/gpu_tests.rs`, `pass/volume_light_pass.rs`; GPU tests in
`crates/vibe-engine/tests/render_features/probe_volumes.rs`.

| What | Machine | Number | Source |
|---|---|---|---|
| Pass alone, front view of the Room | Apple M5, 2560×1440 | +2.58 ms; `opaque` −2.77 ms | `docs/decisions/ADR-0119-volumes-of-probes.md:136` |
| Room frames, front view at rest, with volume against without | Apple M5, 2560×1440 | 0.29–0.49 ms faster | `docs/decisions/ADR-0119-volumes-of-probes.md:132` |

### Known limits

Volumes are axis-aligned; the editor does not draw them (`docs/rendering/ibl.md:129`). Forward and
transparent surfaces read volumes in the surface shader, which costs more (`docs/rendering/ibl.md:73`).

### Research

- **Technique and its age.** Linear blending of volumes, densest first, follows
  [Majercik 2021](record-sources-m-z.md#majercik2021). The code cites its section 7.3
  (`gi/volumes.rs:4-6`); the paper has tracking windows in 7.3 and multiple volumes in 7.4, so the
  code's section number is off by one. The upsample's origin is not stated.
- **State of the art.** Shipped gathers run at reduced resolution: ½ or ¼
  [Sousa 2025](record-sources-m-z.md#sousa2025), a quarter [Leblanc 2025](record-sources-e-l.md#leblanc2025),
  1/16 per axis [Wright 2022](record-sources-m-z.md#wright2022). RGB9E5 is preferred over R11G11B10F,
  which shows a colour shift and banding [Sousa 2025](record-sources-m-z.md#sousa2025).
- **Gap to 2027–2030.** The pass reads probes and casts no rays, yet at 2.58 ms costs more than all
  the GI of [Sousa 2025](record-sources-m-z.md#sousa2025) (about 1.7–2.11 ms in one queue) and about
  as much as the cheapest per-pixel diffuse GI of [Leblanc 2025](record-sources-e-l.md#leblanc2025)
  (2.65 ms at 1440p on an RTX 4070) (inference; other machines).
- **Directions.** 1. Read at a quarter of the pixels; risk: contact detail. 2. Make it the gather of
  direction 2 of probe light; needs rays and a denoiser. 3. Give forward surfaces the same buffer;
  risk: transparent surfaces have no G-buffer. The maintainer decides.
