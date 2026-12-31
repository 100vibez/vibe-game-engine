# Reflections and Occlusion

This page belongs to the [Renderer Record](record.md). It covers reflection probes, how the surface
shader combines the light of the surroundings, ambient occlusion and reflections on the screen. The
probes of indirect light and the light of probe volumes are on [Indirect Light](record-indirect.md),
which also has a diagram of the passes of both pages. It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`. Research claims link to the [sources](record-sources.md).
`RenderConfig::default()` has `Occlusion::None` and `Reflections::SkyOnly` (`pipeline_config.rs:240`,
`:242`); a new project has medium ambient occlusion and reflections (`render_choices.rs:155-157`).

## Reflection probes

### How it works

A box whose surroundings are drawn from its middle into a cube; smooth surfaces inside mirror the
cube corrected for the box (`reflection_probes/mod.rs:1-7`; ADR-0095).

- **Capture and filtering.** One side a frame into a 128×128 cube: the sky, then still,
  non-transparent objects, with the frame's surface shader without contact shadows, occlusion and
  air (`reflection_probes/mod.rs:31`; `reflection_probes/capture.rs:1-8`, `:86-94`). In the
  seventh frame, 5 levels are filtered by GGX importance sampling with 256 Hammersley samples; level
  *k* has roughness *k*·0.25, level 0 is a copy (`shaders/cube_filter.wgsl:70-94`, `:124-154`;
  `sky/maps.rs:185-197`).
- **When.** A new or changed probe is drawn over 6 frames and filtered in the 7th; a new one twice
  (`reflection_probes/schedule.rs:96-124`). Changes of still objects, surfaces or light redraw it;
  with light probes, once more 120 frames later (`pass/reflection_probe_pass.rs:17-19`, `:91-105`).
- **Reading.** The 16 nearest boxes, smallest first, each weighing `1 - smoothstep(0, border,
  distance outside)` until coverage is full (`pass/reflection_probe_pass.rs:79-82`;
  `shaders/reflection_probes.wgsl:26-69`). The lookup is the exit point of the reflected ray from
  the box; the mip is roughness × 4 (`shaders/reflection_probes.wgsl:52-60`).

### Defaults and settings

No `RenderConfig` field: the first `ReflectionProbe` in a scene adds the pass, with solid surfaces
only (`pipeline_builder/features.rs:89-91`, `:284-293`). Default: 10 m cube, 0.5 m border
(`reflection_probes/mod.rs:52-70`).

### Inputs, outputs and limits

Reads objects, lights, shadow maps and `probes`; writes `reflection_probes`
(`pipeline_builder/scene.rs:155-168`): a cube array in `Rgba16Float`, 128 per side, 5 mips, at most
16 cubes; growing it forgets every cube (`reflection_probes/mod.rs:29-35`;
`pass/reflection_probe_pass.rs:83-89`). Surfaces read group 6, bindings 12–14
(`shaders/surface/reflections_probes.wgsl:4-6`).

### Requirements and decisions

Implemented: REQ-RND-060 (mirror the room in its place), REQ-RND-061 (follow changes without
drawing every frame), REQ-RND-062 (nothing without a probe). ADR-0095: Accepted.

### Tests and measured costs

`req_rnd_061_a_new_probe_is_drawn_side_by_side_and_filtered_in_seven_frames`
(`reflection_probes/schedule.rs`); GPU tests in `crates/vibe-engine/tests/render_features/reflection_probes.rs`.

| What | Machine | Number | Source |
|---|---|---|---|
| Sponza, frames that draw no side | Apple M5, 2560×1440 | +0.20–0.23 ms | `docs/requirements/rendering/REQ-RND-062.md:38` |
| A light changes every frame | Apple M5, 2560×1440 | +0.93–1.24 ms | `docs/requirements/rendering/REQ-RND-062.md:41` |
| Memory | – | 1,047,552 bytes a probe | `docs/requirements/rendering/REQ-RND-062.md:42` |

### Known limits

Boxes are axis-aligned; one through a wall shows the next room; far probes get no sun shadows
(`docs/rendering/ibl.md:127-128`). Moving and transparent objects are not captured
(`docs/rendering/ibl.md:98`). The correction is exact only for a mirror at a point on the box
(`docs/requirements/rendering/REQ-RND-060.md:44`).

### Research

- **Technique and its age.** Box-projected cube maps, [Lagarde 2012](record-sources-e-l.md#lagarde2012);
  the sphere version, [Bjorke 2004](record-sources.md#bjorke2004); GGX prefiltering with the split
  sum, [Karis 2013](record-sources-e-l.md#karis2013-course-notes).
- **State of the art.** Dominant direction and distance-based roughness, so that probes and screen
  reflections match [Lagarde 2014](record-sources-e-l.md#lagarde2014). Normalising probes by irradiance
  [Lazarov 2013](record-sources-e-l.md#lazarov2013), per direction
  [Drobot 2017](record-sources.md#drobot2017). All mips of a 128² cube in 160–730 µs on a GTX 980
  [Manson 2016](record-sources-m-z.md#manson2016). Relighting a stored probe G-buffer instead of
  redrawing [Sobek 2018](record-sources-m-z.md#sobek2018); a shipped game, as described in
  [Leblanc 2025](record-sources-e-l.md#leblanc2025), relights its GI probes so and keeps a dynamic cube,
  one side a frame, as the miss fallback of traced reflections. No 2022–2026 paper on local
  reflection probes as such was found.
- **Gap to 2027–2030.** The engine redraws whole sides when light changes (about 1.1 ms a frame on
  the M5) where the sources relight, and has no distance-based roughness or dominant direction
  (inference). It normalises the sky term only (`shaders/surface/indirect_probes.wgsl:27-37`).
- **Directions.**
  1. Refine the raster probes as above. Core WebGPU. Risk: the authors call the roughness term "a
     coarse approximation".
  2. Probes relit from a stored G-buffer. Risk: about 1.4 MB a probe at the 14 bytes a texel of
     [Leblanc 2025](record-sources-e-l.md#leblanc2025) (inference); no far sun shadows.
  3. Trace through the stored capture depth [Sobek 2018](record-sources-m-z.md#sobek2018). Risk:
     cost (cube choice and tracing take 1.15 ms of a 3.3 ms system on a PS4 at 1080p); the source
     says the technique had not shipped.
  4. Traced reflections with probes on a miss. Needs `EXPERIMENTAL_RAY_QUERY`; no web path.

  The maintainer decides.

## How indirect light is combined in the surface shader

### How it works

`light_of` adds direct light, then the light of the surroundings
(`shaders/surface/shared.wgsl:542-567`):

- Occlusion is `min(material AO, screen AO)` and blocks only the surroundings, not direct light
  (`shaders/surface/shared.wgsl:557-559`).
- Diffuse: `albedo × (1 − metallic) × (ambient + energy.entered × surroundings.matt) × occlusion`;
  specular: `energy.reflected × surroundings.mirrored × occlusion`
  (`shaders/surface/shared.wgsl:563-567`). `energy` comes from the BRDF table with Turquin's
  multiple-scattering factor (`shaders/surface/shared.wgsl:214-242`).
- With probes, `light_around` mixes sky irradiance toward probe irradiance by the probes' trust.
  Reflection probes come first; the sky fills what they leave, scaled by probe over sky irradiance
  around the reflected direction, and on rough surfaces replaced by probe light
  (`shaders/surface/indirect_probes.wgsl:10-41`). Without probes:
  `shaders/surface/indirect_sky_only.wgsl:5-23`.
- The alpha of `hdr` carries the brightness of the mirrored light for `ssr`
  (`shaders/surface/shared.wgsl:587`). Transparent objects and world text use no occlusion
  (`pipeline_builder/features.rs:247-252`).

### Defaults and settings

None of its own; it follows the slots through `SurfaceShader` (`pipeline_builder/features.rs:420-432`).

### Inputs, outputs and limits

Occlusion at group 6, binding 1 (`shaders/surface/occlusion_screen_space.wgsl:4-10`); probes at
4–8, 15 and 16 ([Indirect Light](record-indirect.md#probe-light)); reflection probes at 12–14.

### Requirements and decisions

ADR-0006 (`docs/decisions/ADR-0006-light-and-frame.md:36-44`), ADR-0095, ADR-0097.

### Tests and measured costs

`reflections_do_not_take_light_away_in_a_room`
(`crates/vibe-engine/tests/render_features/indirect_light.rs`). No measurement of its own.

### Known limits

One scalar occlusion dims diffuse and specular; no specular occlusion, no bent normal
(`devlog/research/study-ambient-occlusion.md:149`).

### Research

- **Technique and its age.** Screen reflections, then local probes smallest first, then the distant
  probe, and `min(baked AO, screen AO)`: [Lagarde 2014](record-sources-e-l.md#lagarde2014). AO on
  ambient light only: [Mittring 2007](record-sources-m-z.md#mittring2007).
- **State of the art.** Specular occlusion from AO, roughness and view
  [Lagarde 2014](record-sources-e-l.md#lagarde2014); cone-based GTSO with a 4D table
  [Jimenez 2019](record-sources-e-l.md#jimenez2019); occlusion of SH light by a visibility cone
  [Roughton 2024b](record-sources-m-z.md#roughton2024b). No paper on specular occlusion from
  visibility bitmasks was found.
- **Gap to 2027–2030.** The diffuse AO on indirect specular is below 2014 shipped practice
  (inference).
- **Directions.** 1. The empirical formula of [Lagarde 2014](record-sources-e-l.md#lagarde2014); cheap,
  "not physically based". 2. GTSO from a bent normal and cone out of the bitmask; needs a channel, a
  table and a check against the path tracer. 3. Cone occlusion of probe light; made for diffuse SH.
  The maintainer decides.

## Ambient occlusion

### How it works

"GTAO with a visibility bitmask, and a way of our own to tell thin things from surfaces that
continue unseen" (`ssao/mod.rs:10-12`), at every second pixel, then blur and upsample
(`ssao/mod.rs:3-8`).

- **Generate.** Slices through the view direction, 16 angles from a 4×4 pattern
  (`shaders/ssao.wgsl:4-5`, `:201-208`). Each sample hides a range of a 32-bit bitmask whose bits
  are equal parts of the cosine-weighted integral (`shaders/ssao.wgsl:6-8`, `:106-147`). Samples
  with slope below 2.0 join as one surface; a lone sample gets the thickness
  (`shaders/ssao.wgsl:10-12`, `:25`, `:257-268`).
- **Blur and upsample.** Separable 5-tap blur, Gaussian on relative depth
  (`shaders/ssao_blur.wgsl:4-46`); bilinear weights divided by squared depth difference
  (`shaders/ssao_upscale.wgsl:26-59`).
- **Game version.** `Occlusion::Custom(GameFeature)` puts a texture at `targets.occlusion`, render
  size, openness in red (`slots.rs:102-104`). It takes the engine pass's slot
  (`pipeline_builder/features.rs:233-239`, `:319-320`); surfaces read it the same way (`:428`).

### Defaults and settings

Medium (the default): 1 slice, 6 steps per half slice; Low: 3 steps; High and Ultra: 2 slices. All:
`radius` 0.5, `thickness` 0.1, `intensity` 1.0, `blur_passes` 1, `half_resolution` true
(`ssao/mod.rs:18-24`, `:53-90`; tiers `pipeline_config.rs:117-125`). Slot default `None`
(`pipeline_config.rs:240`); new project Medium (`render_choices.rs:155`).

### Inputs, outputs and limits

In: depth, normals (`pipeline_builder/scene.rs:241-247`); not the depth pyramid. Work: two
`Rg16Float` at half size (`ssao/pipeline.rs:13`, `:42-52`). Out: `R8Unorm` at render size
(`ssao/pipeline.rs:15`, `:50`).

### Requirements and decisions

REQ-RND-017 (at most 1.2 ms in Sponza at 1920×1080 on an Apple M5,
`docs/requirements/rendering/REQ-RND-017.md:14`): Implemented. REQ-RND-030 (criterion 3 is this
slot): Verified. ADR-0010 (each job of the frame has a slot): Accepted.

### Tests and measured costs

`higher_levels_look_at_more_places` (`ssao/tests.rs`); `light_passes_behind_thin_things` and others
in `crates/vibe-engine/tests/render_features/ambient_occlusion.rs`;
`a_version_of_ambient_occlusion_from_the_game_fills_the_slot`
(`crates/vibe-engine/tests/render_features/game_features.rs:357`).

| What | Machine | Number | Source |
|---|---|---|---|
| Low, Medium, High added to a frame, 1920×1080 | Apple M5 | 0.7, 0.8, 1.3 ms | `docs/requirements/rendering/REQ-RND-017.md:40` |
| Pass alone, Sponza, 1920×1080 | Apple M5 | 1.4 ms | `devlog/status/rendering.md:136` |
| Mean difference from a path tracer, 2026-12-04 | Apple M5 | 2.0–5.6% | `devlog/research/study-ambient-occlusion.md:115` |

### Known limits

1.4 ms against the limit of 1.2 ms (`devlog/status/rendering.md:178`). Motion and large radii are
not measured; bent normals and specular occlusion are not done
(`devlog/research/study-ambient-occlusion.md:146-149`). No temporal accumulation (inference).

### Research

- **Technique and its age.** SSAO, [Mittring 2007](record-sources-m-z.md#mittring2007); horizon-based
  AO, [Bavoil 2008](record-sources.md#bavoil2008); GTAO, presented in 2016 as the code cites
  (`shaders/ssao.wgsl:4-5`), read as the memo [Jimenez 2019](record-sources-e-l.md#jimenez2019); the
  visibility bitmask, [Therrien 2023](record-sources-m-z.md#therrien2023).
- **State of the art.** GTAO takes 0.5 ms on a PS4 at 1080p with a half-resolution buffer, and gets
  96 effective directions per pixel from 4×4 pixels and 6 frames
  [Jimenez 2019](record-sources-e-l.md#jimenez2019). The bitmask costs 0.01–0.02 ms more than GTAO in
  the sampling pass on an RTX 2080 at 1080p, and also gives directional ambient light and a bounce
  [Therrien 2023](record-sources-m-z.md#therrien2023);
  an open GTAO leaves the temporal part to TAA [Strugar 2021](record-sources-m-z.md#strugar2021).
  Hidden layers by ray tracing [Brüll 2024](record-sources.md#brull2024); ray-traced AO
  [Barré-Brisebois 2019](record-sources.md#barrebrisebois2019), with occluder reuse
  [Jin 2026](record-sources-e-l.md#jin2026). A shipped game, as described in
  [Leblanc 2025](record-sources-e-l.md#leblanc2025), keeps screen-space AO over traced GI.
- **Gap to 2027–2030.** The AO term is at the 2023 method. Missing: directional and specular
  occlusion, and temporal reuse, the documented lever for cost and quality (inference).
- **Directions.**
  1. Bent normal and cone from the bitmask. Core WebGPU.
  2. Temporal accumulation over rotated slices. Needs motion vectors and a history; risk of trails.
  3. Indirect light from the same bitmask: 1.07–4.33 ms at 1920×1080 (1.07 ms when run at half
     resolution), on a GPU the table does not name [Therrien 2023](record-sources-m-z.md#therrien2023).
  4. Ray tracing for hidden layers or AO. Needs `EXPERIMENTAL_RAY_QUERY`; no web path.

  The maintainer decides.

## Screen-space reflections

### How it works

- **Trace.** One mirror-direction ray per traced pixel (`shaders/ssr_raymarch.wgsl:294-300`). A
  linear march in NDC of at most `max_steps` reads level 0 of the depth pyramid, then binary search
  and a thickness test (`shaders/ssr_raymarch.wgsl:114-119`, `:186-232`). Confidence fades at screen
  edges and with travel (`shaders/ssr_raymarch.wgsl:239-248`); the fade near the roughness limit is
  the resolve's (`shaders/ssr_resolve.wgsl:449-463`), with the roughness of what mirrors at the
  pixel: the surface, or its clear coat (ADR-0223, ADR-0224).
- **Half resolution.** One ray per 2×2 block; with TAA the traced pixel rotates over 4 frames
  (`ssr/uniforms.rs:76-92`). No SSR history (inference from its absence in `ssr/`).
- **Resolve.** `hdr` is copied and halved level by level with a 13-sample filter
  (`ssr/scene_mips.rs:1-21`, `shaders/ssr_scene_mips.wgsl:1-5`; ADR-0133). Each pixel mixes the 4
  nearest hits by closeness, normal and roughness, reading the level whose texel matches the GGX cone
  (`shaders/ssr_resolve.wgsl:102-113`, `:188-222`). It takes away as much sky and probe reflection as
  the opaque pass added, in proportion to confidence (`shaders/ssr_resolve.wgsl:517-526`).
- **Soft borders** (`cone_borders`, REQ-RND-153, ADR-0224; off at Low). A pass at the size of the
  search writes what each ray brought back: light times confidence, confidence, the length of
  the ray on the screen, how far from the camera the ray left and how far the nearest of what its
  pixel covers is (`ssr/gathered.rs`, `shaders/ssr_gather.wgsl`). Its first size is padded so
  that every smaller size is exactly half of the one before, and each smaller size has the mean of
  the four pixels it covers, the farthest of their rays and the nearest of what they cover
  (`shaders/ssr_gathered_mips.wgsl`). The resolve takes the mean length of the rays around a pixel,
  reads the picture at the size as wide as the cone is after that length, and leaves out pixels
  whose rays left from behind the plane of the surface or that cover something in front of it
  (`shaders/ssr_resolve.wgsl:263-294`, `:308-357`, `:387-441`). Where no ray is found around a
  pixel it keeps its four nearest rays. Two faces that meet at an edge are not told apart there
  (ADR-0224, consequences). The copy of the scene spreads a
  quarter of the cone's width at the hit and the picture the rest (`shaders/ssr_cone.wgsl`).

### Defaults and settings

| Field | Medium (default) | Low | High | Ultra |
|---|---|---|---|---|
| `max_steps` / `refinement_steps` | 64 / 8 | 32 / 4 | 96 / 12 | 128 / 16 |
| `half_resolution` | true | true | false | false |
| `roughness_threshold` | 0.5 | 0.15 | 0.6 | 0.7 |
| `cone_borders` | true | false | true | true |
| `every_material` | false | false | false | true |

All: `max_distance` 100, `thickness` 0.1, `edge_fade_distance` 0.1, `intensity` 1.0
(`ssr/settings.rs:61-127`); `jitter_enabled` follows `Smoothing::Temporal`
(`pipeline_config.rs:367-374`). Slot default `SkyOnly` (`pipeline_config.rs:242`); new project
Medium (`render_choices.rs:157`).

### Inputs, outputs and limits

In: `hdr`, depth, normals, roughness, depth pyramid, reflection probes if present
(`pipeline_builder/scene.rs:432-452`). Trace out: hit UV `Rgba16Float`, confidence `Rgba8Unorm`
(`ssr/pipeline.rs:34-82`). With `cone_borders`, the picture of the reflection: light
`Rgba16Float`, and ray length with two distances `Rgba16Float`, both with smaller sizes
(`ssr/gathered.rs`). The resolve
blends into `hdr` (`ssr/resolve.rs:214-222`).

### Requirements and decisions

REQ-RND-079 (the light of the lobe's cone), REQ-RND-153 (a border as wide as the cone):
Implemented. REQ-RND-008, REQ-RND-058: Verified. ADR-0133, ADR-0135: Accepted. ADR-0224: Proposed.

### Tests and measured costs

Unit tests in `ssr/settings.rs`, `ssr/uniforms.rs`, `ssr/resolve.rs`, `ssr/gathered.rs`; GPU tests
`ssr_reflects_objects_at_every_quality`
(`crates/vibe-engine/tests/render_features/post_processing.rs:75`), `reflection_cones.rs` and
`reflection_borders.rs`.

| What | Machine | Number | Source |
|---|---|---|---|
| Pass alone, Sponza, 1920×1080 | Apple M5 | 1.1 ms | `devlog/status/rendering.md:138` |
| Sponza, deferred / forward, 1920×1080, 2026-12-04 | RTX 2080 Super, Vulkan | 1.10 / 0.94 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:163` |

The RTX numbers predate the cone levels of ADR-0133 (inference from dates); their cost "Measured in
the pull request" has no number here (`docs/decisions/ADR-0133-reflections-read-as-wide-as-their-cone.md:37`).

### Known limits

- Only solid objects on screen, camera-facing side; fades at screen edges
  (`docs/rendering/post-processing.md:47`). Rougher than the threshold: none
  (`shaders/ssr_raymarch.wgsl:286-291`).
- **Soft borders.** The image of a standing body is spread wider than the lobe near where the body
  touches the surface, since one width is taken for all the rays around a pixel; the light at a hit
  is still spread across depths by the copy of the scene (ADR-0133, ADR-0224).
- **Code and docs.** `ssr/mod.rs:3-8` describes "HiZ ray marching"; the shader marches level 0
  linearly. `ssr/pipeline.rs:22` says the mask is `R8Unorm`; the code makes `Rgba8Unorm` (`:66`).

### Research

- **Technique and its age.** Screen-space local reflections, [Sousa 2011](record-sources-m-z.md#sousa2011).
  Linear marching with binary refinement is the method [McGuire 2014](record-sources-m-z.md#mcguire2014)
  describes and replaces with a DDA. The code cites Uludag 2014 for the cone
  (`shaders/ssr_resolve.wgsl:107`) and the 13-sample filter of
  [Jimenez 2014](record-sources-e-l.md#jimenez2014) (`shaders/ssr_scene_mips.wgsl:3-5`). Uludag 2014 was
  not read; of the Jimenez talk only the author's post was read, not the slides.
- **State of the art.** Hierarchical min-Z tracing, and stochastic GGX rays with neighbour reuse and
  a temporal filter [Stachowiak 2015](record-sources-m-z.md#stachowiak2015). Screen march, then BVH
  rays, probes on a miss: a shipped game, as described in [Leblanc 2025](record-sources-e-l.md#leblanc2025),
  at 3.22–3.77 ms for specular traced at half resolution of 1440p on an RTX 4070 and a PlayStation 5
  Pro; screen-space reflections, then ray tracing, also in [AMD 2025](record-sources.md#amd2025).
  [Barré-Brisebois 2019](record-sources.md#barrebrisebois2019) dropped SSR for rays alone. No
  2022–2026 academic paper on screen-space marching for reflections was found.
- **Gap to 2027–2030.** Rough reflections fade above 0.5 where the sources sample GGX; the pyramid
  is not walked hierarchically (inference).
- **Directions.**
  1. Walk the pyramid hierarchically. Risk: needs a thickness test.
  2. Stochastic SSR with a history. Risk: noise from small bright lights.
  3. Screen march, then ray queries, probes on a miss. Needs `EXPERIMENTAL_RAY_QUERY` and a
     denoiser; no web path.
  4. Keep mirror SSR; improve the hand-over to probes. Risk: no rough reflections of moving objects.

  The maintainer decides.

## Level water

Add **LevelWater** to an opaque, horizontal water mesh. Its world-space height places the mirror and its actual triangles define the shoreline. Use a dark base colour and a roughness around 0.05–0.15 for black water. The scene lights the base colour as it lights matt ground, with the sun, lamps, shadows, sky and exposure, so muddy water can have the colour of mud. Set `ripples` to zero for still water or one for gentle moving ripples. The ripples follow the clock of the world (`WorldClock`), not the time of the program. A world that is set to a saved time has its ripples in the phase of that time. When a game stops the clock, the ripples run on to the time of the clock, for one fixed step at most, and then stand. A world that is drawn without `WorldClock` and `FixedTime`, as the scene in the editor while it is not played, has ripples that stand. The component works with `Reflections::SkyOnly`.

The half-size view includes the sky, distant architecture, moving and emissive meshes, cutouts, and shadows within the existing maps. The player can look down at a reflection of an object outside the main picture. The first version supports one level seen from above and excludes transparent objects, world text and sprites from the capture. [ADR-0173](../decisions/ADR-0173-level-water-mirror.md)

### The bed below the water

Add **WaterDepth** beside `LevelWater` and the bed shows through the water, less of it the deeper it is ([REQ-RND-163](../requirements/rendering/REQ-RND-163.md)). There has to be a bed: ground below the sheet that the scene draws.

- `loss` is what red, green and blue light lose on each metre. Clear water has about `[0.35, 0.07, 0.05]`, a pond in a wood about `[0.9, 0.4, 0.5]`. The colour of deep water is the base colour of the material of the sheet.
- `deepest` is the greatest depth in metres. Without a map the water is this deep everywhere. Zero is no water.
- `highest` is how far the highest ground beside the water stands above it. The map counts dry ground from it. Leave it at 0 for a map that does not say it.
- `map` is a picture with the depth of each place, with `corner` and `size` in the space of the entity.

`scripts/water_depth.py` makes the picture from a grid of heights, and says `deepest`, `highest`, `corner` and `size`:

```text
python3 scripts/water_depth.py bed.json pond-depth.png
```

Its first lines describe the grid. It stops with a message when the water has no bed or a bank is lower than the water. Name an outlet, where the water does leave, with `--open X Z R`.

Let the sheet reach into the bank. The water ends where the ground meets it and fades over the first 3 cm of depth, so the edge of the mesh is never seen.

### A wind over the water

Add **WaterWind** beside `LevelWater` and the water has the ripples of a wind ([REQ-RND-164](../requirements/rendering/REQ-RND-164.md)). Without it `LevelWater` has three long, flat waves that are the same everywhere.

- `speed` is the mean speed in m/s. At 1 m/s the bank is mirrored almost whole. From 3 m/s on the colour of the high sky lies over the open water, and only what is pale or tall is left of the bank, as columns.
- `toward` is where the wind blows to, along X and Z of the world.
- `gusts` is how much stronger and weaker the wind is from place to place: 0 for an even wind. With 0.6 to 0.9 there are still patches that drift with the wind.
- `open_water` is how far the wind has gone over the water, in metres: the length of the pond. A short way gives short waves.

`ripples` multiplies the slopes of these waves, too. **At 0 the water stays still, and a `WaterWind` on it shows nothing** and still takes its time, so set `ripples` to 1 when you add a wind. With a map of a `WaterDepth` the water is calmer near its bank. The gusts do not know what shelters the water: for a pond that lies still behind a wood, choose a lower speed.

### The levels of quality of water

Three settings of the project, under Lighting, say how water is drawn. In code they are `water_reflection`, `water_bed` and `water_waves` of `RenderConfig`, and `WaterReflection::of(tier)`, `WaterBed::of(tier)` and `WaterWaves::of(tier)` give those of a level. `Water waves` counts only for water with a wind: 4 on Low, 8 on Medium, 12 on High and 16 on Ultra.

| Level | Water reflection | Water bed |
|---|---|---|
| Low | Sky and probes | Blended |
| Medium, High | Sky and probes | From the picture |
| Ultra | Mirrored view, yet without terrain | From the picture |

- **Sky and probes** draws the scene only once. The bank and what stands in the water are not mirrored unless a reflection probe holds them. Place a `ReflectionProbe` over the water, or keep the mirrored view: the two settings do not depend on each other.
- **Mirrored view** draws a part of the scene a second time, at half the size: what stands over the part of the picture that the water fills, and with an orthographic camera all that stands over the picture. Water has no second drawing where something hides it and the 3 m over it and beside it. When it comes out from behind that thing at once, it mirrors the sky for up to four frames. A new project has it; for a wide scene on the levels below Ultra, take it out. In a wooded valley with a pond, on an RTX 2080 SUPER, it took the card about 1 ms and the processor 0.7 ms more, without the ground in it. It drew 300,000 triangles more before the drawing was cut to the water (issue #1728). It does not draw terrain yet (issue #1620): beside such ground the water mirrors the models and the sky, and not the hillsides.
- **Coarse mirrored view** draws less of the same view: models two levels of detail coarser than the camera shows them, where the mirrored view has them one coarser, and no things under 4 pixels of the mirror, where the mirrored view has them from 2 pixels on. Lamps and other things that send out light stay at any size. No level has it by itself yet.
- **From the picture** lets the ripples move the bed, takes the red from it first, and gives a stone in the water the depth at which it lies.
- **Blended** needs no copy of the picture. The bed stands still and fades evenly, so clear water over a bright bed is grey-brown and not green.
