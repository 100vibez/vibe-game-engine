# The Architecture as a Whole

This page belongs to the [Renderer Record](record.md). It sets the renderer as a whole against
published work, topic by topic, and ends with the status in `wgpu` and WebGPU of the API features
these topics depend on. It was read from `develop` at `6f12e7e` (22 December 2026), with research
of the same day. Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`, `docs/`, `devlog/` or `tools/`. The engine uses `wgpu` 31.0.1 (`Cargo.toml:59`,
`Cargo.lock:5641-5642`). Each section ends with options, not a choice.

## The renderer today in one paragraph

The CPU tests every chunk of at most 16,384 triangles against the frustum as a sphere, for each
view (`objects.rs:385-406`, `mesh.rs:374`), and draws visible chunks of the same mesh and material
as instances, one `draw_indexed` per batch (`objects/draw.rs:72`). Each material has a bind group of
its own (`pbr/bindings.rs:73-77`); the surface shader uses seven groups (`context.rs:300-310`). A
G-buffer pass stores the surface of each pixel and a full-screen pass lights it once
(`pass/gbuffer_pass.rs:37-48`; ADR-0006). Lamps are sorted into clusters on the CPU every frame
(`light_clusters.rs:14-18`). Indirect light comes from probes that trace rays in compute shaders,
without ray-tracing hardware (`docs/decisions/ADR-0006-light-and-frame.md:36-40`); reflections and
ambient occlusion are screen-space. TAA resolves at render size and a linear resample scales to the
display (`pass/scale_pass.rs:27-49`). A frame graph orders the passes and records them into one
encoder (`graph/compiler.rs:258-325`, `graph/executor.rs:186-202`). The device asks for compressed
textures, unclipped depth and timers, and no other optional feature (`context.rs:319-322`).

## Visibility buffer and deferred texturing

### Today

- The G-buffer has four colour targets and depth: `normals` Rgba16Float (two octahedral normals),
  `roughness` Rgba8Unorm (roughness and F0), `base_color` Rgba8UnormSrgb (colour and metallic) and
  `emissive` Rgba16Float (emission and material occlusion) (`pass/gbuffer_pass.rs:37-48`). That is
  24 bytes of colour and 4 of depth per pixel (inference, by arithmetic from the formats).
- A full-screen pass reads the four targets and depth (`shaders/surface/deferred.wgsl:4-12`; its
  pipeline at `pass/opaque_pass/deferred.rs:38-58`). There
  is one shading model and no material or shading-model ID (inference from the targets); "a
  material that needs other surface data needs another way" (`docs/rendering/design.md:250`).
- On an Apple M5 in Sponza at 1920×1080, light took 6.7 ms forward and 3.1 ms deferred
  (`docs/decisions/ADR-0006-light-and-frame.md:50-53`). On an RTX 2080 Super the whole frame was
  0.5–2.3 % faster deferred in four synthetic scenes and 10.6 % in Sponza
  (`devlog/measurements/2026-12-rtx-2080-super/README.md:9`).
- A visibility buffer "is not compared" (`devlog/roadmap/rendering-backlog.md:223`); the design
  calls it "best for extremely detailed geometry" (`docs/rendering/design.md:251`). Vertex and
  index buffers already have `STORAGE` usage, which vertex pulling needs (`mesh.rs:430`, `:438`).

### State of the art

- **Origin.** A visibility buffer stores per sample only the triangle and the instance, "as small
  as four bytes", against a 24-byte G-buffer; a later pass reloads the triangle and shades it
  ([Burns and Hunt 2013](record-sources.md#burns2013), p. 58). ADR-0006 lists that paper as read
  (`docs/decisions/ADR-0006-light-and-frame.md:78`).
- **Why it pays.** Pixel shaders run in 2 × 2 quads, so a 1-pixel triangle costs about 4× and a
  10-pixel triangle about 2×. On an RTX 3070 at 1080p, material and light took 2.47 ms forward,
  1.94 ms deferred and 1.67 ms with a visibility buffer; the overhead is significant with low
  triangle density, simple materials and weak GPUs ([Hable 2024](record-sources-e-l.md#hable2024), slides 27, 146-148, 154).
- **Small triangles in compute.** A compute rasterizer for clusters with triangles under 32 pixels
  was "3x faster than hardware on average" than the authors' fastest primitive-shader path, with a
  64-bit atomic max per pixel holding depth and IDs ([Karis et al. 2021](record-sources-e-l.md#karis2021), slides 81, 84, 88).
  A `wgpu` renderer does the same under 64 pixels; its first software pass took 0.42 ms for 3,375
  meshes on an RTX 3080 at 2240×1260 ([JMS55 2024](record-sources-e-l.md#jms552024), results table).
- **Material passes.** One depth-equal pass per material over a "material depth"
  ([Karis et al. 2021](record-sources-e-l.md#karis2021)); per-material tile lists, chosen on mobile
  because "bindless is not yet supported on mobile devices" ([Cao 2024](record-sources.md#cao2024), slide 14);
  or compute shading over sorted tiles ([Burns and Hunt 2013](record-sources.md#burns2013)).
- **Mobile.** No software raster ([Cao 2024](record-sources.md#cao2024), slide 13): "no 64 bit atomic
  support in mobile GPUs" ([Aaltonen 2023](record-sources.md#aaltonen2023), p. 8). Transparency stays forward.

### Gap to 2027–2030

The engine has no number for triangle density or quad use in its scenes; an Overdraw debug view
exists (`pipeline_config.rs:64`). Since the gain follows density and material cost
([Hable 2024](record-sources-e-l.md#hable2024)), whether the engine needs a visibility buffer follows
from the content it aims at (inference). Missing prerequisites: a triangle ID, analytic texture
derivatives, and bindless textures or per-material passes.

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Keep the G-buffer; first measure triangle density and quad use on the target scenes | the overdraw view; a scene of the target density | a late switch if content grows dense (inference) |
| 2. Hardware-raster visibility buffer, materials by depth-equal or tile passes | primitive index (`wgpu` since v0.15, named `PRIMITIVE_INDEX` in v29; Chrome 142; [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [Beaufort 2026](record-sources.md#beaufort2026)); vertex pulling | a draw for every material, culled by depth and tiles ([Karis et al. 2021](record-sources-e-l.md#karis2021)); texture LOD needs analytic derivatives ([Hable 2024](record-sources-e-l.md#hable2024)) |
| 3. Option 2 plus a compute rasterizer for small clusters | 64-bit atomic max (see the [table](#api-features-in-wgpu-and-webgpu)) | not on Apple7-class Metal GPUs by the family check ([wgpu-hal 2026](record-sources-m-z.md#wgpu-hal-adapters-2026)); not on mobile ([Aaltonen 2023](record-sources.md#aaltonen2023)) |
| 4. Compute material shading with bindless textures | binding arrays (native) or WebGPU resource tables | `wgpu` binding arrays are not bounds-checked ([wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026)) |

The maintainer decides.

## GPU-driven rendering

### Today

- Culling is a CPU sphere-against-frustum test per chunk and per list (`objects.rs:385-406`,
  `culling/frustum.rs:331`), with room for 35 lists a frame: camera, cascades, lamp shadow layers
  and a probe face (`crates/vibe-engine/src/render/state.rs:449-456`; 35 by arithmetic).
- There is no GPU culling, occlusion culling or level of detail; roadmap step 9 lists all three
  as open (`devlog/roadmap/render-engine.md:111-115`). The design wants a compute pass that writes
  the draw commands, skips what the previous frame's depth hides, and draws "what became visible"
  in a second round (`docs/rendering/design.md:158-167`).
- A batch is one `draw_indexed` over an instance range; batches are keyed by buffers, range,
  material bind group, kind and sidedness, compared by pointer (`objects/draw.rs:72`,
  `objects.rs:74-80`). After #505 the CI count check held 933 draw calls, and 7,776 in
  `materials-64` (`docs/requirements/rendering/REQ-RND-035.md:37`).
- The depth pyramid takes the minimum of each 2 × 2 block (`shaders/hiz_generate.wgsl:52`) under
  standard depth with `Less` (`pass/gbuffer_pass.rs:135`), so it keeps the nearest depth: right for
  ray marching, while occlusion culling needs the farthest (inference). Its doc names "GPU
  occlusion culling" (`depth_prepass/mod.rs:3-8`), and `pbr/mod.rs:10`, `:21` name "GPU-driven
  indirect rendering"; neither exists. Reversed depth is open (`devlog/roadmap/render-engine.md:61`).

### State of the art

- **Origin.** GPU culling of mesh clusters with two-phase occlusion: cull with last frame's depth
  pyramid and draw, rebuild the pyramid, test what was culled again and draw the false negatives
  ([Haar and Aaltonen 2015](record-sources-e-l.md#haar2015), slide 52); one of its authors called it
  "a de-facto standard nowadays" in 2023 ([Aaltonen 2023](record-sources.md#aaltonen2023), p. 7).
- **Hierarchies.** Two-pass occlusion against a hierarchical Z-buffer, combined with cluster LOD
  ([Karis et al. 2021](record-sources-e-l.md#karis2021), slides 19, 75); on mobile, HZB instance culling, then occlusion
  and normal-cone culling of clusters ([Cao 2024](record-sources.md#cao2024), slide 12); GPU traversal without readbacks in
  a 2025 vendor sample, whose one-pass culling shows artefacts "on faster motion" ([NVIDIA 2025](record-sources-m-z.md#nvidia2025)).
- **Meshlets and mesh shaders.** Vendor guidance differs: up to 64 vertices and 126 primitives
  ([Kubisch 2018](record-sources-e-l.md#kubisch2018)); 128 vertices and 256 triangles
  ([Oberberger et al. 2024](record-sources-m-z.md#oberberger2024)). Smaller meshlets cull better: about
  80 % occlusion-culling efficiency at 64 triangles against about 66 % at 256
  ([Kapoulkine 2023](record-sources-e-l.md#kapoulkine2023)). Apple GPUs of family 7 and Mac2 have mesh
  shaders ([Apple 2022](record-sources.md#apple2022)).
- **Work graphs.** In D3D12 since 2024-03-11, without mesh nodes
  ([Patel and Riddell 2024](record-sources-m-z.md#patel2024)); on an RX 7900 XTX, indirect execution
  took 1.64× the time of a graph with mesh nodes, "super early numbers" on an internal driver
  ([Chajdas and Hargreaves 2024](record-sources.md#chajdas2024), slide 68). The Vulkan extension
  "should not be used in production applications" ([Khronos 2024a](record-sources-e-l.md#khronos2024a)).

### Gap to 2027–2030

GPU culling with two-phase occlusion is the published baseline on desktop and console; on mobile
sources differ ([Aaltonen 2023](record-sources.md#aaltonen2023), [Cao 2024](record-sources.md#cao2024)).
The engine culls on the CPU for up to 35 lists a frame, a cost that grows with objects × views
(inference). Work graphs are not a near-term dependency (inference of the research).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Compute culling into `multi_draw_indirect`, with a count where available | MDI on every native backend, emulated on Metal below 512 draws; count on Vulkan and DX12 only ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026)); on WebGPU, single indirect draws over a compacted buffer (two in [Haar and Aaltonen 2015](record-sources-e-l.md#haar2015), slide 53) | worst-case buffer sizes ([Kuth et al. 2024](record-sources-e-l.md#kuth2024)); a farthest-depth pyramid |
| 2. Mesh-shader path on native | `EXPERIMENTAL_MESH_SHADER` behind an unsafe token | experimental API; tuning differs by vendor; not in WebGPU |
| 3. Cluster hierarchy traversal on the GPU | one dispatch per level (portable), or persistent threads | persistent threads rely on scheduling "not defined by D3D or HLSL" ([Karis et al. 2021](record-sources-e-l.md#karis2021)); one queue, so no overlap on an async queue |

The maintainer decides.

## Bindless resources

### Today

- One bind group per material, five textures each with its own sampler (`pbr/bindings.rs:73-77`;
  ADR-0035); a material change breaks a batch (`objects.rs:74-80`). The surface shader uses seven
  bind groups of the eight the device asks for (`context.rs:300-310`); "at most four bind groups"
  is open (`devlog/roadmap/render-engine.md:62`).
- With every feature on, the forward pass already binds the 16 sampled textures the device allows
  (`docs/requirements/rendering/REQ-RND-087.md:77`). No binding arrays are used (search of
  `crates/`; inference from absence).

### State of the art

- The WebGPU proposal states the need: visibility buffers "handle the texturing of all objects at
  once", and ray tracing must reach the texture of any hit. Native APIs all have a path: D3D12
  descriptor heaps, Metal argument buffers tier 2, Vulkan descriptor indexing
  ([gpuweb 2026a](record-sources-e-l.md#gpuweb2026a)), and now `VK_EXT_descriptor_heap`
  ([Khronos 2024b](record-sources-e-l.md#khronos2024b)).
- A 2024 mobile talk draws each material separately, as "bindless is not yet supported on mobile
  devices" ([Cao 2024](record-sources.md#cao2024), slide 14); a 2023 one finds CPU-driven rendering
  still best for mainstream phones ([Aaltonen 2023](record-sources.md#aaltonen2023), p. 8).
- `wgpu` binding arrays "have never been bounds checks", and the bindless tracking issue lists GPU
  validation and mutable bind groups as open ([wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026)).
  WebGPU has drafts only: sized binding arrays ([gpuweb 2024](record-sources-e-l.md#gpuweb2024)) and a
  `GPUResourceTable` of at most 65,536 entries, last changed on 2026-12-17
  ([gpuweb 2026a](record-sources-e-l.md#gpuweb2026a)).

### Gap to 2027–2030

Every native API read has a bindless path; no browser ships one (inference of the research). The
engine is at the bindful limits already. Visibility buffers need bindless textures or
per-material passes ([above](#visibility-buffer-and-deferred-texturing)); the directions for
ray-traced hit shading and an in-engine path tracer list bindless, or a material table, as a
prerequisite (below). Bindless would serve all three (inference).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Native binding arrays now; per-material bind groups kept for WebGPU | `TEXTURE_BINDING_ARRAY`, non-uniform indexing, partially bound arrays | no bounds checks; 996 samplers per stage on Apple7, Apple8 and Mac2 ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026)) |
| 2. Wait for resource tables | the WebGPU draft and a `wgpu` draft PR ([wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026)) | the API is a draft and may change |
| 3. No bindless: an atlas or virtual texture as one binding | page management ([below](#virtual-texturing-and-virtualized-geometry)) | cost of the page system |

The maintainer decides.

## Ray-traced and hybrid lighting

### Today

- No hardware ray tracing. A grid of probes sends rays through a simplified copy of the scene in
  compute shaders (DDGI); ray queries "were never tried here"; moving objects neither block nor
  reflect indirect light (`docs/decisions/ADR-0006-light-and-frame.md:36-40`, `:111`). Reflections,
  ambient occlusion and contact shadows are screen-space ([frame page](record-frame.md#passes-in-frame-order),
  [indirect light page](record-indirect.md)).
- Lamps: 16 × 9 × 24 CPU clusters with lists of any length; each pixel evaluates every lamp in its
  list (`light_clusters.rs:14-18`, `:167-185`; `shaders/surface/shared.wgsl:443-494`). 1,024
  unshadowed point lights added 0.736 ms per frame (median of six path means) on an Apple M5,
  Metal, deferred, 1920×1080 (`devlog/measurements/2026-12-m5-lamps/README.md:5`, `:64-68`). The origin cited is
  Olsson, Billeter and Assarsson 2012 (`light_clusters.rs:4-6`).
- "Reflections and many lights with rays" is "Not started" (`devlog/roadmap/rendering-backlog.md:224`).

### State of the art

- **Resampling (ReSTIR).** Origin: ReSTIR DI, 3.4 million emissive triangles in 50 ms at 1920×1080
  with at most 8 rays per pixel on a Titan RTX ([Bitterli et al. 2020](record-sources.md#bitterli2020), Fig. 1, §6).
  Extended to indirect light ([Ouyang et al. 2021](record-sources-m-z.md#ouyang2021)), to whole paths
  ([Lin et al. 2022](record-sources-e-l.md#lin2022)) and, as Area ReSTIR, over each pixel's area and the lens, for antialiasing
  and depth of field ([Zhang et al. 2024](record-sources-m-z.md#zhang2024)). The 2026 revision of ReSTIR PT cuts the mean frame of
  four scenes from 35.73 to 13.04 ms by its speed-ups, or 15.53 ms with all changes, at 1920×1080 on an RTX 5880 Ada
  ([Lin et al. 2026](record-sources-e-l.md#lin2026), Table 1). One ray per pixel "may only be feasible on the highest-end systems" ([Wyman et al. 2023](record-sources-m-z.md#wyman2023), p. 2).
- **Radiance caches.** Neural, updates and queries about 2.6 ms at full HD ([Müller et al. 2021](record-sources-m-z.md#muller2021));
  hashed in world space, with a lock-buffer path where 64-bit atomics are missing
  ([NVIDIA 2026a](record-sources-m-z.md#nvidia2026a)); two-level, 1.932–3.124 ms in all on an RX 6900 XT
  ([Boissé et al. 2022](record-sources.md#boisse2022), Table 1). In a shipped game the hashed world cache takes 0.109–0.21 ms
  and all of its GI 1.7–2.11 ms (serial) on consoles and PC, as described in [Sousa 2025](record-sources-m-z.md#sousa2025) (PDF p. 32).
- **Hardware and software rays.** A shipped game marches screen space first, because on consoles
  "it is faster to raymarch than raytrace", then traces a coarse BVH, as described in
  [Leblanc and Conte 2025](record-sources-e-l.md#leblanc2025) (PDF p. 14). Sparse distance fields built in compute
  are a software alternative that needs its own radiance cache ([AMD 2025, Brixelizer](record-sources.md#amd2025-brixelizer)).
  On Apple family 9, intersection queries disable the hardware reorder stage
  ([Apple n.d.](record-sources.md#applend)).
- **Denoisers.** Origin: SVGF, 10 ms at 1920×1080 on a TITAN X (Pascal)
  ([Schied et al. 2017](record-sources-m-z.md#schied2017), §5). Hand-written denoisers now cost 0.40–3.25 ms
  (4.80 ms in SH mode) on an RTX 4080 at 1440p ([NVIDIA 2026b](record-sources-m-z.md#nvidia2026b)); vendor ML denoisers need
  albedos, normals, roughness and hit distance ([NVIDIA 2026c](record-sources-m-z.md#nvidia2026c)).
- **Many lights.** A 2025 talk keeps the clustered light grid, samples a few lights per pixel from
  it, traces one shadow ray per sample and denoises once: 5.51 ms for 941 area lights on screen in a
  demo at 1080p, 1 sample per pixel, on a PS5; it finds ReSTIR's reuse and per-frame light trees too
  costly for consoles ([Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025), slides 7, 9, 66). A mobile talk samples
  1–4 lights per small tile; its direct light costs 0.66 ms more than sun-only light on an Adreno 610
  at 745×360 in a test scene, 1.5 ms more with 50 local lights ([Lempiäinen 2025](record-sources-e-l.md#lempiainen2025), notes pp. 56-58).
  A 2024 paper builds its light tree in preprocessing ([Tokuyoshi et al. 2024](record-sources-m-z.md#tokuyoshi2024-light-sampling), §6); the
  stochastic form of lightcuts is from [Yuksel 2019](record-sources-m-z.md#yuksel2019).

### Gap to 2027–2030

On a console "we can do maybe 1 ray per pixel" ([Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025), slide 7).
The research expects two tiers: hardware rays with a world-space cache and a denoiser, and a non-RT
tier with software or screen-space tracing and stochastic light lists (inference of the research).
The engine has no ray query, world radiance cache or denoiser. Its clusters can stay as the source
of candidates; what would change is sampling per pixel in place of a loop over the list
(inference, from the two many-light talks above).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Stochastic sampling from the existing clusters, shadow maps per sample, a denoiser of our own | pixel shaders suffice ([Lempiäinen 2025](record-sources-e-l.md#lempiainen2025)), so core WebGPU should do (inference) | noise that needs TAA or a denoiser; shadow-map memory |
| 2. Hybrid tracing with inline ray queries (screen space, then a simplified BVH) and a hashed world cache | `EXPERIMENTAL_RAY_QUERY` (see the [table](#api-features-in-wgpu-and-webgpu)); bindless for hit shading | an experimental API that "may have major bugs" ([wgpu ray tracing doc 2026](record-sources-m-z.md#wgpu-ray-tracing-docs-2026)); Apple reorder stage off; native only |
| 3. Software tracing (distance field or voxels) for the non-RT tier | compute and storage buffers | no material data in the field; small gain when combined with hardware rays ([Boissé et al. 2022](record-sources.md#boisse2022), §4) |
| 4. Vendor ML denoisers behind one interface, native only | raw handles below `wgpu` ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026)); per-vendor licences | none works on WebGPU ([gpuweb 2026f](record-sources-e-l.md#gpuweb2026f)); platform limits |

The maintainer decides.

## Virtual texturing and virtualized geometry

### Today

- Meshes are split into chunks of at most 16,384 triangles by a median split, for culling only
  (`mesh.rs:374-413`; `crates/vibe-engine/src/render/state/scene_objects.rs:270-282`). There is no
  cluster hierarchy, no level of detail and no geometry streaming
  (`devlog/roadmap/render-engine.md:115`).
- Textures are bound whole, per material. Uploads to the GPU are spread over frames within a time
  budget (`crates/vibe-engine/src/render/setup.rs:232`, `:292-297`). No virtual texture or page
  table was found (search of `crates/vibe-renderer/src/`; inference from absence).

### State of the art

- **Virtualized geometry.** Clusters of about 128 triangles are grouped and simplified into a DAG;
  a view-dependent cut keeps the error under about a pixel; only needed clusters are streamed. One
  demo had 433 million input triangles; a frame rasterized 25 million, "consistent throughout the
  demo" ([Karis et al. 2021](record-sources-e-l.md#karis2021), slides 45, 67, 109, 144). The idea runs on mobile
  ([Cao 2024](record-sources.md#cao2024)) and on `wgpu` without streaming ([JMS55 2024](record-sources-e-l.md#jms552024)).
- **Open tools.** Data from an open cluster-LOD builder drew a 1.64-billion-triangle scene from an
  about 2 GB geometry pool on a GeForce 3050 in 16 ms rasterized, in a vendor sample
  ([Kapoulkine 2025](record-sources-e-l.md#kapoulkine2025)); the follow-up found 2 GB "not quite enough" on a 12 GB GPU, partly
  from bugs that raised cluster errors, and its author is "still not sure" about clustered LOD in
  general ([Kapoulkine 2026](record-sources-e-l.md#kapoulkine2026)). Vendor cluster acceleration structures are in drivers since
  30 January 2025 ([NVIDIA 2025](record-sources-m-z.md#nvidia2025)); `wgpu` reaches them only through raw handles ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026)).
- **Virtual texturing.** A page cache, an indirection texture and GPU feedback that the CPU reads
  "3 frames later" ([Etienne 2023](record-sources-e-l.md#etienne2023), p. 29); a virtual atlas also removes
  batching by texture ([Haar and Aaltonen 2015](record-sources-e-l.md#haar2015), slide 41). The origin
  cited in [Karis et al. 2021](record-sources-e-l.md#karis2021) is [Barrett 2008](record-sources.md#barrett2008). Hardware sparse textures are
  in neither `wgpu` nor WebGPU ([wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026),
  [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e)).
- **Gaussian splats.** Since 2023 a scene captured in photos can be 1–5 million anisotropic 3D
  Gaussians, sorted per tile and alpha-blended: 134–154 fps on an A6000 and 411–734 MB after 30K iterations (means per data set; 160–197 fps, 270–523 MB after 7K),
  with popping and artefacts where views are sparse ([Kerbl et al. 2023](record-sources-e-l.md#kerbl2023),
  §1, Table 1, §7.4). Light is baked into the colours, with no materials, animation or collision,
  so in this engine splats could only sit beside meshes (inference, from the representation).

### Gap to 2027–2030

Cluster hierarchies with streaming are shipped on console, PC and mobile and have open tools;
software virtual texturing needs no sparse-resource API (inference of the research). The engine has
neither, so the size of a scene is bounded by GPU memory (inference).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Cluster LOD hierarchy with streaming, drawn through indirect draws | GPU-driven culling ([above](#gpu-driven-rendering)); an existing builder ([Kapoulkine 2025](record-sources-e-l.md#kapoulkine2025)); runs on WebGPU (inference) | pool sizes and the error metric drive streaming ([Kapoulkine 2026](record-sources-e-l.md#kapoulkine2026)) |
| 2. Option 1 with a compute rasterizer or mesh shaders on native | 64-bit atomics or mesh shaders | 64-bit atomics are not on Apple7-class GPUs ([table](#api-features-in-wgpu-and-webgpu)); mesh shaders are an experimental API |
| 3. Software virtual texturing | indirection texture, page cache, feedback readback; core WebGPU only (inference of the research) | feedback read back by the CPU "3 frames later" ([Etienne 2023](record-sources-e-l.md#etienne2023), p. 29); filtering across page borders is not covered by the sources read |

The maintainer decides.

## Temporal upscaling and frame generation

### Today

- TAA runs at render size on HDR light, before exposure and tone mapping (ADR-0006 section 5), with
  Halton(2, 3) jitter of 16 phases, in another order in each round (`sample_place` and `get_jitter_offset` in `taa/jitter.rs`; `crates/vibe-engine/src/render/state.rs:365-379`).
  Its history is dropped after a pause (`pass/temporal_pass.rs:189-200`). Motion vectors are
  Rg32Float from unjittered matrices (`pass/motion_vectors_pass.rs:40`;
  `crates/vibe-engine/src/render/state.rs:466-472`). Depth is standard (`pass/gbuffer_pass.rs:135`).
  Adapting exposure writes a buffer, but after TAA (`pipeline_builder/post.rs:130-141`).
- There is no upscaler: `scale` resamples linearly (`pass/scale_pass.rs:27-49`). The texture LOD
  bias is 0, and its comment says temporal upscaling "needs log2 of the render scale"
  (`crates/vibe-engine/src/render/extraction.rs:206-212`). The study of temporal upscaling is a
  proposal (`devlog/research/study-temporal-upscaling.md:5`). No reactive mask and no camera-cut
  flag were found (search of `crates/`; inference from absence). See also the
  [post-processing page](record-post.md).

### State of the art

- **Origin.** TAA is "temporally-amortized supersampling"; temporal upsampling extends it to "a
  fraction of a sample per pixel". In one engine on an RTX 2080 Ti, TAA took 0.14–0.52 ms and TAAU
  (2× per axis) 0.15–0.50 ms, for outputs of 1080p to 4K ([Yang et al. 2020](record-sources-m-z.md#yang2020), Table 1).
- **Inputs.** Every vendor upscaler takes jittered colour and motion vectors; depth and exposure are
  inputs or options, with automatic exposure as the alternative, and each accepts a mask for pixels
  with unreliable history ([NVIDIA 2026d](record-sources-m-z.md#nvidia2026d), [AMD 2026b](record-sources.md#amd2026b),
  [Intel 2026](record-sources-e-l.md#intel2026-xess-sdk), [Apple 2026a](record-sources.md#apple2026a)). One asks
  for "at least 16 jitter phases (32 or more is preferred)" and a negative LOD bias
  ([NVIDIA 2026d](record-sources-m-z.md#nvidia2026d)); denoising upscalers add albedos, normals, roughness
  and hit distance ([Apple 2026a](record-sources.md#apple2026a)).
- **Costs.** In Performance mode to 1080p: 0.60–3.96 ms on an RTX 3060 by model preset (1.45 ms for
  presets J and K), timed by a command-line tool without a renderer ([NVIDIA 2026d](record-sources-m-z.md#nvidia2026d), §2.4), and
  352 µs on an RX 9070 XT ([AMD 2026b](record-sources.md#amd2026b)). Frame generation at 2× costs 1.35 ms at 1080p on an
  RTX 4090 and needs an RTX 40-series GPU or newer ([NVIDIA 2026e](record-sources-m-z.md#nvidia2026e)).
- **Licences.** NVIDIA: "non-exclusive, non-transferable ... without the right to sublicense"
  ([NVIDIA 2026f](record-sources-m-z.md#nvidia2026f)). AMD SDK 2.4.0: binary-only by default, with MIT
  files that include the analytic upscaler and frame generation, and no source of the ML upscaler
  ([AMD 2026b](record-sources.md#amd2026b)); the older SDK 1.1.4 is all MIT
  ([AMD 2025, Brixelizer](record-sources.md#amd2025-brixelizer)). Intel: "binary form only", without modification
  ([Intel 2026](record-sources-e-l.md#intel2026-xess-sdk)). The terms of MetalFX were not read.
- **Own neural upscalers.** A console vendor's upscaler gave the analytic parts of TAA back to
  closed-form code and predicts filter weights ([Craig 2026](record-sources.md#craig2026)). ML
  super-resolution and frame generation "make their way into real-time pipelines"
  ([Tatarchuk 2025](record-sources-m-z.md#tatarchuk2025)). For the web, a gpuweb tracking issue opened
  on 2026-11-04; nothing is specified ([gpuweb 2026f](record-sources-e-l.md#gpuweb2026f)).

### Gap to 2027–2030

On one console, 2.5× upscales "proved more common than expected", and 3× is "the direction games are moving"
([Craig 2026](record-sources.md#craig2026)). The engine resolves TAA at render size and has no
upscaler. Of the shared inputs it has jittered colour, depth and unjittered motion vectors. It
lacks the preferred number of jitter phases for one vendor (16 against 32), a negative LOD bias, a
reactive mask, a reset flag, exposure before the resolve, and reversed depth (inference, comparing
the lists above).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. An analytic TAAU of our own: the portable baseline and the yardstick for vendor upscalers | the inputs above; the study of #275 | quality not measured yet (`devlog/research/study-temporal-upscaling.md:5`) |
| 2. Vendor upscalers behind one interface, native only | raw device, queue and texture handles below `wgpu` | binary-only licences without modification, except AMD's analytic upscaler (MIT); some Windows-only; none on WebGPU |
| 3. A neural upscaler of our own, in compute | cooperative matrix (Metal and Vulkan only, see the [table](#api-features-in-wgpu-and-webgpu)) | a training pipeline and a data set ([Craig 2026](record-sources.md#craig2026)) |
| 4. Frame generation through vendor SDKs only | option 1 or 2 first (inference of the research) | added latency ([NVIDIA 2026e](record-sources-m-z.md#nvidia2026e)) |

The maintainer decides.

## A path-traced reference

### Today

- The tool `vibe-reference` draws the same scene with the engine and with an external offline path
  tracer, which it starts with a script (`tools/reference/src/cycles.rs:1-11`), and reports
  brightness, mean difference, FLIP and squared error (`tools/reference/README.md:3`, `:44-50`;
  REQ-RND-019, Implemented). The path tracer is first checked on scenes that can be calculated by
  hand, within 0.5 % (`tools/reference/README.md:56-58`); FLIP follows the published code
  (`tools/reference/src/flip.rs:1-11`). Flicker is not measured: "each frame is judged alone"
  (`tools/reference/README.md:27`). There is no path tracer inside the engine.

### State of the art

- **Origin.** A reference path tracer inside the engine: simple and unbiased, built from the
  rasterizer's own matrices, with split-view comparison and float32 accumulation
  ([Boksansky and Marrs 2021](record-sources.md#boksansky2021)).
- **Advice.** "Start with a simple ground-truth Monte Carlo path tracer … it needs to run in the
  same code, on the same scenes … Compare to ground truth. Frequently."
  ([Wyman et al. 2023](record-sources-m-z.md#wyman2023)). A shipped game began its ReSTIR work with a
  ground-truth path tracer and split-screen accumulation, as described in
  [Kozlowski and De Francesco 2023](record-sources-e-l.md#kozlowski2023); a 2026 talk asks for "full
  material feature parity" ([Olejnik 2026](record-sources-m-z.md#olejnik2026)).
- **Metrics.** FLIP for stills ([Andersson et al. 2020](record-sources.md#andersson2020));
  ColorVideoVDP for "spatial and temporal aspects of vision"
  ([Mantiuk et al. 2024](record-sources-m-z.md#mantiuk2024)), trained on streaming and display
  distortions, not ghosting (inference of the research).

### Gap to 2027–2030

The engine already has the external form, which guards against bugs that two in-engine paths
would share (inference of the research). It lacks a reference in the same code on the same scenes,
which the sources recommend for tuning ray-traced effects, and a temporal metric (inference).

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Keep the external reference; add a temporal metric | a video metric checked on our artefacts | the scene and material mapping must follow every material change |
| 2. Compute-only path tracer with its own BVH in WGSL | bindless or a material table; float32 accumulation | slow; a second BVH to keep in sync (inference of the research) |
| 3. Path tracer on `wgpu` ray queries, sharing acceleration structures with real-time rays | `EXPERIMENTAL_RAY_QUERY`; bindless | experimental API; no vertex-position return on Metal ([wgpu trunk 2026](record-sources-m-z.md#wgpu-trunk-sources-2026)) |

The maintainer decides.

## Render graphs

### Today

The [frame page](record-frame.md#where-the-code-does-less-than-the-design) describes the graph:
passes declare reads and writes and are sorted with Kahn's algorithm (`graph/compiler.rs:258-325`);
every added pass is kept (`:411-519`); lifetimes are recorded, but each transient gets its own
texture, "simple 1:1 mapping for now" (`:454-478`); textures are pooled across frames
(`graph/executor.rs:526-760`); there is no barrier code, and one encoder per frame (`:186-202`).
History is not a graph resource, and a resize makes most nodes again
(`pipeline_builder/frame.rs:75-112`), against `docs/rendering/design.md:184-188`.

### State of the art

- **Origin.** A frame graph with setup, compile (cull, lifetimes, greedy allocation) and execute,
  with async compute opt-in per pass. Aliasing cut memory at 4K on DX12 PC from 1042 MB to 472 MB
  ([O'Donnell 2017](record-sources-m-z.md#odonnell2017)).
- **Later.** "You lose ~5% on aliasing barriers and discards" on PC drivers, and automatic queue
  scheduling "is an area of ongoing research" ([Wihlidal 2018](record-sources-m-z.md#wihlidal2018)).
  Barrier generation and aliasing in a vendor SDK ([AMD 2022](record-sources.md#amd2022)) and in a
  2024 talk on Vulkan, with cross-queue semaphores ([Gaule 2024](record-sources-e-l.md#gaule2024)).
  On tile GPUs render targets stay in tile memory ([Aaltonen 2023](record-sources.md#aaltonen2023)).
- **Limits of `wgpu`.** One queue, and a multi-queue RFC is open
  ([wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026)). `wgpu` tracks resource states itself; no
  placed-resource or heap-aliasing API was found in the v27–v31 changelog sections read, not
  exhaustively ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026); inference of the
  research). Transient attachments exist ([gpuweb 2026d](record-sources-e-l.md#gpuweb2026d)).

### Gap to 2027–2030

On `wgpu` a graph can still give pass culling, reuse of whole textures by lifetime, transient
attachments on tile GPUs, and readiness for several queues; memory aliasing as in
[O'Donnell 2017](record-sources-m-z.md#odonnell2017) is out of reach (inference of the research). The
engine has none of the first three. The rebuild on every configuration change, with a new pool
after each (`crates/vibe-engine/src/render/state.rs:276-316`, `:579`), has not been measured.

### Directions

| Option | Prerequisites | Risks |
|---|---|---|
| 1. Complete the thin graph: cull unused passes, reuse textures by lifetime, mark tile-local attachments transient | `TRANSIENT_ATTACHMENT`; the lifetimes already recorded | smaller savings than with aliasing (inference) |
| 2. Option 1 plus queue annotations, a no-op until `wgpu` has several queues | the multi-queue RFC | scheduling heuristics are hard ([Wihlidal 2018](record-sources-m-z.md#wihlidal2018)) |
| 3. A native escape hatch through `wgpu-hal` for aliasing and async compute | raw Vulkan, Metal and D3D12 code | loses portability and WebGPU |

The maintainer decides.

## API features in wgpu and WebGPU

`wgpu` 31.0.1 was released on 2026-12-04 ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026)).
The engine asks for none of the features below (`context.rs:319-322`). Where the `wgpu`
documentation and its code or changelog disagree, both sides are given.

| Feature | `wgpu` native | WebGPU in browsers | Sources |
|---|---|---|---|
| Multi-draw indirect, fixed count | Available wherever indirect execution is, since v27.0.0 (2025-10-01). Emulated on Metal; from v31.0.0, 512 or more draws use GPU indirect command buffers | Core has single indirect draws only. Chrome 131 has a non-standard experiment behind a flag; the standard proposal is open (last comments 2026-04-16) | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [Beaufort n.d.](record-sources.md#beaufortnd), [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e) |
| Indirect draw count | `MULTI_DRAW_INDIRECT_COUNT`: DX12, Vulkan 1.2+; not set by the Metal backend | Not available; issue open since 2021-01-19 | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu-hal 2026](record-sources-m-z.md#wgpu-hal-adapters-2026), [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e) |
| Mesh and task shaders | `EXPERIMENTAL_MESH_SHADER`, unsafe token since v27.0.0. Changelog: Vulkan in v28.0.0 (2025-12-17); Metal "full support ... including in WGSL" and DX12 in v30.0.0 (2026-07-01). **Conflict:** the `features.rs` doc comment and docs.rs (v31.0.1) list Vulkan, DX12 and Metal but still say "Naga is only supported on vulkan" | Not in the spec; issue open since 2022-06-07; a `wgpu` mesh-shader contributor wrote on 2026-06-27 "I wouldn't expect it to arrive anytime soon" | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026), [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e) |
| 64-bit atomics | Min/max on Vulkan, DX12 SM 6.6+, Metal MSL 2.4+; on Metal only Apple9, or Apple8 that is also Mac2. All operations: Vulkan and DX12. Texture min/max: Vulkan, DX12, Metal on Apple8 macOS or Apple9+; back on M2 Macs in v31.0.0. **Conflict:** the v22.0.0 changelog says min/max are the only 64-bit atomics on Metal "as of 3.1"; Apple's tables (2026-10-23) give the full set from Apple9 | `atomic-vec2u-min-max`, storage buffers only, merged 2026-10-30; shipped in Chrome per the post of 2026-12-15 | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu-hal 2026](record-sources-m-z.md#wgpu-hal-adapters-2026), [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [Apple 2026b](record-sources.md#apple2026b), [gpuweb 2026c](record-sources-e-l.md#gpuweb2026c), [Beaufort 2026](record-sources.md#beaufort2026) |
| Subgroups | `SUBGROUP` on Vulkan, DX12, Metal, WebGPU; from v31.0.0 the WebGPU backend reports it when the browser does | In the spec, with size control; Chrome 134 (post of 2025-02-26). Other browsers not checked | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [gpuweb 2026g](record-sources-e-l.md#gpuweb2026g), [Beaufort 2026](record-sources.md#beaufort2026) |
| Binding arrays (bindless) | Native only; not bounds-checked (issue of 2025-12-02, open). **Conflicts:** the docs give `BUFFER_BINDING_ARRAY` as Vulkan only, the v30.0.0 changelog added Metal; the docs give `PARTIALLY_BOUND_BINDING_ARRAY` as Vulkan and DX12, the Metal backend also sets it (MSL 3.0, argument buffers tier 2) | Not in the spec. Drafts: sized binding arrays (2024-10-25) and resource tables (last edit 2026-12-17) | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu-hal 2026](record-sources-m-z.md#wgpu-hal-adapters-2026), [wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026), [gpuweb 2024](record-sources-e-l.md#gpuweb2024), [gpuweb 2026a](record-sources-e-l.md#gpuweb2026a) |
| Ray queries | `EXPERIMENTAL_RAY_QUERY`, experimental, native only. Metal acceleration structures in v29.0.0 (2026-03-18); a guard against invalid ray-query calls on Metal in v30. The v31.0.1 source sets it on DX12 (tier 1.1, SM 6.5) and Metal (macOS 15+); trunk adds an MSL 2.4 check. **Conflict:** the `features.rs` doc comment and docs.rs still say "Supported platforms: Vulkan". Partial rebuilds are unsupported. Not tried on the engine's machines (`docs/decisions/ADR-0006-light-and-frame.md:40`) | Not in the spec. Issues for acceleration structures and `rayQuery` opened 2026-10-13, with draft proposals for compute and fragment shaders | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [wgpu-hal 2026](record-sources-m-z.md#wgpu-hal-adapters-2026), [wgpu trunk 2026](record-sources-m-z.md#wgpu-trunk-sources-2026), [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026), [wgpu ray tracing doc 2026](record-sources-m-z.md#wgpu-ray-tracing-docs-2026), [gpuweb 2026h](record-sources-e-l.md#gpuweb2026h) |
| Ray tracing pipelines | `EXPERIMENTAL_RAY_TRACING_PIPELINES` since v31.0.0; defined in the Vulkan backend only (inference of the research, from trunk). Invocation reorder "only supported with the SPIR-V backend"; Metal has no vertex return and no reorder | The ray-query draft covers compute and fragment shaders, no pipelines | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [wgpu trunk 2026](record-sources-m-z.md#wgpu-trunk-sources-2026), [gpuweb 2026h](record-sources-e-l.md#gpuweb2026h) |
| Cooperative matrix | `EXPERIMENTAL_COOPERATIVE_MATRIX`: Metal (MSL 2.3+, Apple7+ or Mac2+), Vulkan | Not covered by the sources read | [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026) |
| Primitive index | `PRIMITIVE_INDEX` since v29, before that `SHADER_PRIMITIVE_INDEX` (all backends from v0.15) | In the spec; listed for Chrome 142 | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [gpuweb 2026g](record-sources-e-l.md#gpuweb2026g), [Beaufort 2026](record-sources.md#beaufort2026) |
| Transient attachments | `TRANSIENT_ATTACHMENT`, Vulkan and Metal since v28.0.0, renamed in v30.0.0 | Proposal merged; listed for Chrome 146 | [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), [gpuweb 2026d](record-sources-e-l.md#gpuweb2026d), [Beaufort 2026](record-sources.md#beaufort2026) |
| Several queues (async compute) | One queue. RFC opened 2026-01-08, still open; unreleased trunk adds queue families | Not in the spec; issues last updated 2024-04-30 | [wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026), [wgpu unreleased 2026](record-sources-m-z.md#wgpu-unreleased-2026), [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e) |
| Sparse or tiled resources | None in `features.rs` v31.0.1 | Not in the spec; investigation open since 2019 | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [gpuweb 2026e](record-sources-e-l.md#gpuweb2026e) |
| Work graphs | None in v31 | Not in the spec; no proposal | [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026), [gpuweb 2026b](record-sources-e-l.md#gpuweb2026b) |

Beyond compute, storage buffers and single indirect draws, only subgroups, 64-bit atomic min/max,
primitive index and transient attachments reach a browser; the rest is native-only or experimental
(inference, from the table).
