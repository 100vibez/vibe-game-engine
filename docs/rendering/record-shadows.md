# Shadows

This page belongs to the [Renderer Record](record.md). It covers the three kinds of shadow, in the
order in which the frame adds them: the sun's cascaded maps, the shared maps of point and spot
lights, and contact shadows on the screen. It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`, `docs/` or `devlog/`, which are relative to the repository root.

```mermaid
flowchart TD
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6
  shadows["shadows<br/>sun cascades, kept between frames"] --> sm(["shadow_maps<br/>cascades"]):::res
  local_shadows["local_shadows<br/>kept between frames"] --> lm(["lamp_shadow_maps<br/>lamp_shadows"]):::res
  hiz["hiz_generate<br/>compute"] --> pyr(["hiz_pyramid<br/>mip 0 only"]):::res
  sm & lm --> lit["opaque, transparent, world_text<br/>surface shader"]
  pyr -->|contact shadows| lit
  lit --> sun["sun light × min(cascades, contact)"]
  lit --> lamps["each lamp × its layer"]
```

Both map passes run before any pass that depends on the camera's picture
(`pipeline_builder/features.rs:308-313`). Contact shadows add no pass; they ask for the depth
pyramid and run inside the lit surface shader (`pipeline_builder/scene.rs:268-295`).

## Sun shadows (cascaded maps)

### How it works

- **One light.** Only the first directional light with `cast_shadows` gets maps
  (`crates/vibe-engine/src/render/extraction.rs:154-156`). It is put first in the lighting
  uniform (`crates/vibe-engine/src/render/extraction.rs:170-180`), because the shader shadows
  directional light 0 only (`shaders/surface/shared.wgsl:422-430`). Up to 4 directional lights are
  lit (`shaders/surface/shared.wgsl:14`).
- **Splits.** Each cascade reaches `even + (log − even) × split_lambda` from the camera, between
  1 m (`SPLIT_START`, not the near plane) and the shadow distance (`csm/cascade.rs:14-16`,
  `:120-135`). For 50 m and λ = 0.9 the four reaches are 3.72, 8.91, 20.7 and 50 m
  (`docs/requirements/rendering/REQ-RND-072.md:18`).
- **Distance.** The distance is the shorter of `CsmConfig::shadow_distance` and the light's
  `shadow_distance` (`crates/vibe-engine/src/render/state.rs:343-346`), whose default is 50 m
  (`light.rs:75`). The reach is then scaled by `reach_scale`: 1 near objects; for a perspective
  camera further from every object than the first reach, `nearest / min(first, distance / 2)`;
  for an orthographic camera, enough to reach the corners of the picture; never past the far plane
  unless the settings already do (`csm/cascade.rs:182-206`; REQ-RND-072, ADR-0117).
- **Shape.** A cascade is a square orthographic map of half-width `reach` around a centre, not
  fitted to the view frustum. It covers every direction, so turning the camera keeps it valid
  (`csm/cascade.rs:208-257`). The centre is the camera for perspective; for an orthographic camera
  it lies on the view axis at the nearest object in view (`csm/cascade.rs:145-167`). Depth spans
  `reach + 100 m` on both sides of the centre (`CASTER_DISTANCE`, `csm/cascade.rs:17-19`,
  `:243-250`).
- **Stable texels.** The light view is fixed in the world, and the centre is snapped to whole texels
  of `2 × reach / resolution` in it (`csm/cascade.rs:227-242`). Cascades use the unjittered
  projection, so TAA jitter does not move them (`pass/shadow_pass.rs:293`).
- **Drawing.** Depth only in `Depth32Float`, test `Less`, both faces drawn because "many models
  are not closed", no hardware depth bias (`shadow.rs:18`, `:37`, `:107-118`). Where the device has
  `DEPTH_CLIP_CONTROL`, the sun's pipelines clamp depth, so casters beyond the near end still cast
  (`shadow.rs:53-59`). Masked materials use a second pipeline with an alpha test
  (`shaders/shadow.wgsl:41-70`). Transparent objects are not drawn (`pass/shadow_pass.rs:160-162`).
- **Caching.** Two textures: `still`, with the objects that do not move, and `shown`, which shaders
  read (`pass/shadow_pass.rs:184-213`). Each frame, each cascade goes through the steps below
  (`pass/shadow_pass.rs:100-149`). Objects are culled per cascade by `Cascade::sees`
  (`csm/cascade.rs:259-265`). The module calls this "mixed cached shadow maps"
  (`pass/shadow_pass.rs:1-10`).

```mermaid
flowchart TD
  start["cascade i, this frame"] --> q1{"camera moved over 0.1 of the reach,<br/>setting changed, light turned,<br/>a still object in it changed,<br/>or a frame was lost?"}
  q1 -->|yes| redraw["clear still, draw still objects"] --> copy
  q1 -->|no| q2{"something in it<br/>moved or changed?"}
  q2 -->|no| keep["keep shown as it is"]
  q2 -->|yes| copy["copy still to shown"]
  copy --> q3{"a moving object in it?"}
  q3 -->|yes| moving["draw moving objects on shown"]
```

The camera's offset and the change of the reach count together against `FREE_MOVE = 0.1`
(`pass/shadow_pass/turns.rs`). Of the cascades that are due for this reason alone, a frame draws one:
the one that has waited longest, and of equals the nearest (REQ-RND-176). From `NO_WAIT = 0.3` on, a
cascade does not wait, nor does it when it is new or when something still has changed in it. A frame
that draws such a cascade draws none of those that can wait. A new resolution, a new light direction or a lost frame
sequence clears all kept cascades (`pass/shadow_pass.rs:252-268`).

- **Filtering.** A comparison sampler with `LessEqual` and a linear filter, so each tap mixes 2×2
  texels (`pass/opaque_pass.rs:164-170`). The shader takes an N×N grid of taps one texel apart with
  equal weights, N = `pcf_kernel_size` (`sample_csm_cascade` in
  `shaders/surface/sun_cascades.wgsl`). That is the edge of Low, and of any settings where
  `edge_taps` is 0. Otherwise `find_sun_edge` looks with half as many reads for how far away the
  casters are, and the reads of `sample_wide_edge` spread as far as the disc of the sun makes the
  edge at that distance. Without smoothing over time both have twice as many reads, and neither
  the setting nor the doubling gives more than 64 (`CsmConfig::edge_reads` in `csm/cascade.rs`) ([ADR-0236](../decisions/ADR-0236-the-edge-of-a-sun-shadow-from-the-size-of-the-sun.md)).
- **Bias.** Receiver plane depth bias: the slope of the surface's depth per texel comes from its
  normal and the cascade matrix, and each tap compares with `depth + dot(slope, offset)`
  (`shadow_depth_slope` and the two filters in `shaders/surface/sun_cascades.wgsl`; a comment
  cites "Isidoro 2006"). On top: a constant `depth_bias` in metres, converted to each map's depth
  (`CsmUniform::new` in `csm/uniforms.rs`), and `SLOPE_BIAS = 1.0` texel of slope for the four
  texels of the linear filter. The slope is clamped to `max_slope × texel × depth_per_unit`
  (`CsmUniform::new`).
- **Choosing a cascade.** The loop starts at the finest cascade. A place is inside where
  `max(|x|,|y|) < end` and `z < 1`. `end` is worked out once for each map (`end_of_map` in
  `csm/uniforms.rs`), and the view of the cascades reads the same one: `1 − 2 × texel ×
  pcf_kernel_size` with the square filter and for the last map. With wide edges, a map that has a
  next one ends earlier by the widest edge that is asked of it, at most by a quarter of half its
  width. With `blend_enabled`, a band from 0.9 to 1.0 of `end` passes the rest of the weight to
  the next cascade. Beyond the last cascade everything is lit (`sun_reaches` in
  `shaders/surface/sun_cascades.wgsl`).

### Defaults and settings

The slot is `RenderConfig::sun_shadows`: `Cascades(CsmConfig)` or `None`; the default is `None`
(`slots.rs:33-41`, `pipeline_config.rs:235`). `RenderChoices::default()` has it off, a new project
has High (`render_choices.rs:128`, `:152`). Tiers come from `QualityTier::csm_config`
(`pipeline_config.rs:85-92`).

| Setting | `CsmConfig::default()` | Low | Medium | High (new project) | Ultra |
|---|---|---|---|---|---|
| `cascade_count` | 4 | 1 | 2 | 4 | 4 |
| `shadow_distance` (m) | 500 | 50 | 100 | 200 | 500 |
| `cascade_resolution` | 2048 | 1024 | 2048 | 2048 | 4096 |
| `pcf_kernel_size` | 3 | 3 | 3 | 3 | 5 |
| `edge_taps` | 0 | 0 | 12 | 24 | 32 |
| `blend_enabled` | on | off | on | on | on |

Source: `csm/cascade.rs:52-65`, `:77-116`. All tiers keep `split_lambda` 0.9, `depth_bias` 0.01 m
and `max_slope` 10. The light's own `shadow_distance` (50 m) caps every tier
(`crates/vibe-engine/src/render/state.rs:343-346`), so with a default light the distances of
Medium, High and Ultra act as 50 m (inference; `docs/rendering/shadows.md:34` tells games to raise
it). `DirectionalLight::shadow_resolution` and `shadow_bias` are stored and have no effect
(`light.rs:50-55`).

### Inputs, outputs and limits

- **Maps.** `Depth32Float` 2D array, `cascade_resolution²`, always 4 layers (`MAX_CASCADES`), one
  mip, two copies (`pass/shadow_pass.rs:184-213`). Memory for both copies (inference): 32 MiB at
  1024, 128 MiB at 2048, 512 MiB at 4096. Low allocates 4 layers for its one cascade.
- **Uniform.** `CsmUniform`, 352 bytes: per cascade the matrix, where its use ends, texel size,
  maximum slope and depth bias (80 bytes); then count, kernel, blend, the reads for a wide edge
  and their turn (`csm/uniforms.rs`, test `sizes_match_the_shaders`).
- **Graph and bindings.** Node `shadows` writes `shadow_maps` and `cascades`
  (`pipeline_builder/scene.rs:35-48`), which the surface passes read (`:390-412`). Surface shader
  group 3: 6 `texture_depth_2d_array`, 7 `sampler_comparison`, 8 uniform
  (`shaders/surface/sun_cascades.wgsl:31-33`).
- **Texel size** (inference from the reaches above at 2048): 3.6 mm in the first cascade and
  4.9 cm in the last for a 50 m distance.
- **Limits.** One shadowed directional light; 4 cascades. Without `DEPTH_CLIP_CONTROL`, casters
  more than 100 m towards the light are cut off (`shadow.rs:53-59`;
  `docs/requirements/rendering/REQ-RND-018.md:46`). The engine requests the feature where the
  adapter has it (`context.rs:321`).

### Requirements and decisions

- Verified: REQ-RND-006 (shadows stay still while the camera moves), REQ-RND-018 (maps are drawn
  again only when needed), REQ-RND-072 (the shadows reach over what a far camera shows),
  REQ-RND-058 criterion 1 (orthographic cascades), REQ-RND-007 (debug views match the picture).
- ADR-0006, section 2: receiver plane bias, maps around the camera, kept maps, separate still and
  moving objects (`docs/decisions/ADR-0006-light-and-frame.md:32`). It lists virtual maps and soft
  edges as not compared (`:87`).
- ADR-0117, a camera far from every object gets scaled cascades. It rejects splits from the depth
  buffer "for now", because they redraw all maps on every turn
  (`docs/decisions/ADR-0117-the-cascades-of-a-camera-far-from-the-scene.md:35`).
- ADR-0135, an orthographic camera sees along its view; this places the centre of its cascades.

### Tests and measured costs

**Tests.**

- `csm/cascade.rs:273-487`: splits, fixed texels, centres for both projections, reach scaling,
  the far plane, culling (`objects_beside_the_map_throw_no_shadow_into_it`) and
  `no_distance_means_no_cascades`. `csm/uniforms.rs:73-79`: sizes and biases.
- `crates/vibe-engine/tests/render_features/shadows.rs:71-385`: covered ground, far from the origin,
  tiers differ, light straight down, the right light, moving objects, camera moves, material holes.
- `crates/vibe-engine/tests/render_features/shadow_maps.rs:183-356`: ten `req_rnd_018_*` tests
  that count what each map draws.
- `crates/vibe-engine/tests/render_features/sun_shadow_reach.rs:64`, `:83` (REQ-RND-072);
  `crates/vibe-engine/tests/render_features/changes.rs:85-162` (stopped objects, switching on
  again, alpha); `crates/vibe-engine/tests/render_features/settings.rs:138`
  (`every_setting_of_the_sun_shadows_changes_the_picture`).

**Measured.**

| Machine | Scene | Number | Source |
|---|---|---|---|
| Apple M5 | Sponza, 1920×1080, still camera; date not stated | 4.7 ms of a 21 ms frame before caching; below 0.3 ms after | `docs/requirements/rendering/REQ-RND-018.md:18`, `:48` |
| Apple M5 | `objects(2_500)`, moving camera, 2026-12-20 | `shadows` pass 1.28 ms (median of six) | `devlog/measurements/2026-12-m5-lamps/README.md:1`, `:111` |
| RTX 2080 Super, Vulkan | Sponza, 2026-12-04 | `shadows` 1.9 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:3`, `:11` |
| Apple M5 | 2560×1440, whole frames, ADR-0117 placement | +0.13 to 0.16 ms from 60 m straight down; +0.95 to 1.02 ms at a slant | `docs/decisions/ADR-0117-the-cascades-of-a-camera-far-from-the-scene.md:57-62` |

Pass times do not add up to the cost of the frame
(`devlog/measurements/2026-12-m5-lamps/README.md:106-107`).

### Known limits

- One directional light casts shadows (`crates/vibe-engine/src/render/extraction.rs:154-156`).
- Moving objects are drawn into their cascades in every frame (`pass/shadow_pass.rs:142-147`).
  A kept map is drawn again whole when the camera passes 0.1 of the reach, or a few frames later if
  other maps are due as well; it is not scrolled.
- A square around the camera covers more area than a frustum fit, so shadows are a little less
  sharp (`docs/requirements/rendering/REQ-RND-006.md:43`).
- No soft edges that grow with the distance from the caster
  (`docs/decisions/ADR-0006-light-and-frame.md:87`).
- `pcf_kernel_size` is documented as 1, 3 or 5 (`csm/cascade.rs:48-49`) but not checked. The shader
  uses `kernel / 2` as radius, so an even value acts as the next odd one (inference from
  `shaders/surface/sun_cascades.wgsl:67-78`).
- **Debug views.** `ShadowCascades` shows which cascade covers each pixel, `ShadowAtlas` the sun's
  maps with the first cascade in the top-left quarter (`pipeline_config.rs:59-62`;
  `docs/requirements/rendering/REQ-RND-007.md:24`). Both run as pass `shadow_debug`
  (`pipeline_builder/debug.rs:77-78`, `:112-114`). Tests:
  `crates/vibe-engine/tests/render_features/debug_views.rs:63`, `:82` and
  `crates/vibe-engine/tests/render_features/orthographic_view.rs:198`. Their cost is not measured.

### Research

- **Technique and its age.** Shadow maps date from 1978 [Williams 1978](record-sources-m-z.md#williams1978).
  Cascades with one map per depth slice in a texture array, and the practical split
  `z_i = λ n (f/n)^(i/N) + (1−λ)(n + (i/N)(f−n))`, are in [Dimitrov 2007](record-sources.md#dimitrov2007);
  [Zhang 2007](record-sources-m-z.md#zhang2007) credits the split to a 2006 paper, not read. Texel
  snapping and a padded fit ("fit to scene") are in [Microsoft 2018b](record-sources-m-z.md#microsoft2018b)
  and [Microsoft 2018a](record-sources-m-z.md#microsoft2018a); the engine's square is a padded fit
  (inference). PCF is credited to a 1987 paper [Fernando 2005](record-sources-e-l.md#fernando2005); that
  paper and Isidoro 2006 (cited in the code) were not read. Copying a map of still casters before
  drawing moving ones is in [Acton 2012](record-sources.md#acton2012), with scrolling, which the
  engine does not do.
- **State of the art.**
  - Cascades stay in shipped work, with caching and far maps. A 2021 open-world talk uses up to 4
    cascades and 4 "distant" levels, each 4 times larger, the last over 256 km², refreshed over
    several frames, with culling by a shape stretched towards the light and offline per-mesh
    time-of-day visibility [Dybisz 2021](record-sources.md#dybisz2021). A 2025 talk adds a coarse
    1k × 1k map over 128 m ("64 from camera"), updated in 4×4 tiles over 16 frames,
    for probes and ray hits outside the cascades [Leblanc 2025](record-sources-e-l.md#leblanc2025).
  - Virtual (paged) maps. A 2025 thesis builds sun clipmaps with page tables, one shared physical
    texture and wrap-around addressing. Averaged along a camera path in three scenes, with one
    sample per light, its whole system (sun and lamps) costs 0.88 to 2.81 ms on an RTX 4070 Ti
    SUPER (Table 4.3); caching gains a factor of five to ten in complex scenes [Sakmary 2025](record-sources-m-z.md#sakmary2025).
  - Soft shadows. PCSS adds a blocker search and a penumbra estimate [Fernando 2005](record-sources-e-l.md#fernando2005).
    A 2016 hybrid blends frustum-traced hard shadows with PCSS by blocker distance, in the first
    cascade only [Story 2016](record-sources-m-z.md#story2016).
  - Prefiltered maps. Moment maps allow blurring; a frame of the paper's Fig. 1 takes 1.46 ms
    against 1.73 ms with PCF (GPU not named there; the timing section uses a GTX 780). Shadows over
    extremely short ranges can leak slightly [Peters 2015](record-sources-m-z.md#peters2015). No
    2022–2026 source read moves a shipped sun from PCF to moments (inference).
  - Ray tracing. A 2025 talk can fall back to virtual shadow maps for the sun, as sharp shadows far
    away "may not be practical with a BVH" [Narkowicz 2025](record-sources-m-z.md#narkowicz2025). Another casts
    sun rays for reflection hits outside both its maps, on PC in high quality modes [Leblanc 2025](record-sources-e-l.md#leblanc2025).
- **Gap to 2027–2030.** The engine's maps reach 50 m with a default light and 500 m in the Ultra
  tier; the 2021 talk covers 256 km² (inference). Its caching is per cascade and draws the map
  again after 0.1 of the reach, where the sources cache per page or scroll (inference). It has no
  shadow data for places outside the camera's maps,
  which the 2025 talks feed to indirect light (inference).
- **Directions.**
  1. *Keep cascades and close gaps*: scroll the `still` map [Acton 2012](record-sources.md#acton2012),
     add a coarse far map updated over several frames [Leblanc 2025](record-sources-e-l.md#leblanc2025),
     add PCSS [Fernando 2005](record-sources-e-l.md#fernando2005). Needs only WebGPU core. Risk: the
     cost of PCSS grows with the light's size (inference).
  2. *Virtual clipmap with pages in a shared pool* [Sakmary 2025](record-sources-m-z.md#sakmary2025).
     Needs compute, indirect draws and page tables in software, as wgpu has no sparse textures and
     no `MULTI_DRAW_INDIRECT_COUNT` on Metal [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026). Risk:
     complexity, and spikes of page drawing when the camera or the sun moves fast.
  3. *Ray-traced sun near the camera, maps further out*, as in the 2016 hybrid
     [Story 2016](record-sources-m-z.md#story2016). Needs `EXPERIMENTAL_RAY_QUERY`, whose docs name
     Vulkan [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026) (the [architecture page](record-architecture.md)
     covers Metal), and a denoiser. WebGPU has no ray queries [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026).
     Risk: BVH cost for animated content [Narkowicz 2025](record-sources-m-z.md#narkowicz2025).
  4. *Moment maps for wide soft filtering* [Peters 2015](record-sources-m-z.md#peters2015). Needs a
     colour target instead of depth, and a blur pass. Risk: light leaks over short ranges.

  The maintainer decides.

## Lamp shadows (shared maps)

### How it works

- **Layout.** One `Depth32Float` 2D texture array: a spot light takes 1 layer, a point light 6
  (+X, −X, +Y, −Y, +Z, −Z) (`local_shadows.rs:1-6`, `:18-34`). It is not a cube map or an atlas.
- **Assignment, on the CPU before the frame.** Lights with `cast_shadows` are sorted by distance to
  the camera, or to the line of view of an orthographic camera, and take layers nearest first. A
  point light needs 6 free layers; a light that finds none is lit without shadow
  (`local_shadows.rs:59-115`, called from `crates/vibe-engine/src/render/state.rs:382-393`). The
  first layer plus one goes into the lamp's `color.w`, 0 meaning none (`local_shadows.rs:100-109`).
- **Projections.** Perspective, near 0.05 m, far at the light's range, field of view widened by
  0.04 rad "so edge filtering stays inside a layer"; 90° for point faces, `2 × outer_angle` clamped
  to 0.02–3.0 rad for spots (`local_shadows.rs:21-24`, `:129-152`).
- **Drawing.** A layer is cleared and drawn with the sun's depth-only pipelines, without depth
  clamp. Objects are culled by its frustum; transparent ones and those that the lamp excludes are
  left out (`pass/local_shadow_pass.rs`, `run`; `shadow.rs:49-51`).
- **Keeping.** A layer keeps its depth between frames (#1301, REQ-RND-092). It is drawn again when
  its lamp, its projection or its exclusions change, when a caster that is not excluded changes
  inside its frustum, or when nothing shows that its depth is valid: a new array, another scene, a
  missed frame, or a frame whose submission is not confirmed
  (`pass/local_shadow_pass/retained.rs`). A layer that is drawn again draws all its casters, also
  the still ones: there is no second texture for them, as the sun has.
- **Sampling.** The point moves along the normal of the surface, without its normal map. The way is
  5 mm, two texels of the map on each axis times the part of the normal along that axis, and up to
  one texel at the end of the range for the rounding of the depth: as far as the filter reads, for
  any angle of the cone and any slope. Then 3×3 taps one texel apart go
  through the linear `LessEqual` comparison sampler. A point light picks its face by the largest
  axis of the direction (`shaders/surface/lamps_shared_maps.wgsl`).

### Defaults and settings

The slot is `RenderConfig::lamp_shadows`: `SharedMaps { resolution }` or `None`; the default is
`None` (`slots.rs:51-72`, `pipeline_config.rs:236`). `RenderChoices::default()` has it off, a new
project has High (`render_choices.rs:129`, `:153`). Point and spot lights cast no shadow until a
game asks (`light.rs:196`, `:324`). The only setting, `resolution` per layer, is 512 on Low, 1024 on
Medium and High, and 2048 on Ultra (`pipeline_config.rs:98-104`); it holds for every layer
(`local_shadows.rs:47-56`).

### Inputs, outputs and limits

- **Maps.** `Depth32Float`, `resolution²` × `layers_to_keep(used)` layers, one mip. The array is
  made again when more layers are needed, and goes straight to 24 once more than 18 are used, so
  that a light left out can come back (`pass/local_shadow_pass.rs:66-88`, `:99-103`;
  `local_shadows.rs:117-127`). It is not made smaller again (inference from the same lines). With
  all 24 layers (inference): 24 MiB at 512, 96 MiB at 1024, 384 MiB at 2048.
- **Uniform.** `LocalShadowUniform`: 24 matrices and the texel size (`local_shadows.rs:36-57`),
  1552 bytes (inference: 24 × 64 + 16).
- **Graph and bindings.** Node `local_shadows` writes `lamp_shadow_maps` and `lamp_shadows`
  (`pipeline_builder/scene.rs:65-77`). Surface shader group 6: 2 `texture_depth_2d_array`,
  3 uniform, 9 `sampler_comparison` (`shaders/surface/lamps_shared_maps.wgsl:9-11`).
- **Limits.** `MAX_LOCAL_SHADOW_LAYERS = 24`: four point lights or 24 spot lights
  (`local_shadows.rs:18-19`).

### Requirements and decisions

- REQ-RND-058, criterion 8: when layers run out, they go to the lamps nearest the line of view of an
  orthographic camera, the same from 10 m and from 500 m back
  (`docs/requirements/rendering/REQ-RND-058.md:34`); Verified.
- REQ-RND-092: the maps of a still lamp are kept, and a change is seen in the first frame that has
  it (`docs/requirements/rendering/REQ-RND-092.md`); Implemented. REQ-RND-018 had called this "a
  later improvement" (`docs/requirements/rendering/REQ-RND-018.md:54`).
- No decision record for lamp shadows was found.

### Tests and measured costs

- Unit, `local_shadows.rs:165-220`: five tests of the faces, casters only, layer counts,
  nearest first, and REQ-RND-058.
- GPU, `crates/vibe-engine/tests/render_features/shadows.rs:140`, `:167`, `:256`:
  `point_lights_cast_shadows`, `spot_lights_cast_shadows`, `point_light_shadows_reach_every_side`.
  The kept layers: `crates/vibe-engine/tests/render_features/kept_lamp_maps.rs`.
- Measured: Apple M5, 2026-12-20, `objects(2_500)` with lamps that cast no shadow, `local_shadows`
  0.023 ms (`devlog/measurements/2026-12-m5-lamps/README.md:112`).
- Measured in #1301 with lamps that cast shadows, on an RTX 2080 Super: one mover redrew 9 of 24
  faces; with 512 movers, keeping the maps added 0.003 to 0.048 ms to the median CPU time of
  recording (`docs/requirements/rendering/REQ-RND-092.md`, Notes).

### Known limits

- At most 4 point lights; the others shine without shadow (`local_shadows.rs:18-19`).
- One caster that moves makes every layer that it touches draw all its casters again, also the
  still ones (`pass/local_shadow_pass.rs`, `run`).
- No resolution per light: a far lamp gets as many texels as a near one (`local_shadows.rs:47-56`).
- A light inside a closed object, such as a lamp model, is blocked by it
  (`docs/rendering/shadows.md:48`).

### Research

- **Technique and its age.** A light that casts in all directions "must be sectored into multiple
  views", already in [Williams 1978](record-sources-m-z.md#williams1978); six cube faces follow from
  that. Virtual cube maps for many lights, with a resolution per light from its footprint on the
  screen, are in [Olsson 2014](record-sources-m-z.md#olsson2014): a scene with 256 lights in 23 ms on
  a GeForce Titan at 1920×1080 (Fig. 1, which does not say what the time covers).
- **State of the art.**
  - Cached atlases with an update budget. A 2025 phone-to-PC talk keeps spot and point maps in one
    16-bit atlas with tiles sized by distance, octahedral tiles for point lights, static maps drawn
    again only when the light moves or its map size changes, and a priority queue spreading updates
    [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025). The 2021 open-world talk limits map
    refreshes per frame and splits maps into static and dynamic slices
    [Dybisz 2021](record-sources.md#dybisz2021).
  - Virtual pages for lamps share the sun's pool in the 2025 thesis. In one scene on an RTX 4070 Ti
    SUPER, the lamps' draw lists take 0.76 ms and drawing their pages 0.74 ms of 2.61 ms (Table 4.3)
    [Sakmary 2025](record-sources-m-z.md#sakmary2025).
  - Choosing lights. ReSTIR ranks the lights, gives the top N full 1024² maps and the rest 32×32
    imperfect maps. With 10 maps, three scenes take 11.1 to 16.8 ms on an RTX 4090, against 87.6 to
    119 ms with maps for all lights (Table 1) [Zhang 2025](record-sources-m-z.md#zhang2025). Reservoir
    light sampling is from [Bitterli 2020](record-sources.md#bitterli2020).
  - Ray tracing. A 2023 talk shows up to 45 shadowed lights in one scene, most of them ray traced,
    with static shadows from offline data and a variable rate per 2×2 quad [Jimenez 2023](record-sources-e-l.md#jimenez2023). A 2025
    talk shades 941 shadowed area lights at 1080p in 5.51 ms on a PlayStation 5, with one sample per
    pixel and one denoiser [Narkowicz 2025](record-sources-m-z.md#narkowicz2025).
- **Gap to 2027–2030.** The sources reach tens to hundreds of shadowed lights; the engine stops at 4
  point lights (inference). It keeps the maps of still lamps, as the sources do, but has no budget
  for the redraws of a frame and no static part of a map, and one resolution serves every lamp
  (inference).
- **Directions.**
  1. *Cached atlas with priorities*: tiles sized by footprint, octahedral point tiles, static and
     dynamic maps, an update budget [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025). Needs only
     WebGPU core. Risk: the borders of octahedral tiles; moving shadows lag when updates are spread
     (inference).
  2. *Virtual pages shared with the sun* (sun direction 2)
     [Sakmary 2025](record-sources-m-z.md#sakmary2025). Risk: page cost grows with the number of
     lights, and the pool can overflow [Narkowicz 2025](record-sources-m-z.md#narkowicz2025).
  3. *Stochastic choice without ray tracing* [Zhang 2025](record-sources-m-z.md#zhang2025). Needs
     compute and a denoiser or TAA that tolerates noise. Risk: noise and lag.
  4. *Ray-traced lamp shadows* [Narkowicz 2025](record-sources-m-z.md#narkowicz2025),
     [Jimenez 2023](record-sources-e-l.md#jimenez2023). Needs ray queries and acceleration structures
     for animated meshes. Risk: no WebGPU path [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026).

  The maintainer decides.

## Contact shadows

### How it works

In the lit surface shader, for directional light 0 only
(`shaders/surface/contact_screen_space.wgsl:47-116`):

1. Start at `world_pos + normal × bias`, with `bias = 0.005 + view_depth × 0.002` m.
2. March `steps` samples towards the light at `(i / steps)² × max_distance`, denser near the surface.
3. Project each sample; skip it if it is off the screen or behind the camera.
4. Read the depth with `textureLoad` (nearest texel, mip 0) and turn it into distance from the
   camera plane, for perspective or orthographic (`:36-45`).
5. A hit is `bias < depth_diff < thickness + bias`. Occlusion is the largest `1 − i / steps` over
   the hits, and the result is `1 − occlusion × intensity`.

The result is combined with the cascades by `min` (`shaders/surface/shared.wgsl:424-430`). The
feature exists only with sun shadows (`pipeline_builder/features.rs:240-244`, `:424-426`).

### Defaults and settings

The slot is `RenderConfig::contact_shadows`: `ScreenSpace(ContactShadowSettings)` or `None`; the
default is `None` (`slots.rs:74-83`, `pipeline_config.rs:241`). A new project turns it on with
`ContactShadowSettings::default()` (`render_choices.rs:156`, `:193-197`).

| Setting | Code default | Low | Medium | High | Ultra |
|---|---|---|---|---|---|
| `max_distance` (m) | 0.5 | 0.3 | 0.5 | 0.7 | 1.0 |
| `thickness` (m) | 0.1 | 0.1 | 0.1 | 0.1 | 0.15 |
| `steps` | 8 | 4 | 8 | 12 | 16 |
| `intensity` | 0.5 | 0.4 | 0.5 | 0.6 | 0.7 |

Source: `contact_shadows.rs:66-75`, `:89-116`. The tier presets of `from_quality` are used only by
their own tests; no setting reaches them (searched in `crates/`). A new project uses the code
default whatever its tier.

### Inputs, outputs and limits

- **Depth.** The depth pyramid `hiz_pyramid` (`pass/surface_inputs.rs:107`), `R32Float`
  (`depth_prepass/mod.rs:29`), read at mip 0 only (`shaders/surface/contact_screen_space.wgsl:98`).
- **Uniform.** `ContactShadowUniform`, 16 bytes (`contact_shadows.rs:155-166`), filled from the
  slot (`crates/vibe-engine/src/render/extraction/buffers.rs:300-305`). Group 3: 3 uniform,
  4 depth (`shaders/surface/contact_screen_space.wgsl:12-13`). The output is a factor on the sun's
  light; there is no texture.
- **Limits.** `set_steps` clamps to 1–32 (`contact_shadows.rs:129-131`), but the fields are public
  and the uniform copies them without a check (`contact_shadows.rs:174-182`).
- **Darkest result.** `1 − intensity × (1 − 1 / steps)`, 0.5625 with the defaults: the last step
  adds nothing (inference from `shaders/surface/contact_screen_space.wgsl:109-115`).

### Requirements and decisions

No requirement or decision record covers contact shadows alone. REQ-RND-029 tests that each of
their settings changes the picture (`docs/requirements/rendering/REQ-RND-029.md:41`). REQ-RND-043
refuses them in a frame without 3D objects (`docs/requirements/rendering/REQ-RND-043.md:28`).

### Tests and measured costs

- Unit, `contact_shadows.rs:217-298`: seven `test_contact_shadow_*` tests of defaults, presets,
  the uniform and the setters.
- GPU: `crates/vibe-engine/tests/render_features/shadows.rs:229` (contact shadows add detail the
  map misses) and `crates/vibe-engine/tests/render_features/settings.rs:166` (every setting
  changes the picture).
- Measured: no measurement.

### Known limits

- Only objects on the screen cast, and only on directional light 0 (`docs/rendering/shadows.md:54`).
- One fixed thickness in metres; nearest-texel depth only; no jitter; the coarser levels of the
  pyramid are not used (`shaders/surface/contact_screen_space.wgsl:93-106`).
- It runs per lit pixel inside the surface shader, so forward shading pays it per draw (inference).
- The settings are read once before the loop, because llvmpipe crashes otherwise
  (`shaders/surface/contact_screen_space.wgsl:62-64`).
- Finding 35 of the review of 2 December 2026 reported a GL-style depth remap in contact shadows
  (`devlog/research/engine-review-2026-12-02.md:146`). The current shader has no such remap
  (`shaders/surface/contact_screen_space.wgsl:27-45`).

### Research

- **Technique and its age.** The first publication was not found. The earliest dated statement
  read: a 2023 talk and a blog post say that a console game (of 2019, per the blog) was the first
  to use it for sun light [Aldridge 2023](record-sources.md#aldridge2023), [McAllister 2023](record-sources-m-z.md#mcallister2023).
  The talk starts "like SSAO", from a depth texture; the blog calls it a complement to shadow maps.
- **State of the art.**
  - Wave-aligned screen-space shadows (2023, Apache 2.0). Rays march in 2D towards the light's
    projected position, neighbouring pixels share samples in groupshared memory, nothing is random,
    and depth is read with an edge-aware bilinear filter. A 60-sample shadow over the full screen
    costs 0.19 ms at 1440p on a PlayStation 5 [Aldridge 2023](record-sources.md#aldridge2023). The
    released code sets the thickness as a share of non-linear depth (default 0.005)
    [Sony 2023](record-sources-m-z.md#sony2023).
  - Robust marching. Occlusion counts only where the ray is below both point-sampled and bilinear
    depth, against false shadows from stacks of small objects and at edges
    [Stachowiak 2023](record-sources-m-z.md#stachowiak2023-raymarch).
  - Screen traces as the first part of ray-traced shadows. A short, pixel-accurate hierarchical
    trace with a low thickness, then a world ray from where it stopped; 0.47 ms at 1080p on a
    PlayStation 5 [Narkowicz 2025](record-sources-m-z.md#narkowicz2025).
  - Thickness. A 2023 indirect-light paper replaces infinite thickness with a constant and notes
    that a thickness per sample would improve it [Therrien 2023](record-sources-m-z.md#therrien2023). No
    shadow source read estimates thickness per pixel (inference).
- **Gap to 2027–2030.** The sources use edge-aware or point-plus-bilinear depth and can give contact
  detail to important lamps too; the engine reads the nearest texel and shadows the sun only
  (inference). Its cost is unknown, where the 2023 talk reports a fraction of a millisecond.
- **Directions.**
  1. *Fix the current march*: point and bilinear depth [Stachowiak 2023](record-sources-m-z.md#stachowiak2023-raymarch),
     fading of the last samples [Sony 2023](record-sources-m-z.md#sony2023), jitter resolved by TAA
     (inference), the pyramid for longer rays, and selected lamps. Needs only WebGPU core. Risk:
     cost per light and per lit pixel.
  2. *A compute pass per light that writes a mask*, wave-aligned
     [Aldridge 2023](record-sources.md#aldridge2023). Needs a new node before `opaque` and a mask
     texture. The code was tuned for 64-wide waves, so group sizes need checking on Apple GPUs
     (inference). Risk: tuning the thickness for orthographic cameras.
  3. *Screen trace plus ray query*, only together with ray-traced shadows
     [Narkowicz 2025](record-sources-m-z.md#narkowicz2025). Needs ray queries
     [wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026). Risk: none in WebGPU
     [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026).

  The maintainer decides.
