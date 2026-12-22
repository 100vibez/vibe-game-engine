# Lights and Units

This page belongs to the [Renderer Record](record.md). It covers the types of light, their
photometric units, their falloff and the exposure of the camera, and says that there are no area
lights. How a surface turns their light into colour is on the [shading page](record-shading.md); the
clusters of lamps are on the [surfaces page](record-surfaces.md) and their shadows on the
[shadows page](record-shadows.md). It was read from `develop` at commit `6f12e7e` (22 December 2026).
Paths are relative to `crates/vibe-renderer/src/` unless they start with `crates/`, `docs/` or
`devlog/`, which are relative to the repository root.

## Light types and units

### How it works

| Type | Unit of `intensity` | Defaults | Notes |
|---|---|---|---|
| `DirectionalLight` | lux | 1 lux, straight down | At most 4 (`light_uniform.rs:13`); the shadow caster goes first (`crates/vibe-engine/src/render/extraction.rs:170-180`) |
| `PointLight` | candela | 1 cd, range 10 m | Range capped at 10⁶ m (`light.rs:171-176`, `light_uniform.rs:10`) |
| `SpotLight` | candela inside the inner cone | 1 cd, 10 m, inner π/8, outer π/6 | `new` sets inner = 0.8 × the angle (`light.rs:278-287`, `:322-323`, `:358-365`) |
| `AmbientLight` | cd/m² | 0.1, white | Without one, (0.1, 0.1, 0.1) (`light.rs:389-398`, `crates/vibe-engine/src/render/extraction.rs:163-168`) |

- **Into the shader.** Colour × intensity goes in as it is (`light_uniform.rs:31`, `:65`, `:78`,
  `:184`), times the camera's exposure factor (`light_uniform.rs:155-166`, ADR-0040).
- **Exposure.** `CameraExposure` in EV100, `exposure() = 1 / (1.2 × 2^EV100)`, default 15; without
  it light is shown as it is (`camera.rs:142-184`). Adapting exposure is on the
  [post-processing page](record-post.md).
- **Falloff.** (clamp(1 − (d/r)²))² / (d² + 10⁻⁴), and nothing beyond the range
  (`shaders/surface/shared.wgsl:268-283`, `:479-481`).
- **Cone.** t = clamp((cos θ − cos outer) / (cos inner − cos outer)); the falloff is t². An inner
  angle not inside the outer gives a hard edge (`shaders/surface/shared.wgsl:292-311`).
- **Fallback.** With no light at all, a sun of π lux from (−0.3, −1, −0.5), which a white surface
  facing it shows as 1 (`crates/vibe-engine/src/render/extraction.rs:190-200`).
- **Shadows and clusters.** Only directional light 0 gets the sun's maps and contact shadows
  (`shaders/surface/shared.wgsl:424-430`); see the [shadows page](record-shadows.md). A pixel reads
  only the lamps of its cluster (`:443-494`; [surfaces page](record-surfaces.md)).
- **Area lights.** None; lamps are points. The design plans rectangles, discs and tubes
  (`docs/rendering/design.md:258`); the roadmap says "No source was studied yet"
  (`devlog/roadmap/render-engine.md:101`; `devlog/roadmap/rendering-backlog.md:148`, `:228`).

### Defaults and settings

The components above; no tiers. Lamp shadows need `RenderConfig::lamp_shadows = SharedMaps`
(`light.rs:288-290`).

### Inputs, outputs and limits

`LampUniform` is 64 bytes: place and range, direction, colour and shadow layer, cone
(`light_uniform.rs:45-56`); a point light is a spot with a cone of all directions (`:65-67`). Lamps
have no count limit (`light_uniform.rs:199-202`). A fifth directional light is not added
(`light_uniform.rs:188-196`); the caller ignores that
(`crates/vibe-engine/src/render/extraction.rs:179`).

### Requirements and decisions

REQ-RND-003 (light direction follows rotation) and REQ-RND-024 (a thousand lamps): Verified.
REQ-RND-047 (lux, cd, cd/m², EV100): Implemented. ADR-0001 (light direction is local to its
entity); ADR-0040 (physical units, a sky lit by its sun, the exposure of the camera).

### Tests and measured costs

**Tests.** `light_uniform.rs:209-253` (`colours_contain_the_intensity`,
`only_directional_lights_have_a_limit`, two tests of the ball around a cone). In
`crates/vibe-engine/tests/render_features/`: `lighting.rs` `point_light_is_local_and_coloured`
(`:59`), `spot_light_only_lights_its_cone` (`:84`), `spot_light_turns_with_its_entity_and_parent`
(`:109`), `each_of_a_thousand_lamps_lights_its_place` (`:210`); `daylight.rs:172`
`req_rnd_047_the_exposure_of_the_camera_scales_all_light`.

**Measured.** On an Apple M5 (macOS 27.3, Metal, deferred, 1920×1080, 20 December 2026), adding
1,024 unshadowed point lights of 20 cd and range 3.375 m to `objects(2_500)` costs 0.736 ms more
per frame (median of six path means; limit 1.0 ms), clustering and shading together
(`devlog/measurements/2026-12-m5-lamps/README.md:1`, `:5`, `:9`, `:50`, `:64`). Spot lights,
forward rendering and other GPUs are not measured (`:68`).

### Known limits

- No area lights and no light profiles (none found in `crates/vibe-renderer/src`). The range always
  cuts light to zero, also where inverse-square light would still show.
- `docs/rendering/design.md:257` says "lumen for lamps"; the code uses candela (`light.rs:171`,
  `:278`), as `docs/rendering/light-units.md:10` does.

### Research

- **Technique and its age.** The units and the exposure follow
  [Lagarde 2014](record-sources-e-l.md#lagarde2014): punctual lights in lumens, profiled lights in
  candela, sun in lux, sky and emission in cd/m², area lights in lumens, cd/m² or EV (§4.3,
  Table 8); a maximum luminance of 1.2 × 2^EV100 (§5.1, Listing 28), which is the engine's exposure
  (inference). It argues for area lights as "all real world sources have a physical shape" (§4.7).
  The origin of the engine's falloff and cone is not stated in the repository. Area lights by
  linearly transformed cosines (LTC) date from 2016; the paper was not read, its talk was: a
  clamped cosine under a 3×3 matrix stands for a GGX lobe, 0.9 ms for diffuse and specular at
  1080p on a PS4, and area-light shadows are "an open research problem"
  [Hill 2016](record-sources-e-l.md#hill2016).
- **State of the art.**
  - LTC "remain today's leading approach". Anisotropic GGX needs an 8⁴ table (176 KB against
    112 KB), and fetching and inverting its matrix takes 0.610 ms full screen at 1080p on an
    RTX 2080, about four times the isotropic cost (Table 1) [KT 2022](record-sources-e-l.md#kt2022).
    With glints under a rectangle light, a frame of one full-screen plane takes 2.8 ms against
    1.7 ms without glints, at 3840×2160 on an RTX 4090 (Table 1) [Kneiphof 2024](record-sources-e-l.md#kneiphof2024).
  - Area-light shadows: an analytic result times a denoised ratio from 1 to 4 rays per light and
    pixel [Heitz 2018](record-sources-e-l.md#heitz2018); sampling by projected solid angle, with
    frames of 0.91 to 1.47 ms against 0.74 ms for solid-angle sampling (1440², 2 samples per pixel,
    RTX 2080 Ti, Fig. 1) [Peters 2021](record-sources-m-z.md#peters2021).
  - Many lights: reservoir resampling over millions of emissive triangles
    [Bitterli 2020](record-sources.md#bitterli2020). A 2025 talk shades 941 shadowed area lights at
    1080p on a PS5 in 5.51 ms for all direct light
    [Narkowicz 2025](record-sources-m-z.md#narkowicz2025);
    a tile-based variant with shadow maps adds 0.66 ms of direct light over sun-only lighting on
    an Adreno 610 in a scene that looks the same, and 1.5 ms with 50 local lights in view (1 sample
    per pixel) [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025). With photometric polygonal
    lights a frame takes 0.41 ms at 1080p on an RTX 2080 Ti, diffuse only and without shadows (Table 1)
    [Luksch 2020](record-sources-e-l.md#luksch2020).
  - Units: `KHR_lights_punctual` uses candela and lux and recommends the falloff
    max(min(1 − (d/range)⁴, 1), 0) / d² [Khronos 2026a](record-sources-e-l.md#khronos2026a). The draft
    `EXT_lights_area` has one-sided rectangles and discs in cd/m²
    [Khronos 2025b](record-sources-e-l.md#khronos2025b); OpenPBR gives emission in cd/m²
    [ASF 2026](record-sources.md#asf2026). A shipped game, as described in
    [Yasutomi 2025](record-sources-m-z.md#yasutomi2025-v1-1), takes light values from measurements and
    notes real scenes above 10,000 nits without the sun.
- **Gap to 2027–2030.** Area lights with GGX-consistent highlights and soft shadows are expected,
  and many shadowed lights move to stochastic sampling with denoising (inference, from the sources
  above). The engine's units match except for area lights, and its falloff window
  (1 − (d/r)²)² differs from glTF's (inference).
- **Directions.**
  1. *LTC rectangles and discs*, unshadowed or with the shared maps. Needs 64×64 tables, 112 KB in
     all [KT 2022](record-sources-e-l.md#kt2022), in core WebGPU, and cluster bounds for a
     rectangle. Risk: horizon clipping and numerical stability, which fill most of the 2016 talk.
  2. *LTC with ray-traced shadows* by the ratio estimator [Heitz 2018](record-sources-e-l.md#heitz2018).
     Needs wgpu's experimental ray queries (acceleration structures on Metal since v29.0.0)
     [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026) and a denoiser; WebGPU has no ray queries
     [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Risk: experimental API; option 1 stays the fallback.
  3. *Stochastic many-light direct lighting* that treats points and areas alike. Needs ray queries
     or a shadow-map atlas, temporal denoising and blue noise. Risk: noise; touches clusters,
     shadows and indirect light.
  4. *Units only*: align the falloff with glTF or document the difference, and correct
     `docs/rendering/design.md:257`.

  The maintainer decides.
