# Renderer Record

This record describes how the renderer draws a frame, pass by pass and feature by feature, and sets
each technique against current research. It was read from the code of `develop` at commit `6f12e7e`
on 22 December 2026 and asked for in #1237. Its purpose is to let rendering decisions be judged
against what the engine has to match in 2027–2030, not against what fits today's code.

The record proposes; it does not decide. Every research section ends with options and their costs,
and the maintainer chooses which of them become issues.

## How to read a feature

Each feature on the pages below has the same parts:

| Part | What it says |
|---|---|
| How it works | The algorithm as the code has it, with `file:line` references |
| Defaults and settings | The setting that turns it on, its code default, the default of a new project and the quality tiers |
| Inputs, outputs and limits | Textures and buffers with their formats and sizes, bindings and hard limits |
| Requirements and decisions | The REQ and ADR records behind it |
| Tests and measured costs | The tests that cover it, and measured times with the machine and the date; "no measurement" where there is none |
| Known limits | What it cannot do, and where code and documents disagree |
| Research | The technique and the year of its origin, the state of the art, the gap to 2027–2030, and directions |

References are relative to `crates/vibe-renderer/src/` unless they start with `crates/`, `docs/` or
`devlog/`. A statement marked "(inference)" is a conclusion of the record, not a fact read from the
code or from a source.

## Sources

Every source cited was read for this record, in full or in part, and the
[sources page](record-sources.md) says which. Numbers about other work come from those sources, with
the place in them. Documents that could not be read are listed there too, and no statement rests on
them. Following CONTRIBUTING 6.4, techniques are described by what they do, and a source whose title
names another engine is cited by its authors and year only.

## Pages

| Page | What it covers |
|---|---|
| [The Frame and Its Passes](record-frame.md) | The frame graph, the order of the passes, diagrams for each surface mode, resources and formats |
| [Surfaces](record-surfaces.md) | Culling and draws, depth pre-pass, G-buffer, motion vectors, depth pyramid |
| [Lighting the Surfaces](record-surface-light.md) | Deferred and forward lighting, light clusters, the surface shader and its bindings |
| [Shading and Materials](record-shading.md) | The specular and diffuse BRDF, the material model, the BRDF table |
| [Lights and Units](record-lights.md) | Light types, falloff, units and the missing area lights |
| [Shadows](record-shadows.md) | Sun cascades, lamp shadows, contact shadows |
| [Sky and Light from the Sky](record-sky.md) | Atmosphere tables, HDR sky pictures, image-based light, the sky background |
| [Air and Fog](record-air-fog.md) | Aerial perspective and height fog |
| [Indirect Light](record-indirect.md) | Probe light and the light of probe volumes |
| [Reflections and Occlusion](record-reflections.md) | Reflection probes, how indirect light is combined, SSAO, SSR |
| [Transparent Objects](record-transparency.md) | Sorted blending and thin glass |
| [Sprites and Text](record-2d-text.md) | Sprites, pixel art, fixed views, text in the world and on screen, menu boxes |
| [Post-Processing in HDR](record-post.md) | TAA, scaling, exposure, local exposure, bloom, debug views |
| [Tone Mapping and the Display](record-display.md) | Tone curves, FXAA, the swapchain and HDR output |
| [The Architecture as a Whole](record-architecture.md) | Visibility buffer, GPU-driven drawing, bindless, ray tracing, virtual texturing and geometry, upscaling, the path-traced reference, render graphs, API features |
| [Sources](record-sources.md), [E to L](record-sources-e-l.md) and [M to Z](record-sources-m-z.md) | Every source, read in full or in part |
| [Sources Not Read](record-unread.md) | Documents that could not be read, for the maintainer to supply |

Decals (#818) and the hiding of texture repeats (#765) are reviewed separately, in the
[review of texture repeats and decals](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/review-texture-repeats-and-decals.md).

## At a glance

| Feature | Technique today | Origin (year) | State of the art | Gap to 2027–2030 |
|---|---|---|---|---|
| [Culling and draw submission](record-surfaces.md#culling-and-draw-submission) | CPU frustum tests per chunk, for up to 35 lists a frame | Not stated; the code cites Arvo 1990 (not read) | GPU culling and indirect draws; culling gained 5 % net in a hard scene on a 2026 headset | CPU tests per chunk likely the bottleneck as scenes grow (inference); not measured |
| [Depth pre-pass](record-surfaces.md#depth-pre-pass) | Depth pre-pass with standard depth | Not stated | Of little help on tile-based GPUs; a float depth buffer with reversed Z recommended | Standard depth, near 0.1 and far 1000, loses precision far away (inference) |
| [G-buffer](record-surfaces.md#g-buffer) | Deferred G-buffer with octahedral normals | 1988, 1990; octahedral normals 2014 | Compact 2024 mobile layout with material IDs; on-chip G-buffers on tile GPUs | 28 against 12 bytes per pixel (inference); one shading model, no ID, no on-chip path on WebGPU |
| [Motion vectors](record-surfaces.md#motion-vectors) | Camera motion from depth, stored vectors for moving objects only (inference) | 2007; the split as in a 2020 survey | Upscalers ask for vectors of all objects, at least 16 jitter phases (32 or more preferred), reactive masks | No vectors for blended objects, 16 phases, no reactive mask, standard depth |
| [Depth pyramid (Hi-Z)](record-surfaces.md#depth-pyramid-hi-z) | Hierarchical Z pyramid, without a farthest-depth version | 1993 | Built in 0.06 ms at 1080p on a 2015 console, from its depth metadata; single-dispatch downsamplers | 0.71 to 0.84 ms against that 0.06 ms; no farthest-depth pyramid |
| [Deferred lighting](record-surface-light.md#deferred-lighting) | Full-screen light pass over the G-buffer | 1988, 1990 | Chosen by a 2024 mobile renderer; one-pass tile-memory versions where the API allows | The surface goes through memory every frame; tile memory could avoid it (inference) |
| [Forward lighting](record-surface-light.md#forward-lighting) | Forward shading from clustered light lists | 2011, 2012 | A 2024 mobile renderer left it for deferred; a 2016 design added a thin G-buffer | Slower than deferred in Sponza on both machines; kept as the alternative |
| [Light culling (clusters)](record-surface-light.md#light-culling-clusters) | Logarithmic clusters on the CPU, close to the 2016 design (inference) | 2011 (tiles), 2012 (clusters), 2016 | GPU froxel grids, stochastic light picking per tile, ray-traced shadowed area lights | Unshadowed lamps, grid rebuilt on the CPU; 2025 work shades shadowed area lights (inference) |
| [The specular BRDF](record-shading.md#the-specular-brdf) | GGX, height-correlated Smith, Schlick, multiple-scattering compensation (inference) | 2007, 2014, 2019; Schlick 1994 (not read) | Furnace-passing lobes, metal edge tint, anisotropy, retroreflection in OpenPBR and glTF | Lacks anisotropy, metal edge colour and dielectric specular controls (inference) |
| [The diffuse BRDF](record-shading.md#the-diffuse-brdf) | Lambert weighted by 1 − E, non-reciprocal form (inference) | Lambert: not stated; 1 − E weighting 2019 | EON (2025), an energy-preserving Oren-Nayar, chosen by OpenPBR, drafted in glTF | No energy-preserving diffuse roughness; cannot hold or import it (inference) |
| [The material model and its textures](record-shading.md#the-material-model-and-its-textures) | Metalness model of glTF 2.0, plus emissive strength and transmission | 2012 | OpenPBR 1.1 with 41 parameters; ratified glTF extensions; neural materials and textures | Specular, IOR, coat, sheen, anisotropy, volume, iridescence and layering expected (inference) |
| [The BRDF table (LUT)](record-shading.md#the-brdf-table-lut) | Precomputed split-sum table, also read as single-scattering albedo | 2013 (named by the code, not read) | 32 × 32 called sufficient for the albedo (2017); fits replace tables; new lobes bring tables | 64 times the entries one source calls sufficient for the albedo; more lobes need more tables (inference) |
| [Light types and units](record-lights.md#light-types-and-units) | Punctual lights in photometric units; no area lights | 2014 (units); falloff and cone not stated | LTC area lights, stochastic area-light shadows, glTF and OpenPBR units | Area lights with soft shadows expected; falloff window differs from glTF's (inference) |
| [Sun shadows (cascaded maps)](record-shadows.md#sun-shadows-cascaded-maps) | Cascades with a practical split, padded fit, PCF and a cache of still casters | 1978; cascades 2007; PCF 1987 (credited, not read) | Cached cascades with far maps, virtual paged maps, PCSS; the sun mostly stays on maps (inference) | Reach of 50 m (500 m Ultra) against 256 km²; no hardening near casters (inference) |
| [Lamp shadows (shared maps)](record-shadows.md#lamp-shadows-shared-maps) | Six cube faces per point light in shared maps | 1978 | Cached atlases with update budgets, virtual pages, light ranking, traced lamp shadows | Stops at 4 point lights; still lamps redrawn every frame; one resolution (inference) |
| [Contact shadows](record-shadows.md#contact-shadows) | Screen-space march towards the sun in the depth texture | Not found; earliest read: a 2023 talk and blog post on a 2019 game | Wave-aligned marches with edge-aware depth, 0.19 ms for 60 samples at 1440p on a PlayStation 5 (2023) | Nearest texel and sun only (inference); cost unknown |
| [The sky and its atmosphere tables](record-sky.md#the-sky-and-its-atmosphere-tables) | The 2020 medium and sizes; tables drawn once, the cube on change (inference) | 2008; 2020 | Per-frame tables in 0.17 ms, sky and air 0.31 ms in all (2020); no successor found in 2022–2026 | Moving sun about 8.5 ms more on the M5 (inference); viewer fixed at 10 m; no shadowed air |
| [HDR sky pictures](record-sky.md#hdr-sky-pictures) | Equirectangular HDR pictures in half floats, calibrated by illuminance | 1997, 1998; sun as a light 2004 | Calibrated captures; the sun cut out as a shadowed light; BC6H; learned skies | The 65504 clamp drops the sun; no shadow from it; 8× BC6H size (inference) |
| [Light from the sky (image-based light)](record-sky.md#light-from-the-sky-image-based-light) | Split sum: prefiltered cube mips times a BRDF table | 2013 | Fast two-pass cube filters, SH irradiance, cone occlusion, multiple-scattering compensation | No quick follow of a moving sun, no multiple-scattering compensation, little sky occlusion (inference) |
| [The sky background (skybox pass)](record-sky.md#the-sky-background-skybox-pass) | Sky-view table drawn from 10 m on change, sun disc added | 2020 | No later sky-view method found; sun, moon and stars drawn into reflection cubes | Per-frame view from the camera's height and from space (inference); no sun disc in reflections |
| [Aerial perspective (air volume)](record-air-fog.md#aerial-perspective-air-volume) | Froxel volume filled from the sky tables, optical depth per channel | 2014, 2015; 2020 | Shadowed air marched with jitter and temporal smoothing; blue-noise masks | Shadowed air; one medium for air, fog, particles and transparent surfaces (inference) |
| [Fog](record-air-fog.md#fog) | Analytic, unshadowed height fog in closed form | 2006 (cited by the repo, not read); Quílez 2010 | Shadowed froxel fog lit by local lights; a 2026 talk calls its froxel fog "pretty much standard" | Shadowed, varying froxel fog with reprojection, local volumes, shadows from media (inference) |
| [Probe light](record-indirect.md#probe-light) | DDGI: ray-updated probes with octahedral irradiance and distance | 2019; extensions 2021 | Probes as a cache under finer gathers; radiance caches, surfels, cascades | No adaptive hysteresis, ray budgets or moving objects; probes are the only diffuse indirect (inference) |
| [Light of probe volumes per pixel](record-indirect.md#light-of-probe-volumes-per-pixel) | Linear blend of volumes, densest first, then upsampled | 2021; the upsample's origin not stated | Gathers at reduced resolution; RGB9E5 preferred over R11G11B10F | 2.58 ms without rays, more than all the GI of a shipped system (about 1.7–2.11 ms) (inference; other machines) |
| [Reflection probes](record-reflections.md#reflection-probes) | Box-projected cube maps prefiltered for GGX with the split sum | 2012; 2004 (sphere); 2013 | Dominant direction, distance-based roughness, normalisation, relighting stored probes | Whole sides redrawn on light change; no distance-based roughness or dominant direction (inference) |
| [How indirect light is combined](record-reflections.md#how-indirect-light-is-combined-in-the-surface-shader) | Screen reflections, local probes smallest first, distant probe; minimum of two AOs | 2014; AO on ambient light 2007 | Specular occlusion from AO, roughness and view; cone-based occlusion | Diffuse AO on indirect specular, below 2014 shipped practice (inference) |
| [Ambient occlusion](record-reflections.md#ambient-occlusion) | GTAO with a visibility bitmask | 2007, 2008, 2016, 2023 | GTAO at 0.5 ms on a PS4 at 1080p (half-resolution buffer) with temporal reuse; the bitmask adds directional light and a bounce | At the 2023 method; no directional or specular occlusion, no temporal reuse (inference) |
| [Screen-space reflections](record-reflections.md#screen-space-reflections) | Linear march with binary refinement, cone over filtered scene mips | 2011; 2014 | Hierarchical min-Z tracing, stochastic GGX rays; screen march then BVH rays | Rough reflections fade above 0.5; pyramid not walked hierarchically (inference) |
| [Transparent objects](record-transparency.md#transparent-objects-1) | Sorted back to front with OVER; three draws for coloured transmission | 1984 (as cited, not read); 2016 | Weighted, moment, wavelet and voxel OIT; voxel OIT used in a studio's production (2025) | Voxel OIT within about 0.6 ms of a path without OIT (4.967 against 4.4 ms, 4K, PS5); shadows from transparent casters; approximate refraction |
| [Sprites](record-2d-text.md#sprites) | Instanced quads batched by texture; integer scaling of pixel art | Not stated (practice) | Atlases on the web; wobble-free pixel-art filters; 2D light maps and radiance cascades | No 2D lights with normal maps (inference); wobble in other windows; 3.4 to 4 ms CPU for 50,000 sprites |
| [Text in the world](record-2d-text.md#text-in-the-world) | Single-channel distance fields for glyphs | 2007 | Multi-channel fields; curves in the fragment shader, free since 2026; analytic coverage | Rounded corners; ~20 ms stall for 30 new characters |
| [Text on screen](record-2d-text.md#text-on-screen) | Prerendered glyph atlases | Not stated (no single origin paper) | Curve and coverage methods; GPU vector renderers and stroke expansion on wgpu | A GPU vector path for UI and colour glyphs (inference) |
| [Menu boxes](record-2d-text.md#menu-boxes) | Instanced quads with the signed distance of a rounded rectangle and a one-pixel edge ramp, drawn after the graph | Distance-to-coverage ramp 2007; the rounded-box formula undated | Instanced distance-field rectangles with closed-form blurred shadows (2023); feathered tessellation; analytic coverage of paths | No shadows, gradients or pictures; ramp not scaled by derivatives (inference) |
| [Temporal smoothing (TAA)](record-post.md#temporal-smoothing-taa) | Halton jitter, reprojection, YCoCg and variance clipping, Catmull-Rom history | 2014–2016 | k-DOP clipping, learned resolves, vendor resolves with masks and sharpening | No disocclusion test, reactive mask, anti-flicker term or sharpening (inference) |
| [Depth of field](record-post.md#depth-of-field) | Gather in rings at half size in two layers, exact discs drawn for bright points, before the smoothing | 2014 (tiles, two layers) | Rays for hidden edges in a hybrid method (2020) | What a near thing hides is filled in; glass has no distance |
| [Scale to the display size](record-post.md#scale-to-the-display-size) | Bilinear resample in linear HDR; nearest pixel for a fixed view | Not stated (bilinear); 1988 (filter trade-offs) | Edge-adaptive spatial upscalers with sharpening, mostly after tone mapping (2021–2024) | No edge-adaptive filter or sharpening; shows only below render scale 1 (inference) |
| [Automatic exposure](record-post.md#automatic-exposure) | Histogram metering, EV100 with K = 12.5 | 2014 | Metering mainly illuminance (2021); subgroups could reduce the atomics | Metering that does not darken scenes of bright albedo (inference) |
| [Local exposure](record-post.md#local-exposure) | Bilateral grid compressing the base of log luminance, after the 2021 design | 2002, 2007; 2021 | Grid with 60 % wide Gaussian against halos (2021); exposure fusion | 15 % instead of 60 % wide share and a smaller blur, behind its halos (inference) |
| [Bloom](record-post.md#bloom) | Pyramid without threshold, 3 × 3 tent up, a weight per level for the width a scene sets | 2014; 1995 (spread function); 2013 (weight) | 2022 description repeats the 2014 method; mip bloom cheaper than a compute bloom on one tile GPU (2026) | No shaped spread function, glare or lens flare (inference) |
| [Debug views](record-post.md#debug-views) | Seven views drawn in place of the picture | 2005 (pipeline debugging framework); single views are practice | No 2022–2026 paper; frame debuggers with depth-test, quad-overdraw, triangle-size and NaN overlays; a trace tool for AI agents (2026) | No NaN, quad-overdraw, triangle-size, normal or motion-vector views (inference) |
| [Tone mapping](record-display.md#tone-mapping) | Per-channel curves: Reinhard, Hable, ACES fit, AgX; before them, the vignette and the colour grading of the scene; film grain in the last pass | 2002, 2010, 2016, 2022 | ACES 2.0 in an appearance space, peak-aware curves, LUTs, PBR Neutral | No gamut handling, peak or paper-white parameter, or LUT (inference) |
| [Fast smoothing (FXAA)](record-display.md#fast-smoothing-fxaa) | Edge smoothing on the finished picture, without FXAA's edge search | 2009 (whitepaper cover; version 1.0 dated 2011) | No 2022–2026 spatial method found; newest read CMAA2 (2018) | Still useful for 2D and weak GPUs (inference); lacks the edge search |
| [Display output](record-display.md#display-output) | SDR output with the sRGB curve | Not stated | HDR surfaces (scRGB, EDR, PQ) in the systems and in wgpu since 30.0.0 | SDR only, where sources treat SDR as one case of a display transform (inference) |

The sections of the [architecture page](record-architecture.md):

| Topic | Today | State of the art | Gap to 2027–2030 |
|---|---|---|---|
| [Visibility buffer and deferred texturing](record-architecture.md#visibility-buffer-and-deferred-texturing) | Four-target G-buffer, one shading model; no visibility buffer compared | Triangle and instance IDs per sample (2013); compute raster for small triangles | Need follows content density (inference); lacks triangle ID, analytic derivatives, bindless |
| [GPU-driven rendering](record-architecture.md#gpu-driven-rendering) | CPU sphere culling per chunk and list; no GPU or occlusion culling, no LOD | Two-phase GPU occlusion culling, "a de-facto standard" to one of its authors (2023); meshlets | CPU cost grows with objects × views (inference); work graphs not needed soon |
| [Bindless resources](record-architecture.md#bindless-resources) | One bind group per material; at the 16-texture limit; no binding arrays | Every native API has a path; WebGPU has drafts only | No browser ships one (inference); visibility buffer, ray hits and path tracer need it |
| [Ray-traced and hybrid lighting](record-architecture.md#ray-traced-and-hybrid-lighting) | No hardware rays; compute-traced probes; screen-space reflections and AO | ReSTIR, world radiance caches, denoisers, stochastic many-light sampling | No ray query, world cache or denoiser; a ray tier and a non-ray tier (inference) |
| [Virtual texturing and virtualized geometry](record-architecture.md#virtual-texturing-and-virtualized-geometry) | Chunks for culling only; no LOD, streaming or virtual textures | Cluster hierarchies with streaming, open tools, software virtual texturing; Gaussian splats (2023) for captured scenes | Scene size bounded by GPU memory (inference) |
| [Temporal upscaling and frame generation](record-architecture.md#temporal-upscaling-and-frame-generation) | TAA at render size, then a linear resample; no upscaler | Vendor upscalers with shared inputs, mostly binary-only licences; own neural upscalers | Lacks 32 phases, negative LOD bias, reactive mask, reset flag, reversed depth (inference) |
| [A path-traced reference](record-architecture.md#a-path-traced-reference) | External offline path tracer compared by FLIP; none in the engine | A reference path tracer in the same code on the same scenes | No in-engine reference and no temporal metric (inference) |
| [Render graphs](record-architecture.md#render-graphs) | Sorted passes, one texture per transient, no pass culling or barrier code | Graphs with culling, aliasing and barriers; `wgpu` has one queue | No pass culling, lifetime reuse or transient attachments; aliasing out of reach (inference) |

Each row is a summary; the page section has the evidence, the sources and the directions.
