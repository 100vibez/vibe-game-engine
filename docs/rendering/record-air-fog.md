# Air and Fog

This page belongs to the [Renderer Record](record.md). It describes the air between the camera and
the surfaces (aerial perspective) and the fog of a scene. The sky whose tables fill the air, and the
light of the sky that lights the fog, are on [Sky and Light from the Sky](record-sky.md). It was read
from `develop` at commit `6f12e7e` (22 December 2026). Paths are relative to
`crates/vibe-renderer/src/` unless they start with `crates/`, `docs/` or `devlog/`. `ADR-0072:87` is
line 87 of the ADR-0072 file in `docs/decisions/`; `REQ-RND-078:35` is line 35 of
`docs/requirements/rendering/REQ-RND-078.md`. Neither feature has quality tiers.

## How the parts fit together

The air is one compute pass, `air_volume`, early in the frame; it reads the tables of the
[sky](record-sky.md#the-sky-and-its-atmosphere-tables) (`pipeline_builder/air.rs:24-37`,
`sky/maps.rs:127-141`). Fog has no pass: the shaders that draw surfaces, the background, sprites and
world text apply it. A lit surface takes its light, then the air, then the fog
(`shaders/surface/shared.wgsl:568-588`). Sprites are fogged but not seen through the air
(`ADR-0072:89`, `ADR-0129:78`).

```mermaid
flowchart TD
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  tables(["tables of the air and the sun<br/>from the sky maps"]):::res --> air["air_volume<br/>compute, every frame"]
  air --> vol(["air<br/>64×32×32"]):::res
  fog(["FogSettings<br/>fog uniform"]):::res
  matt(["matt cube of the sky"]):::res
  vol --> surf["opaque, transparent, world text<br/>light × through air + air light,<br/>then through fog + fog light"]
  fog & matt --> surf
  fog & matt --> skybox["skybox, fs_fogged<br/>sky fogged at the far plane"]
  fog & matt --> sprites["sprites<br/>fog, no air"]
```

## Aerial perspective (air volume)

### How it works

1. **Volume** fitted to the view: 32 columns × 32 rows × 32 slices, the size of Hillaire 2020,
   section 5.4, with 2 steps per slice (`air_volume.rs:4-31`). Slice middles at
   `32 km × ((i + 0.5)/n)²`: the first 7.8 m away, the last 31 km (`shaders/air_range.wgsl:4-17`, `air_volume.rs:6-8`).
2. **Filling.** One thread per column marches from the camera, or from the plane of an orthographic
   one, through the sky's media, phase functions and tables, each step integrated in closed form as
   in the [sky](record-sky.md#how-it-works) (the code comment names section 5.3 of Hillaire 2020,
   `shaders/air_volume.wgsl:110`).
   Each slice stores in-scattered light per km (left half) and optical depth per km per channel
   (right half) (`shaders/air_volume.wgsl:1-124`). The air goes on below the ground so readings near
   y = 0 stay right (`:35-48`); the camera's height above y = 0 is its height above ground (`:91-92`).
3. **Reading.** Surfaces project their point and apply `through = exp(−depth_per_km × d)`,
   `light = light_per_km × d`; beyond the last slice the air goes on uniform
   (`shaders/surface/air_volume.wgsl:8-36`). Air before fog (`shaders/surface/shared.wgsl:568-588`).

### Defaults and settings

| Setting | Code default and new project | Source |
|---|---|---|
| `aerial_perspective` | `Volume(AirVolumeSettings::default())`: 32, 32, 32, 2; `RenderChoices::aerial_perspective` true | `slots.rs:136-149`, `air_volume.rs:21-31`, `render_choices.rs:135`, `:150-163` |
| `RenderConfig::for_2d()` | `None` | `pipeline_config.rs:323` |

One switch in the editor (`crates/vibe-editor/src/shell/project_settings/table.rs:244-249`).

### Inputs, outputs and limits

- Output `air`: 3D `Rgba16Float`, `(2 × columns) × rows × slices`, 64×32×32 or 512 KB by default
  (`pass/air_volume_pass.rs:21`, `:113-131`; `ADR-0072:41`).
- Inputs: the tables and the sun from `SkyMaps::air`; for a picture sky, a uniform sky or no sun the
  volume lets everything through (`sky/maps.rs:127-141`).
- Workgroup 8×8×1, dispatch `ceil(columns/8) × ceil(rows/8) × 1` (`pass/air_volume_pass.rs:23`,
  `:237`). Surfaces read it at group 6, bindings 10 and 11 (`shaders/surface/air_volume.wgsl:5-6`);
  one texture instead of two kept them at 15 of 16 sampled textures when the volume was added
  (`ADR-0072:41`). With every feature on, the forward pass now binds all 16
  (`docs/requirements/rendering/REQ-RND-087.md:77`).
- Chosen when a lit surface, the transparent pass or world text reads it; then it runs every frame
  (`pipeline_builder/features.rs:297-305`).

### Requirements and decisions

REQ-RND-055, surfaces are seen through the air of the sky without a picture (Verified). ADR-0072,
the air volume (accepted 14 December 2026). ADR-0135, orthographic cameras see along their view.

### Tests and measured costs

Unit `req_rnd_055_the_air_is_a_choice_that_is_on_by_default` (`render_choices.rs:296`). GPU, in
`crates/vibe-engine/tests/render_features/aerial_perspective.rs`:
`req_rnd_055_a_far_surface_is_seen_through_the_air_of_the_model` (`:158`),
`req_rnd_055_at_the_scale_of_a_courtyard_the_air_is_nearly_invisible` (`:198`),
`req_rnd_055_with_a_picture_of_the_sky_surfaces_are_seen_as_they_are` (`:228`),
`req_rnd_055_an_orthographic_view_sees_the_air_from_its_plane` (`:251`). A floor 1 to 21 km away is
within 0.2 % in transmittance and 1 % in in-scattering of a CPU copy of the model (`ADR-0072:85`).

Cost: Apple M5, Sponza at 2560×1440, every effect on, whole frames, nine runs each: 22.21 ms with
the air, 21.88 ms without, within runs that vary by about 0.5 ms (`ADR-0072:87`). Pass `air_volume`
0.227 ms on the M5, 20 December 2026, `objects(2_500)` (`devlog/measurements/2026-12-m5-lamps/README.md:114`).

### Known limits

Not shadowed: the air inside buildings is lit by the sun (`ADR-0072:88`, `REQ-RND-055:48`). Sprites
are not seen through it (`ADR-0072:89`). Built-in sky with a sun only. The sky is seen from 10 m,
the volume from the camera (`ADR-0072:90`).

### Research

- **Technique and its age.** Frustum volumes ("froxels") come from volumetric fog
  ([Wronski 2014](record-sources-m-z.md#wronski2014), [Hillaire 2015](record-sources-e-l.md#hillaire2015)).
  [Hillaire 2020](record-sources-e-l.md#hillaire2020) fills one from the sky's tables: 32×32 over the
  screen, 32 slices over 32 km, one mean transmittance in alpha (section 5.4), 30 steps, 0.04 ms on
  an NVIDIA 1080 (Table 2). The engine keeps optical depth per channel instead.
- **State of the art.** Shadowed air is ray marched with jitter and temporal smoothing; with 32
  samples sky and air take 1.0 ms ([Hillaire 2020](record-sources-e-l.md#hillaire2020), section 7).
  Masks that are blue noise in space and time cut the error of a stochastic march through a cloud
  to RMSE 0.16 from 0.25 for 2D blue-noise masks, with an exponential moving average (α = 0.1) over 64 frames
  ([Wolfe 2022](record-sources-m-z.md#wolfe2022), Figure 1); at one sample per pixel they converge
  better than white noise only for pixels that do not move (section 1).
- **Gap to 2027–2030.** Shadowed air for shafts and interiors, and one representation of
  in-scattering and transmittance for air, fog, particles and transparent surfaces
  ([Hillaire 2015](record-sources-e-l.md#hillaire2015), [Mueller 2026](record-sources-m-z.md#mueller2026))
  (inference).
- **Directions.** (1) A sun shadow term while filling, or the sun's shadow marched per pixel with
  jitter and TAA; risk: 32 slices over 32 km are too coarse for room-scale shafts (inference).
  (2) Merge with a froxel fog volume ([Fog](#fog)); risk: a 3D texture more where surfaces use 15 of
  16. (3) Keep the volume for open scenes and leave shafts to the fog. The maintainer decides.

## Fog

### How it works

1. **Amount**, on an equivalent distance `s` in metres: linear `1 − clamp((end − s)/(end − start))`,
   exponential `1 − e^(−density·s)`, exponential squared `1 − e^(−(density·s)²)`
   (`shaders/fog.wgsl:54-74`).
2. **Height.** Above `base_height` the density falls by `e^(−falloff (y − base))`, below it is
   constant; `s` is the distance times the mean density along the ray, in closed form, with a branch
   for nearly level rays (`shaders/fog.wgsl:75-104`, `:178-227`).
3. **Light.** Lit fog (default): `albedo × (sun × HG(g, cos θ) + sky + ambient)`, `sky` the mean of
   the matt cube up and down; unlit fog: `color` (`shaders/fog.wgsl:106-123`,
   `shaders/skybox.wgsl:94-100`). The sun is the first directional light
   (`crates/vibe-engine/src/render/extraction/buffers.rs:149-160`).
4. **Result.** `light × through + fog_light × amount` (`shaders/fog.wgsl:234-245`), after the air
   (`shaders/surface/shared.wgsl:568-588`). No pass: `opaque`, `transparent`, world text, the
   background (`fs_fogged`) and sprites apply it.

5. **A curve by distance** (mode `Curve`, REQ-RND-159). The settings carry up to 24 knots: a
   distance and the optical depth for red, green and blue, with a second depth for the ray that
   looks away from the sun. The depth is 0 at the camera, straight between the knots, and goes on
   with the last slope. What comes through is `e^(−depth)` for each colour, what is added
   `color × (1 − through)`. With a second colour, both ends are computed whole and blended by
   `smoothstep` of the cosine between the ray and the way to the sun, between two angles
   (`fog_by_curve` in `shaders/fog.wgsl`, `fog/curve.rs`, `fog/uniform.rs`). Density, height and
   clear distance play no part in this mode.
6. **More air for a surface** (REQ-RND-160). A look of surfaces can carry an optical depth that is
   added to that of the pixel's distance (`fog_with_more` in `shaders/fog.wgsl`, `look_air` in
   `shaders/surface/look_bands.wgsl`); in the three older modes it multiplies what comes through.
7. **The sky.** `over_sky` (default true) says whether the background, the glow of the sun and the
   sky that level water mirrors are seen through the fog (`fog_over_sky`).

### Defaults and settings

`FogSettings` is a resource read from a scene entity, not part of `RenderConfig`
(`docs/rendering/post-processing.md:136`). Defaults (`fog.rs:164-182`): `enabled` false, `mode`
`ExponentialSquared`, `color` (1, 1, 1) (albedo when lit, light when not; `fog.rs:123-126`),
`density` 0.01, `start` 10, `end` 100, `height_falloff` 0.1, `base_height` 0, `lit` true,
`anisotropy` 0.6, clamped to ±0.9 (`fog.rs:158-162`, `fog/uniform.rs:98`), `clear_distance` 0 (REQ-RND-151), `over_sky` true, `curve` without knots (REQ-RND-159). A new project has no fog.

### Inputs, outputs and limits

`FogUniform`, 896 bytes with the 24 knots of the curve twice (`fog/uniform.rs`): group 6, binding 0 in surfaces
(`shaders/surface/shared.wgsl:97`); group 0, binding 4 in the background
(`pass/skybox_pass.rs:105-139`). A fogged pixel reads the matt cube twice more and computes one phase
function; without fog nothing changes (`ADR-0129:78`).

### Requirements and decisions

REQ-RND-032, ambient light and fog read with the rules of a component (Verified). REQ-RND-077, fog
lit by its sun and sky (Verified). REQ-RND-078, the sky seen through the fog (Verified). REQ-RND-058,
an orthographic camera draws the same picture from any distance (Verified; a test of fog on
sprites). ADR-0129, lit fog measured along the way, covering the sky. REQ-RND-159, the fog by a curve of
optical depth by distance for each colour, with two colours by direction; REQ-RND-160, the air that
a surface stands for; ADR-0229, both as numbers of the fog and of a look (Implemented).

### Tests and measured costs

Unit, `fog/tests.rs`: `test_fog_settings_default`, `test_fog_settings_linear`,
`test_fog_settings_exponential`, `test_fog_settings_exponential_squared`,
`test_fog_settings_with_height_fog`, `test_fog_uniform_from_settings`,
`req_rnd_077_the_uniform_carries_the_sun_and_the_ambient_light` (`:89`),
`req_rnd_077_a_scene_from_before_gets_lit_fog` (`:103`), `test_fog_uniform_mode_values`,
`test_fog_uniform_size` (`:132`), `test_fog_uniform_alignment`. GPU, in
`crates/vibe-engine/tests/render_features/`:
`req_rnd_077_the_fog_towards_the_sun_is_brighter_and_has_its_colour` (`lit_fog.rs:84`),
`req_rnd_077_unlit_fog_keeps_its_colour` (`:113`),
`req_rnd_078_the_fogged_floor_meets_the_sky_without_a_step` (`:158`), `fog_hides_distant_objects`
(`lighting.rs:367`), `req_rnd_058_sprites_at_one_depth_have_the_same_fog`
(`orthographic_view.rs:156`). The curve: `fog/tests/curve.rs`, `fog_curve.rs`, `fog_curve/sky.rs`;
the air of a look: `air_of_a_look.rs`, `look.rs`. Timing of a trial curve of 17 knots and two
colours on the grey model of a route, RTX 2080 SUPER, release, median of 300 frames, two rounds:
no difference to a frame without fog at 1920 × 1080 (lowest 0.61 and 0.59 ms against 0.61 and
0.58), 0.87 and 0.86 ms against 0.80 and 0.80 at 2560 × 1440 in the lowest (issue #1681). A phone
was not measured.

### Known limits

Not shadowed and without the light of lamps, unless [light in the air](#light-in-the-air) is on. No local
volumes, no variation other than with height (inference from `shaders/fog.wgsl:54-104`). The sky is
fogged over the distance to the far plane (`REQ-RND-078:35`). Light in the air does not read the
curve. The fog of a curve and the air of the sky model lie over each other if a scene has both;
the engine says so in the log (`render/state/sky/two_airs.rs`).

### Research

- **Technique and its age.** Height fog in closed form; the repo cites Wenzel 2006 and Quílez
  (`shaders/fog.wgsl:85`, `ADR-0129:20-21`); Wenzel 2006 was not read for this record. Quílez's form
  divides by `rd.y` and is singular for level rays ([Quílez 2010](record-sources-m-z.md#quilez)); the
  engine's has a branch for them (`shaders/fog.wgsl:75-81`). Henyey and Greenstein 1941, the phase
  function, is cited by the repo (`:106-107`) and was not read.
- **State of the art.** Froxel fog, shadowed by the sun's cascades, lit by local lights, integrated
  front to back and read with one 3D lookup by opaque and transparent surfaces, about 1.1 ms in all
  ([Wronski 2014](record-sources-m-z.md#wronski2014), PDF p. 47; the platform of that figure is not
  stated). The physically based version: 64 slices, reprojection with a 5 % blend,
  energy-conserving slices, 0.83 ms with 16×16-pixel tiles to 2.95 ms with 8×8 at 900p on a PS4
  ([Hillaire 2015](record-sources-e-l.md#hillaire2015), slides 12, 23, 29, 36). A shipped game of 2026
  keeps what its talk calls "the pretty much standard froxel grid based approach" for volumetric
  fog; its new effects are ray marched per pixel, with moment-based volumetric shadows whose
  sampling costs about 30 % of the regular shadow sampling, and joined with order-independent
  transparency through transmittance functions, as described in
  [Mueller 2026](record-sources-m-z.md#mueller2026) (PDF pp. 22, 45, 95). Fog
  droplets scatter as Henyey-Greenstein plus Draine lobes set by droplet size
  ([Jendersie 2023](record-sources-e-l.md#jendersie2023)).
- **Gap to 2027–2030.** Shadowed, spatially varying fog in a frustum volume with reprojection, local
  volumes, shadows cast by media; the engine has analytic, unshadowed fog (inference from the
  sources above).
- **Directions.**
  1. Froxel fog merged with the air volume: height fog and local volumes lit per froxel by the
     cascades and the sky's irradiance, reprojected with jitter
     ([Hillaire 2015](record-sources-e-l.md#hillaire2015), [Wolfe 2022](record-sources-m-z.md#wolfe2022)).
     Core WebGPU suffices; the engine already writes a 3D storage texture
     (`pass/air_volume_pass.rs:113-131`). Risks: ghosting of moving lights, a full surface bind
     group, no light list for local lights (inference).
  2. Volumetric shadow maps for media ([Hillaire 2015](record-sources-e-l.md#hillaire2015),
     [Mueller 2026](record-sources-m-z.md#mueller2026)). Risk: memory; particle voxelisation needs
     atomics, portably through a storage buffer (inference).
  3. Keep analytic fog for 2D frames and low-end targets beside either.

  The maintainer decides.

## Light in the air

Added on 24 December 2026, after the commit that the rest of this page was read from.

- **What.** Lamps with their shadow maps, and the shadows of the sun, in lit exponential fog. The slot `lit_air`: `None` (default) or `Volume`. REQ-RND-094, [ADR-0174](../decisions/ADR-0174-light-of-lamps-in-the-air.md).
- **Pass.** `lit_air` (compute), after the shadow maps and the air. `fill_volume` fills 160 × 90 × 48 cells over 64 m; `fill_patches` fills up to 16 patches of 64 × 64 × 8 cells close to lamps (`shaders/lit_air.wgsl`, `pass/lit_air_pass.rs`, `lit_air.rs`).
- **Texture.** One `Rgba16Float` 3D texture with the air of the sky, the volume and the patches, 14.4 MB. Surfaces bind it at group 6, bindings 10, 11 and 18. Its alpha holds how much of the fog has no sun; readers apply the phase function.
- **No history.** Samples at equal angles from the lamp make the inverse square exact in each cell. The method is known from path tracing; its paper was not read for this record.
- **Cost.** With lamps and without probes, 0.65 to 0.98 ms on an RTX 2080 SUPER at 2560 × 1440. With probes and without lamps, 0.51 to 0.62 ms there and 0.72 to 1.03 ms on an Apple M5, as differences of whole frames. Lamps and probes together are not measured.
- **Light around the air.** Added on 26 December 2026: with probes, the fog has the light of its place in place of that of the open sky, read in the cells of the volume (`shaders/lit_air_probes.wgsl`, `pass/lit_air_pass/around.rs`). It takes one more texture of 160 × 90 × 48 cells, 5.5 MB. REQ-RND-109, [ADR-0190](../decisions/ADR-0190-the-light-around-the-air.md).
- **Gap.** No media that differ from place to place, no shadows cast by the fog, and light that the fog turns once does not light other fog.
