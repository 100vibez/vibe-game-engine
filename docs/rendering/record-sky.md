# Sky and Light from the Sky

This page belongs to the [Renderer Record](record.md). It describes the built-in sky and its
tables of the air, skies from HDR pictures, the light that surfaces get from the sky, and the
background pass. The air between the camera and the surfaces, and the fog of a scene, are on
[Air and Fog](record-air-fog.md). It was read from `develop` at commit `6f12e7e` (22 December 2026).
Paths are relative to `crates/vibe-renderer/src/` unless they start with `crates/`, `docs/` or
`devlog/`. `ADR-0074:81` is line 81 of the ADR-0074 file in `docs/decisions/`; `REQ-RND-054:49` is
line 49 of `docs/requirements/rendering/REQ-RND-054.md`. None of these features has quality tiers.

## How the parts fit together

The sky is not a pass of the frame graph. `SceneSky::update` draws all maps of the sky with its own
encoder and submit, before the passes run, and only when something changes
(`crates/vibe-engine/src/render/state/sky.rs:96-162`, `sky/maps.rs:370-406`). Two passes read the
result: `skybox` (before `opaque`) and `air_volume`, which is described on
[Air and Fog](record-air-fog.md#aerial-perspective-air-volume). Dashed boxes run outside the graph
(`sky/maps/tables.rs:72-99`, `pipeline_builder/air.rs:24-37`, `pipeline_builder/scene.rs:328`,
`:363-376`, `shaders/surface/shared.wgsl:568-588`).

```mermaid
flowchart TD
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6
  classDef cpu stroke-dasharray: 5 5

  tables["tables of the air<br/>drawn once"]:::cpu --> t(["transmittance, multiple scattering,<br/>ground light"]):::res
  input(["Skybox, sun, exposure,<br/>or HDR picture"]):::res --> sky["fs_sky, fs_half<br/>when something changes"]:::cpu
  t --> sky --> cube(["sky cube<br/>256² with mips"]):::res
  t --> table_pass["fs_table<br/>built-in sky with a sun"]:::cpu --> table(["table of the sky<br/>192×108"]):::res
  cube --> filters["fs_matt, fs_mirrored"]:::cpu --> ibl(["matt cube 32²,<br/>mirrored cube 256², 5 levels"]):::res
  t --> air["air_volume<br/>compute, every frame"] --> vol(["air<br/>64×32×32"]):::res
  table & cube --> skybox["skybox<br/>background, sun disc, fog"]
  ibl & vol --> opaque["opaque, transparent, world text<br/>light, then air, then fog"]
  skybox --> opaque
```

## The sky and its atmosphere tables

### How it works

1. **Model.** Hillaire 2020 for the sky; Bruneton and Neyret 2008 for the layout of the
   transmittance table and the light of the ground below the horizon (their equations 14 and 15)
   (`shaders/atmosphere.wgsl:1-12`). Lengths are in kilometres.
2. **Medium.** Ground radius 6360 km, top 6460 km. Rayleigh (5.802, 13.558, 33.1)×10⁻³ /km, scale
   height 8 km. Aerosols scatter 0.06 /km and absorb 0.00666 /km, scale height 1.2 km,
   Cornette-Shanks phase with g = 0.8. Ozone (0.650, 1.881, 0.085)×10⁻³ /km in a tent 30 km wide
   around 25 km. Ground albedo 0.2; viewer 10 m up (`shaders/atmosphere.wgsl:14-54`, `:119-128`).
3. **More aerosols than Hillaire.** His 3.996×10⁻³ /km with a scale height of 1.2 km
   ([Hillaire 2020](record-sources-e-l.md#hillaire2020), Table 1 and section 4) is an optical depth
   of 0.005; the engine's gives about 0.08, a clear day. With the sun at 60 degrees the sky then
   gives a horizontal surface 0.17 of the sun's illuminance. ADR-0040 compares this with the
   clear-sky model of the European Solar Radiation Atlas, which was not read for this record
   (`shaders/atmosphere.wgsl:19-25`, `ADR-0040:38`).
4. **Tables**, drawn once (`sky/maps/tables.rs:72-99`): transmittance 256×64, 40 steps per texel,
   laid out as in Bruneton's 2017 code (`:15-16`, `shaders/atmosphere.wgsl:72-108`); multiple
   scattering 32×32 by sun angle and height, 64 directions × 20 steps, all orders summed as in
   Hillaire 2020, section 5.5 (`:17-18`, `shaders/atmosphere.wgsl:231-258`); sky light on the
   ground 64×1, 256 directions × 40 steps (`:19-21`, `shaders/atmosphere.wgsl:260-280`). Its
   texels are even in the cosine of the sun's angle from −1 to 1 (`shaders/atmosphere.wgsl:139`,
   `:264`): about 1.8 degrees of sun height per texel at the horizon and 14 near the zenith
   (inference, by arithmetic). The code comment's "3.2 degrees" (`sky/maps/tables.rs:19-20`) does not fit
   this.
5. **A direction.** A 40-step march, steps placed by the square of their number, each integrated in
   closed form over the step, as [Hillaire 2015](record-sources-e-l.md#hillaire2015) proposes (slide
   29); a ray that hits the ground sees albedo 0.2 (`shaders/atmosphere.wgsl:151-212`). The code
   comment names section 5.3 of Hillaire 2020 (`:188`), which describes the sky-view table; that
   paper recommends this integration in section 5.5.
   The result is scaled to the scene's sun, held at least 2 degrees high for the scale (`:214-223`).
6. **Sky cube.** `fs_sky` draws six faces, 256² for the built-in sky, and `fs_half` fills the full
   mip chain (`sky/maps.rs:29-35`, `:387-390`, `shaders/cube_filter.wgsl:72`). Clamped to 65504; no
   sun disc (`shaders/sky_maps.wgsl:13-35`).
7. **Table of the sky seen from the ground** (ADR-0074), 192×108. Columns: angle from the sun, 0 to
   180 degrees. Rows: split at the horizon of the ground seen from 10 m (0.0017733 rad below the
   horizontal), square-root spaced towards it (`shaders/sky_table.wgsl:1-66`). Drawn only for the
   built-in sky with a sun (`sky/maps.rs:396-404`). The background reads it; light and reflections
   come from the cube (`ADR-0074:75`).
8. **Which sun.** The first directional light, illuminance = luminance of its colour × intensity
   (`light_uniform.rs:168-180`). Without one the built-in sky is black
   (`shaders/sky_maps.wgsl:18-22`).
9. **When.** All maps are redrawn when the `Skybox`, the sun, the camera's exposure or the picture
   changes, when a waited-for picture arrives, or when a shader file changes
   (`crates/vibe-engine/src/render/state/sky.rs:114-162`); only while a chosen feature shows the sky
   or is lit by it (`pipeline_builder/features.rs:374-380`,
   `crates/vibe-engine/src/render/state.rs:414-420`).

### Defaults and settings

| Setting | Code default and new project | Source |
|---|---|---|
| `Skybox::picture` | `None`: the built-in sky | `sky/skybox.rs:41-50` |
| `Skybox::intensity` | 1, times the camera's exposure | `sky/skybox.rs:27-30`, `crates/vibe-engine/src/render/state/sky.rs:143` |
| `Skybox::illuminance` | 0; the built-in sky ignores it | `sky/skybox.rs:31-37` |
| `DebugSettings::uniform_sky` | `None`; `Some(b)`: one texel of constant light, black background | `pipeline_config.rs:263-266`, `sky/maps.rs:452-453` |

### Inputs, outputs and limits

Outputs: sky cube, table, matt and mirrored cubes, the light bind group of surfaces (group 5), and
the tables with their sampler for the air pass (`sky/maps.rs:320-368`), all `Rgba16Float` (`:39`).
The sky shaders bind parameters, a picture, the cube, a sampler, the three tables and their sampler
(`shaders/sky_maps.wgsl:7-11`, `shaders/cube_filter.wgsl:34-36`). The viewer is fixed at 10 m
because the cube is drawn once for all camera places (`REQ-RND-054:49`).

### Requirements and decisions

REQ-RND-048, the sky without a picture is lit by the scene's sun (Implemented). REQ-RND-054, below
the horizon it shows the ground of the air (Verified). REQ-RND-047, physical units (Implemented).
REQ-RND-074, development builds follow shader files (Implemented; `sky/maps.rs:305-318`). ADR-0040,
light in physical units (accepted 14 December 2026). ADR-0074, the table (15 December 2026).

### Tests and measured costs

Unit: `the_table_of_the_sky_has_the_size_that_its_shader_reads` (`sky/maps.rs:479`),
`the_horizon_of_the_table_is_that_of_the_viewer_of_the_sky` (`:489`). GPU, in
`crates/vibe-engine/tests/render_features/`: `req_rnd_048_the_sky_adds_to_the_sun_what_a_clear_sky_adds`
(`daylight.rs:125`), `req_rnd_047_the_exposure_of_the_camera_scales_all_light` (`:172`),
`req_rnd_048_the_courtyard_is_lit_by_its_sun` (`:224`),
`req_rnd_054_the_horizon_and_the_ground_below_it_are_those_of_the_model` (`horizon.rs:93`),
`req_rnd_054_the_ground_of_the_sky_is_as_bright_as_a_floor_of_its_albedo` (`:147`).

Cost (`ADR-0074:81`): Apple M5, 2560×1440, a floor of 400 km, median whole frames by the clock:
1.54 ms with a still sun, 10.03 ms with a sun that moves every frame, so that all maps are redrawn
each frame. "The maps of the sky, not the table, are what a moving sun costs." The maps alone have
not been timed.

### Known limits

A camera high above the ground still sees the sky from 10 m, with the horizon of the ground lower
than the table puts it (`ADR-0074:78`). A moving sun redraws every map in one frame. A picture sky
has no air and no sun disc (`crates/vibe-engine/src/render/state/sky.rs:164-178`).

### Research

- **Technique and its age.** Precomputed scattering in tables starts with
  [Bruneton 2008](record-sources.md#bruneton2008): transmittance, ground irradiance and a 4D
  in-scattering table, read "in constant time, without any sampling"; the 2017 code changes the
  mappings and adds ozone and a solar spectrum ([Bruneton 2017](record-sources.md#bruneton2017)).
  [Hillaire 2020](record-sources-e-l.md#hillaire2020) drops the 4D table for small tables recomputed
  every frame. The engine uses that paper's medium and sizes but draws tables once and the cube on
  change (inference). The repo says the 2008 paper could not be fetched (`ADR-0072:20`); it was read
  for this record from an archived copy.
- **State of the art.** [Hillaire 2020](record-sources-e-l.md#hillaire2020) updates its four tables in
  0.17 ms in all on an NVIDIA 1080 (Table 2); with the on-screen pass of 0.14 ms, sky and air take
  0.31 ms at 1280×720 (section 7). Updating all tables of the 2008 model with Bruneton's 2017 code
  costs 250 ms, 99 % of it for multiple scattering (section 7).
  No successor was found in 2022-2026 venues, and the Advances programmes of 2022-2026 hold cloud
  talks but no sky-atmosphere talk ([Advances course pages](record-sources.md#advances-course-pages)).
  Mie theory, computed beforehand, gives the medium's phase functions and coefficients, so far on
  the 2008 model; the run time is "very similar" to that model's, since the rendering logic does not
  change, and is not measured ([Schneegans 2024](record-sources-m-z.md#schneegans2024), section 4).
  A wide-spectrum fitted sky for a viewer on the ground needs 550 MB on disk and twice that in
  memory ([Vévoda 2022](record-sources-m-z.md#vevoda2022), section 5.2); a 1000×1000 picture of all
  its 55 channels takes about 600 ms on a 12-core CPU (section 4).
  A production cloud system blends its clouds with the atmosphere's colour
  ([Schneider 2022](record-sources-m-z.md#schneider2022), PDF p. 187); its voxel cloud ray marcher
  costs 2.2 to 4 ms, at 960×540 or below ([Schneider 2023](record-sources-m-z.md#schneider2023),
  PDF pp. 166-172). Table updates spread over 19 frames cost 0.22 ms per frame against 3.50 ms in
  one on an Xbox One, with "a little bit of latency"
  ([Hillaire 2016](record-sources-e-l.md#hillaire2016), section 3.5.1, Table 3).
- **Gap to 2027–2030.** A moving sun costs about 8.5 ms more per frame on the M5 (`ADR-0074:81`)
  against 0.17 ms for the four published tables on an NVIDIA 1080 (inference: methods, work and
  machines differ; the engine's figure also includes the cube and its filtering).
  The viewer is fixed at 10 m where the published models allow any altitude, and the air is not
  shadowed by terrain or clouds (32 jittered samples raise sky and air to 1.0 ms in
  [Hillaire 2020](record-sources-e-l.md#hillaire2020), section 7). These matter for flight,
  mountains and a moving time of day (inference).
- **Directions.**
  1. Per-frame tables as published, with a sky view and a small cube made from it. Prerequisite: a
     light update apart from the sky redraw. Risk: a 200×100 sky view must meet REQ-RND-056
     (inference).
  2. Cached tables, updates spread over frames ([Hillaire 2016](record-sources-e-l.md#hillaire2016)).
     Risk: the sky lags the sun, the reason [Hillaire 2020](record-sources-e-l.md#hillaire2020) gives
     against it.
  3. A medium from Mie theory, made offline ([Schneegans 2024](record-sources-m-z.md#schneegans2024),
     [Jendersie 2023](record-sources-e-l.md#jendersie2023)). Risk: the isotropic assumption after the
     second order may fail for strongly forward media.
  4. Any altitude, parameterised by camera height. Risk: the REQ-RND-054 tests assume 10 m.

  The maintainer decides.

## HDR sky pictures

### How it works

1. **Loading.** A Radiance RGBE `.hdr` file becomes linear RGB floats
   (`crates/vibe-assets/src/hdr.rs:1-5`).
2. **Upload.** `SkyPicture::new` takes an equirectangular picture, middle along −Z, as one
   `Rgba16Float` level; non-finite values become 0, others are clamped to 0..65504; one wider than
   `max_texture_dimension_2d` or of the wrong size is refused (`sky/maps.rs:50-108`). The cube side
   is a quarter of the width, at most 1024, rounded up to a power of two (`sky/maps.rs:103`).
3. **Into the cube.** `fs_sky` reads it at `u = (atan2(x, −z) + rotation)/2π + 0.5`, `v = acos(y)/π`
   (`shaders/sky_maps.wgsl:23-31`); mips and filters follow as for the built-in sky
   (`sky/maps.rs:387-395`).
4. **Calibration** (REQ-RND-049). Texels above 64 times the median of the upper half count as the
   sun; the illuminance of the upper hemisphere on a horizontal surface is measured with them clipped
   (`sky/maps/picture_light.rs:20-62`). With `Skybox::illuminance > 0` the picture is scaled to it
   and its sun clipped (`crates/vibe-engine/src/render/state/sky.rs:214-230`,
   `shaders/sky_maps.wgsl:28-31`); otherwise its values are luminances in cd/m².
5. **Finding the sun** (ADR-0144, editor). The brightest texel above the limit; every texel of at
   least half its value must lie near it, else `Ambiguous`; the direction is their weighted mean;
   at least 256×128 texels (`sky/maps/picture_sun.rs:20-60`).

### Defaults and settings

`Skybox::{picture, rotation, intensity, illuminance}`: `None`, 0 degrees, 1, 0
(`sky/skybox.rs:19-50`). A picture that cannot be loaded gives the built-in sky (test below).

### Inputs, outputs and limits

An `.hdr` in, the sky cube out, up to 1024² per face (`sky/maps.rs:35`, `:103`). Loaded while the
frame waits (`REQ-RND-022:44`). Its sun casts no shadow map; a scene adds a `DirectionalLight` in
the same direction for that (`REQ-RND-022:46`).

### Requirements and decisions

REQ-RND-022, an HDR picture can be the sky (Verified). REQ-RND-049, a picture is set by the
illuminance it gives without its sun (Implemented). REQ-EDITOR-287, the two suns can be lined up
(Implemented). ADR-0144, finding the sun in a sky picture (accepted 21 December 2026).

### Tests and measured costs

Unit: `a_uniform_sky_gives_pi_times_its_luminance` (`sky/maps/picture_light.rs:90`),
`the_sun_of_a_picture_is_cut_off` (`:101`),
`req_editor_287_coarse_neighbours_across_the_seam_are_one_disc` (`sky/maps/picture_sun.rs:76`),
`req_editor_287_missing_for_invalid_input_or_no_peak_above_the_cutoff` (`:95`),
`scenes_from_before_pictures_can_be_read` (`sky/skybox.rs:133`). GPU, in
`crates/vibe-engine/tests/render_features/`: `a_picture_is_the_sky_and_lights_the_scene`
(`lighting.rs:300`), `sky_intensity_changes_the_background_and_its_light` (`:238`),
`a_sky_that_cannot_be_loaded_is_replaced_by_the_built_in_one` (`:332`),
`a_small_sun_in_a_picture_lights_evenly` (`:345`),
`the_brightest_sun_that_a_picture_can_have_does_not_spoil_the_light` (`:419`),
`req_rnd_049_a_picture_of_the_sky_gives_its_illuminance_without_its_sun` (`daylight_picture.rs:37`),
`req_rnd_049_without_an_illuminance_the_values_of_a_picture_are_luminances` (`:59`). No measurement.

### Known limits

No shadows from the picture's sun, no air under a picture sky (`sky/maps.rs:127-141`). The sun
finder can miss a dim second disc below half the peak (`ADR-0144:113-114`).

### Research

- **Technique and its age.** Exposures fused into a radiance map known "up to factor of scale",
  made absolute roughly from the film speed and exposures or exactly against a calibration
  luminaire, stored in Radiance's shared-exponent format
  ([Debevec 1997](record-sources.md#debevec1997), sections 2.2.1, 2.5); such maps light synthetic
  objects ([Debevec 1998](record-sources.md#debevec1998)). RGBE comes from Radiance, begun in 1985:
  about 1 % steps over 76 orders of magnitude ([Ward n.d.](record-sources-m-z.md#wardnd)). The sun is
  17 stops above the sky; pixels above a threshold became a 0.53° directional light at their
  weighted centroid with their total energy ([Stumpfel 2004](record-sources-m-z.md#stumpfel2004),
  sections 1, 5), the rule ADR-0144 uses for the direction (inference). REQ-RND-049 is the lux-meter
  calibration of [Lagarde 2016](record-sources-e-l.md#lagarde2016) (eq. 5-7), with the sun clipped
  (inference).
- **State of the art.** A fisheye sky imager with a neutral density filter matches a sky-scanner
  luminance meter with R² 0.9927, RMSE 7.7 % for luminance from the standard RGB weights, and R²
  0.9973, RMSE 5.3 % for weights matched to the meter, over 738 points up to 23.6 kcd/m²
  ([García 2022](record-sources-e-l.md#garcia2022), abstract);
  panoramas calibrated per channel against a chroma meter's illuminance fit with R² 0.985 to 0.989
  ([Bolduc 2023](record-sources.md#bolduc2023), section 3.4). A calibrated sun is about 1.6·10⁹
  cd/m², above the half-float limit of 65504, so it is replaced by a directional light of
  illuminance (E with sun − E without)/cos θ, shadows by a shadow picture under its shadow mask
  ([Lagarde 2016](record-sources-e-l.md#lagarde2016), sections 5.8.3-6.3). Several bright sources are
  cut out as connected components, one light each
  ([Dastjerdi 2023](record-sources.md#dastjerdi2023), section 4.2). Learned skies are 128² to 256²
  ([Valença 2023](record-sources-m-z.md#valenca2023), section 3.3;
  [Mirbauer 2024](record-sources-m-z.md#mirbauer2024), section 6); trained on clipped captures they need
  an added sun (Mirbauer, sections 2 and 6); the sun direction that the best method of
  [Liang 2025](record-sources-e-l.md#liang2025) estimates from a photo is off by 23.7° on average
  (median 17.5°) on sunny scenes of a test set, against 44.4° to 52.9° for earlier methods
  (Table 2). BC6H holds 4×4 half-float RGB texels in 16
  bytes, cubes included ([Microsoft n.d.](record-sources-m-z.md#microsoftnd)); an 8-bit-per-pixel ASTC
  HDR subset transcodes to it losing "typically a fraction of a dB PSNR"
  ([Binomial 2026](record-sources.md#binomial2026)).
- **Gap to 2027–2030.** A picture in cd/m² keeps at most 65504 of a sun of about 1.6·10⁹, and the
  picture's sun casts no shadow unless a light is added by hand; the practice above derives that
  light from the picture (inference). The picture and cube are Rgba16Float, eight times BC6H
  (inference). Learned skies are not needed: they reach 256² against 12k × 24k captures
  ([Valença 2023](record-sources-m-z.md#valenca2023), section 5) (inference).
- **Directions.** (1) On load, before the clamp, turn the texels above the limit into a shadowed
  directional light: direction from ADR-0144, illuminance from their energy or eq. 10 of
  [Lagarde 2016](record-sources-e-l.md#lagarde2016); prerequisites a rule for `Ambiguous` and the f32
  data; risk a clipped capture understates the sun (inference). (2) Keep pictures relative so the
  peak fits in half floats and apply the calibration as a shader multiplier (Lagarde 2016, section
  5.8.3). (3) BC6H for picture and cube: `texture-compression-bc` is optional (desktops, all Apple9 and
  some Apple7 and Apple8 devices), the
  web's ASTC formats are LDR only and ASTC HDR is native-only in wgpu
  ([WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026),
  [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026)); needs an offline encoder
  and an Rgba16Float fallback; risk: cubes are filtered at run time today (inference). (4) One light
  per bright component instead of `Ambiguous` ([Dastjerdi 2023](record-sources.md#dastjerdi2023));
  risk the cost of more shadowed lights (inference). The maintainer decides.

## Light from the sky (image-based light)

### How it works

1. **Matt cube**, 32² per face: per texel 256 Hammersley samples spread by the cosine, each from a
   sky mip chosen by its probability; it stores irradiance / π (`sky/maps.rs:32`,
   `shaders/cube_filter.wgsl:32`, `:81-122`).
2. **Mirrored cube**, 256² per face, `MIRRORED_LEVELS = 5` for roughness 0 to 1 in steps of 0.25.
   Level 0 copies the sky; the others take 256 GGX samples under N = V = R, with the same choice of
   mip (`sky/maps.rs:29-31`, `:191`, `shaders/cube_filter.wgsl:124-154`).
3. **BRDF table**, 256×256 `Rg16Float` (`brdf_lut.rs:63`, `:146-157`).
4. **In surfaces**, group 5: BRDF table, sampler, matt cube, sampler, mirrored cube
   (`shaders/surface/shared.wgsl:90-94`); mirrored level `roughness × 4` (`:190`, `:255-260`). With
   `IndirectLight::SkyOnly`, reflection probes cover the sky where they exist
   (`shaders/surface/indirect_sky_only.wgsl:1-23`).
5. **Update** with the sky, all together (`sky/maps.rs:370-406`). Reflection probes share the
   filter (`shaders/cube_filter.wgsl:1-3`, ADR-0095).

### Defaults and settings

None: sizes, levels and sample counts are constants (`sky/maps.rs:29-35`,
`shaders/cube_filter.wgsl:32`); the sampler is linear (`sky/maps.rs:228-238`).

### Inputs, outputs and limits

The sky cube in; the two cubes and the BRDF table out, read through group 5.

### Requirements and decisions

REQ-RND-008, sky reflections use the full blur range (Verified); REQ-RND-022; ADR-0095.

### Tests and measured costs

`roughest_surfaces_use_the_last_sky_mip_level` (`ssr/resolve.rs:467`); GPU `metal_reflects_the_sky`
(`crates/vibe-engine/tests/render_features/lighting.rs:162`),
`white_surface_is_as_bright_as_the_sky_that_lights_it` (`:179`). No separate measurement; the
moving-sun frame of the sky section includes the filtering.

### Known limits

Occlusion maps and SSAO dim this light; shadow maps do not (`docs/rendering/ibl.md:20`). With
`SkyOnly` the sky lights interiors as if in the open (`docs/rendering/ibl.md:24`).

### Research

- **Technique and its age.** The split sum: prefiltered cube mips times a BRDF table in two 16-bit
  channels, under N = V = R, which "means we don't get lengthy reflections at grazing angles"
  ([Karis 2013](record-sources-e-l.md#karis2013-course-notes)). The repo also cites Křivánek and Colbert 2008
  (`shaders/cube_filter.wgsl:5-8`), not read for this record.
- **State of the art.** A two-pass filter with precomputed sample tables filters a 128² cube in 0.16
  to 0.73 ms on a GTX 980, by quality ([Manson 2016](record-sources-m-z.md#manson2016), abstract);
  no 2022-2026 replacement was
  found. Nine SH coefficients hold irradiance with average error under 3 %, at most 9 %, for any
  lighting ([Ramamoorthi 2001](record-sources-m-z.md#ramamoorthi2001), section 3.1). A ZH3
  coefficient cuts the error of linear SH by 44 % when stored and by over 17 % to over 23 % when
  guessed from the linear SH, on the authors' test maps
  ([Roughton 2024a](record-sources-m-z.md#roughton2024a), sections 3.4 and 4). Cone occlusion from AO
  applied to SH light removes most of its leaking behind normal-mapped surfaces in a shipped game, as
  described in [Roughton 2024b](record-sources-m-z.md#roughton2024b). Multiple-scattering energy comes
  back from the same BRDF table with little overhead
  ([Fdez-Agüera 2019](record-sources-e-l.md#fdezaguera2019)); anisotropic IBL costs about 50 % more
  than the bent-normal method it replaces ([Cocco 2024](record-sources.md#cocco2024), abstract).
- **Gap to 2027–2030.** Sky light that follows a moving sun within a few frames; no
  multiple-scattering compensation; no sky occlusion beyond SSAO and occlusion maps (inference).
- **Directions.**
  1. A cheap light update apart from the sky redraw: the filter of
     [Manson 2016](record-sources-m-z.md#manson2016) or work spread over frames, with SH irradiance from
     a GPU reduction ([Ramamoorthi 2001](record-sources-m-z.md#ramamoorthi2001)). Risk: 9 % worst case
     under a strong sun.
  2. Multiple-scattering compensation ([Fdez-Agüera 2019](record-sources-e-l.md#fdezaguera2019)). Risk:
     rough metals change; the two GPU tests above need new references on purpose.
  3. Sky occlusion: cones from SSAO ([Roughton 2024b](record-sources-m-z.md#roughton2024b)), and
     ray-queried visibility on native back ends. Ray queries are experimental and native-only in
     wgpu; the changelog records acceleration structures on Metal from v29.0.0, the feature's
     documentation lists Vulkan only ([wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026),
     [wgpu features.rs 2026](record-sources-m-z.md#wgpu-types-features-rs-2026)); WebGPU lists no ray-tracing feature
     ([WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026)). Not tested on the M5.

  The maintainer decides.

## The sky background (skybox pass)

### How it works

1. **Pass.** `skybox` clears the HDR picture to black and draws a full-screen triangle at depth 1.0,
   `LessEqual`, no depth writes, so it shows only where no surface was drawn
   (`pass/skybox_pass.rs:15`, `:70-103`, `:196-222`). It runs after the surface depth and before
   `opaque` (`pipeline_builder/scene.rs:328`, `:363-376`).
2. **Source.** The built-in sky with a sun is read from the table, any other sky from level 0 of the
   cube, in the direction from `inv_view_proj` (`shaders/skybox.wgsl:40-73`).
3. **Sun disc.** Radius 0.004653 rad (0.2666 degrees), radiance = illuminance / (π r²), limb
   darkening `1 − 0.6 (1 − μ)` divided by its mean 0.8, equal in red, green and blue
   (`shaders/skybox.wgsl:14-15`, `:75-92`); built-in sky with a sun only
   (`crates/vibe-engine/src/render/state/sky.rs:164-178`).
4. **Fog.** With fog, the pipeline `fs_fogged` fogs the sky as a point on the far plane
   (`shaders/skybox.wgsl:48-61`, `pass/skybox_pass.rs:57-65`).
5. No air is added; the table holds it (inference from `shaders/skybox.wgsl:40-73`).

### Defaults and settings

None of its own; added when `surface` is `Deferred` or `Forward` (`pipeline_builder/scene.rs:328`).

### Inputs, outputs and limits

Group 0: `SkyboxUniform` (inverse view-projection, camera, parameters, sun; `sky/skybox.rs:90-99`),
sky cube, sampler, table, fog uniform, matt cube (`pass/skybox_pass.rs:105-139`). Writes `hdr`, reads
depth; light clamped to 65504 (`shaders/skybox.wgsl:17`).

### Requirements and decisions

REQ-RND-056, near the horizon as sharp as the model (Verified). REQ-RND-078, the sky seen through
the fog (Verified). ADR-0074, ADR-0129.

### Tests and measured costs

GPU, in `crates/vibe-engine/tests/render_features/`:
`req_rnd_056_the_sky_near_the_horizon_is_as_sharp_as_the_model` (`sky_table.rs:91`),
`req_rnd_056_a_floor_meets_the_sky_without_a_line` (`:147`),
`req_rnd_078_the_fogged_floor_meets_the_sky_without_a_step` (`lit_fog.rs:158`). Within a degree of
the horizontal each row is within 0.5 % of the model, where the cube was off by up to 5.6 %
(`ADR-0074:80`). `skybox` took 0.249 ms on the Apple M5, 20 December 2026, scene `objects(2_500)`,
harness on `7e714a48`, median of six pass measurements
(`devlog/measurements/2026-12-m5-lamps/README.md:119`, `:39-40`, `:46`); pass times are measured one
by one and do not add up to the frame (`:105-107`).

### Known limits

Mirrors reflect the cube, with a softer horizon (`ADR-0074:76`). The sky is fogged over the distance
to the far plane (`REQ-RND-078:35`).

### Research

- **Technique and its age.** A sky-view table around the camera's up, square-root latitude for rows
  near the horizon, sun disc added afterwards ([Hillaire 2020](record-sources-e-l.md#hillaire2020),
  section 5.3). The engine's table follows it (`shaders/sky_table.wgsl:1`) but is drawn from 10 m on
  change, with rows split at the horizon of the ground.
- **State of the art.** No later sky-view method was found. Sun, moon and stars are drawn into the
  environment cubes so that reflections show them ([Hillaire 2016](record-sources-e-l.md#hillaire2016)).
- **Gap to 2027–2030.** A per-frame sky view from the camera's height, and views from space, ray
  marched on screen in 0.33 ms, 0.5 ms in all, in
  [Hillaire 2020](record-sources-e-l.md#hillaire2020), section 7 (inference: needed
  beyond ground level). The sun disc does not reach reflections (`shaders/sky_maps.wgsl:13-35`).
- **Directions.** (1) A per-frame sky view from the camera's height; risk: REQ-RND-056 needs the
  current horizon rows (inference). (2) The sun disc in the cube for reflections; risk: a small
  bright disc can leave dots in the filtered levels, which the filter's mip choice is meant to avoid
  (`shaders/cube_filter.wgsl:5-8`; inference). The maintainer decides.

