# Shading and Materials

This page belongs to the [Renderer Record](record.md). It covers how a lit surface turns light into
colour: the specular and the diffuse part of the BRDF, the material and its textures, and the BRDF
table. The light types and their units are on the [lights page](record-lights.md). The passes that
run this code, the G-buffer and the clusters of lamps are on the [surfaces page](record-surfaces.md). It was read from `develop` at commit `6f12e7e`
(22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start with
`crates/`, `docs/` or `devlog/`, which are relative to the repository root.

```mermaid
flowchart TD
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6
  mat(["material, five textures"]):::res --> lightof["light_of<br/>roughness, F0"]
  lut(["BRDF table"]):::res --> energy["surface_energy<br/>reflected, repeated, entered"]
  lightof --> energy
  lights(["suns, lamps of the cluster<br/>see the lights page"]):::res --> brdf["calculate_brdf<br/>GGX × Smith × Schlick × repeated<br/>+ Lambert × entered"]
  sky(["ambient, matt and mirrored surroundings"]):::res --> around["albedo × (ambient + entered × matt)<br/>+ reflected × mirrored"]
  energy --> brdf & around
  brdf & around --> sum["+ emission, air, fog<br/>clamped at 65504"] --> hdr(["hdr"]):::res
```

All of it is one set of functions in `shaders/surface/shared.wgsl` (`:1-7`). `opaque`, forward or
deferred, `transparent` and world text call the same `light_of` (`shaders/surface/forward.wgsl:236`,
`shaders/surface/deferred.wgsl:52`, `shaders/surface/text.wgsl:204`;
`docs/decisions/ADR-0006-light-and-frame.md:48`).

## The specular BRDF

### How it works

- **D.** GGX, α = roughness²: α² / (π ((N·H)² (α² − 1) + 1)²)
  (`shaders/surface/shared.wgsl:148-161`).
- **V.** Height-correlated Smith, as G / (4 N·L N·V): 0.5 / (N·L √(N·V² (1 − α²) + α²) +
  N·V √(N·L² (1 − α²) + α²)) (`:163-171`; the comment cites "Heitz 2014").
- **F.** Schlick with the fifth power, on H·V (`shaders/surface/shared.wgsl:178-182`, `:387`).
- **Parameters.** Roughness is clamped to [0.04, 1]; F0 = mix(0.04, base colour, metallic), 0.04
  being the reflectance of a refractive index of 1.5 (`:24-26`, `:547-548`).
- **Light reflected more than once.** `surface_energy` reads the [BRDF table](#the-brdf-table-lut)
  at (N·V, roughness) as scale A and bias B, once per pixel for all lights
  (`shaders/surface/shared.wgsl:207-213`, `:231-242`, `:549`). With E = A + B:
  - `repeated = 1 + F0 (1/E − 1)` multiplies the GGX lobe of every sun and lamp (`:238`, `:388`);
  - `reflected = (F0 A + B) × repeated` multiplies the mirrored surroundings (`:239`, `:566`).
- **Direct light.** `calculate_brdf` returns 0 when N·L ≤ 0 or when the surface without its normal
  map faces away; otherwise (diffuse + D V F repeated) × radiance × N·L
  (`shaders/surface/shared.wgsl:362-395`).
- **Surroundings and output.** The prefiltered sky is read at mip roughness × 4 (`:190`, `:258`;
  probes are on the [indirect page](record-indirect.md)). The sum is clamped to 65504, the largest
  half float; the luminance of the mirrored part is kept for SSR (`:21`, `:586-588`).

### Defaults and settings

No setting and no tiers. `MIN_ROUGHNESS = 0.04` and `DIELECTRIC_F0 = 0.04` hold everywhere
(`shaders/surface/shared.wgsl:24`, `:26`).

### Inputs, outputs and limits

The inputs of one pixel come from the [G-buffer](record-surfaces.md#g-buffer) or the forward draw.
The table is group 5, bindings 0 and 1 (`pbr/bindings.rs:111-119`). One GGX lobe, and a second one
for a clear coat (`shaders/surface/coat_layer.wgsl`, ADR-0223): no anisotropy, sheen, specular
colour or index of refraction is found in `shaders/surface/` or in `Material` (`material.rs`).

### Requirements and decisions

- ADR-0006, section 1: GGX with height-correlated Smith "for lamps and for the sky", and "the
  factor of Turquin". White metal in a white world went from 73.7% to 99.9% of the path tracer,
  gold in the sun from 73.7% to 101.7% (`docs/decisions/ADR-0006-light-and-frame.md:19-28`).
  Turquin 2019, Fdez-Agüera 2019 and Lagarde and de Rousiers 2014 were read in parts, Heitz 2014 not
  (`:75`). Rough diffuse and the occlusion of reflections were not compared (`:86`). ADR-0005 and
  ADR-0007 govern changes. REQ-RND-008, sky reflections use the full range of blur: Verified.

### Tests and measured costs

**Tests** in `crates/vibe-engine/tests/render_features/`: `lighting.rs`
(`directional_light_brightens_surfaces_facing_it` `:27`, `four_directional_lights_add_up` `:36`,
`metal_reflects_the_sky` `:162`); `materials.rs` (`roughness_and_metallic_change_shading` `:39`,
`smooth_surfaces_have_a_bright_highlight` `:78`, `extreme_highlights_do_not_spoil_the_picture`
`:96`); `reference.rs` `light_is_read_before_tone_mapping`: a smooth white metal shows skies of
0.25, 1 and 20 within 2% (`:52-60`). **Measured.** No cost of the BRDF alone; `opaque` is on the
[surfaces page](record-surfaces.md).

### Known limits

- Dielectrics have a fixed F0 of 0.04 (`shaders/surface/shared.wgsl:26`, `:548`).
- Occlusion darkens mirrored and matt light alike; reflections have no occlusion of their own
  (`shaders/surface/shared.wgsl:559`, `:566`).
- The colour of the repeated light is F0 itself (`:238`), the simplest form of the factor
  (inference, against [Turquin 2019](record-sources-m-z.md#turquin2019)).
- Light above 65504 is cut before exposure adapts (`shaders/surface/shared.wgsl:588`).

### Research

- **Technique and its age.** GGX is from [Walter 2007](record-sources-m-z.md#walter2007).
  [Burley 2012](record-sources.md#burley2012) notes that it equals the Trowbridge-Reitz
  distribution of 1975 and maps α = roughness² for "a more perceptually linear change"; the engine
  uses that mapping (inference). The height-correlated Smith term is Eq. 99 of
  [Heitz 2014](record-sources-e-l.md#heitz2014), recommended over the separable form at the same cost.
  Schlick's Fresnel is from 1994 (not read). [Turquin 2019](record-sources-m-z.md#turquin2019) finds
  that single-scattering GGX loses about 60% of the energy at α = 1, and scales the lobe by
  1 + F_ms (1 − E)/E with F_ms = F0; [Fdez-Agüera 2019](record-sources-e-l.md#fdezaguera2019) takes E
  from the split-sum table. The engine's `repeated` is that, the state of practice of 2019
  (inference).
- **State of the art.**
  - The OpenPBR notes of 2025 say a non-absorbing material "should conserve energy and pass a white
    furnace test", by Heitz et al. 2016, Kulla and Conty 2017 or Turquin 2019
    [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a). [Kulla 2017](record-sources-e-l.md#kulla2017)
    adds a reciprocal second lobe from a 32² table; a polynomial fit matches table-based furnace
    results "almost exactly" [Sforza 2022](record-sources-m-z.md#sforza2022).
  - Edge colour of metals (F82-tint): [Hoffman 2019](record-sources-e-l.md#hoffman2019) argues for
    Schlick over the Fresnel equations in RGB; [Hoffman 2023](record-sources-e-l.md#hoffman2023) adds a
    term set by the reflectance at 82°. OpenPBR uses it with a closed-form albedo
    E_avg = F0 + (1 − F0)/21 − b/126; the tint is "visually significant" for chromium and "barely
    perceptible" for gold and copper [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a).
  - Anisotropic GGX is in OpenPBR and in the ratified `KHR_materials_anisotropy`
    [Khronos 2026a](record-sources-e-l.md#khronos2026a).
  - Retroreflection mirrors the view vector about the normal, keeps the albedo and so the
    compensation tables [Portsmouth 2026](record-sources-m-z.md#portsmouth2026); glTF ratified it
    [Khronos 2026a](record-sources-e-l.md#khronos2026a).
  - The typical real-time material is "a diffuse term, a single GGX microfacet reflection lobe, and
    sometimes an additional 'sheen' component" [Weidlich 2025](record-sources-m-z.md#weidlich2025).
- **Gap to 2027–2030.** The engine meets the furnace standard for its single lobe (inference, from
  the ADR-0006 table). It lacks anisotropy, the edge colour of metals and the specular strength,
  colour and index of dielectrics, so it cannot import `KHR_materials_specular`, `_ior` or
  `_anisotropy` (inference). No 2022–2026 source read replaces GGX for real time (inference).
- **Directions.**
  1. *F82-tint and dielectric specular and IOR on the current lobe.* A few instructions; E_avg is
     closed-form. Needs one more colour in the 272-byte object row and the G-buffer. Risk: low.
  2. *Anisotropic GGX.* Needs tangents in the G-buffer and an anisotropic sky path: the split-sum
     table and the prefiltered cube assume an isotropic lobe (inference). Core WebGPU is enough.
     Risk: approximate sky reflections.
  3. *Retroreflection as a material weight* [Portsmouth 2026](record-sources-m-z.md#portsmouth2026).
     Negligible cost. Risk: few users outside road signs and safety gear (inference).

  The maintainer decides.

## The diffuse BRDF

### How it works

- **Suns and lamps.** albedo × (1 − metallic) × entered / π (`shaders/surface/shared.wgsl:391`).
  Albedo is base colour × (1 − transmission); transmission is 0 except for thin glass (`:545`).
- **What enters.** `entered = 1 − (0.04 A + B)(1 + 0.04 (1/E − 1))`, the light that a dielectric
  with F0 = 0.04 does not reflect towards the camera (`shaders/surface/shared.wgsl:236`, `:240`). It
  depends on N·V and roughness, not on the light's direction.
- **Surroundings.** albedo × (1 − metallic) × (ambient + entered × matt) × occlusion; matt is the
  light of the sky (a 32-texel cube, `sky/maps.rs:32`) and probes; ambient is not scaled by
  `entered` (`shaders/surface/shared.wgsl:562-565`). Occlusion is the lower of the material's and
  the screen's, for the surroundings only (`:557-559`). Metals have no diffuse part.

### Defaults and settings

None. Roughness reaches the diffuse part only through `entered`.

### Inputs, outputs and limits

As for the specular part.

### Requirements and decisions

ADR-0006, section 1: "What is not reflected enters the diffuse part"
(`docs/decisions/ADR-0006-light-and-frame.md:21`). White plastic in a white world went from 105.5%
to 100.0% of the path tracer (`:26`). Rough diffuse models (Burley, EON) were not compared (`:86`).

### Tests and measured costs

**Tests** in `crates/vibe-engine/tests/render_features/`:
`white_surface_is_as_bright_as_the_sky_that_lights_it` accepts a white floor under a uniform sky at
0.75 to 1.25 of the sky (`lighting.rs:179-198`); `parts_of_the_light_can_be_drawn_alone`: sky and
sun add up within 0.002 (`reference.rs:37-49`); `ambient_light_brightens_everything`
(`lighting.rs:145`). **Measured.** No measurement.

### Known limits

- Lambert only: no flattening and no back-scatter of rough matt surfaces (inference, `:391`).
- `entered` uses F0 = 0.04, not the surface's own F0 (`shaders/surface/shared.wgsl:236`, `:240`);
  1 − metallic does the rest (inference). It uses the view direction only: not reciprocal
  (inference).

### Research

- **Technique and its age.** Lambert's ρ/π. Oren and Nayar's rough model is from 1994 (not read;
  described in [Portsmouth 2025b](record-sources-m-z.md#portsmouth2025b)). Burley's diffuse lowers
  grazing light by 0.5 on smooth surfaces and raises it by up to 2.5 on rough ones
  [Burley 2012](record-sources.md#burley2012). Weighting diffuse by 1 − E is the "albedo-scaling"
  form of OpenPBR (Eq. 41), beside a reciprocal form (Eq. 42)
  [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a);
  [Fdez-Agüera 2019](record-sources-e-l.md#fdezaguera2019) gives it for sky light. The engine uses the
  non-reciprocal form (inference).
- **State of the art.**
  - EON (2025), an energy-preserving Oren-Nayar, passes the white furnace test and comes with GLSL.
    On one CPU thread an evaluation costs 1.4 ns for Lambert, 20.8 ns for approximate EON and
    141.7 ns for the full Oren-Nayar (Table 1). OpenPBR chose it
    [Portsmouth 2025b](record-sources-m-z.md#portsmouth2025b). In the presenter's "informal survey" of
    five models it is the only one rated well for energy, speed and sampling together
    [Kutz 2025](record-sources-e-l.md#kutz2025).
  - VMF Diffuse (2024) covers Lambert to porous surfaces with one parameter and is "mainly suited
    for offline rendering" [d'Eon 2024](record-sources.md#deon2024).
  - The draft `KHR_materials_diffuse_roughness` points to EON, says "Burley and regular Oren-Nayar
    diffuse models tend to lose or gain energy", and gives three ways for sky light; the fastest
    and least correct bends the normal towards the view
    [Khronos 2025a](record-sources-e-l.md#khronos2025a).
    OpenPBR 1.1 has `base_diffuse_roughness` [ASF 2026](record-sources.md#asf2026).
- **Gap to 2027–2030.** An energy-preserving diffuse roughness of its own is likely expected, as
  OpenPBR has it and glTF drafts it; the engine cannot hold or import it (inference).
- **Directions.**
  1. *Keep Lambert × `entered`.* No cost; the gap stays.
  2. *Approximate EON for suns and lamps, Lambert-like sky light.* About 15 times Lambert per
     evaluation on a CPU; no GPU cost is reported. Needs a diffuse roughness in the object row and
     G-buffer (inference). Risk: sky and lamps disagree unless a sky method of the draft is used.
  3. *EON with the reciprocal coupling*, for a later path-traced reference. Needs a normalisation
     table [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a). Risk: more tables.
  4. *Burley's diffuse.* Cheap. Risk: it does not keep energy, against ADR-0006 (inference).

  The maintainer decides.

## The material model and its textures

### How it works

- **Model.** Metallic-roughness: the base colour is the albedo of a dielectric and F0 of a metal
  (`material.rs:39-110`, `:40-41`).
- **Textures.** Five, each multiplying its factor (`shaders/surface/forward.wgsl:178-236`; the
  G-buffer shader the same, `shaders/gbuffer.wgsl:114-160`): base colour, cut below `alpha_cutoff`;
  roughness × red and metallic × green; normal x and y scaled by `normal_scale`, z rebuilt
  (`shaders/surface/forward.wgsl:137-162`); emission; occlusion as mix(1, texture, `ao_strength`).
  Bits 0 to 4 (values 1 to 16) say which exist (`material/texture_flags.rs:22-32`), stored as a
  float (`pbr/uniforms.rs:134-136`).
- **Object row.** `ModelUniformPbr`, 272 bytes, holds the factors above with the matrices
  (`pbr/uniforms.rs:107`, `:123-145`).
- **Emission.** Colour × `emissive_intensity` in cd/m², times the camera's exposure
  (`material.rs:54-59`; `shaders/surface/forward.wgsl:222`). From glTF: emissive ×
  `KHR_materials_emissive_strength` × 1 cd/m², or × 683 for one exporter that writes radiance in
  watts (`crates/vibe-assets/src/gltf_loader/materials.rs:200`, `:236-253`; REQ-RND-059).
- **Thin glass.** `KHR_materials_transmission` is read
  (`crates/vibe-assets/src/gltf_loader/materials.rs:187-194`) into the w of the emission, negative
  with a map (`pbr/uniforms.rs:132`); see the [transparency page](record-transparency.md).
- **Placement.** Mesh, Box (ADR-0041) and Ground (ADR-0155) (`material/texture_mapping.rs:10-18`).
  The engine draws a built-in shape whose scale makes a triangle longer than 128 m with its
  triangles divided, so that a card places a pixel on them exactly
  (`crates/vibe-engine/src/render/mesh_parts.rs`; REQ-RND-120, Implemented; ADR-0198 (#1342),
  proposed).
- **Against sparkle.** At import, each smaller mip of the roughness texture gets the spread of the
  normal map, "(Toksvig 2005)" (`crates/vibe-assets/src/gpu_texture/spread.rs:1-7`). A material can
  let the curvature between pixels widen α², with strength 0.15 and at most 0.04; off by default
  (`material.rs:12-15`, `:107-110`; `shaders/curvature.wgsl`).
- **Storage and sampling.** KTX2 in BC7 sRGB, BC5 or BC4, or their 8-bit forms
  (`crates/vibe-assets/src/gpu_texture/ktx2_file.rs:18-27`); metallic-roughness is repacked from
  glTF's green and blue into red and green (`crates/vibe-assets/src/gpu_texture/mod.rs:48-50`). A
  sampler per texture (ADR-0035): linear, linear mips, anisotropy 16, or nearest
  (`texture_utils.rs:242-265`). Missing textures become white, a default metallic-roughness and a
  flat normal (`texture_utils.rs:288-304`).

### Defaults and settings

| Field | `Material::default()` | glTF, when the file has no value |
|---|---|---|
| `base_color` | white, alpha 1 | white, alpha 1 |
| `metallic`, `roughness` | 0, 0.5 | 1, 1 |
| `emissive`, `emissive_intensity` | black, 1 cd/m² | black, strength 1 |
| `normal_scale`, `ao_strength` | 1, 1 | 1, 1 |
| `alpha_cutoff` | none | none (opaque) |
| `texture_mapping`, `uv_scale` | Mesh, (1, 1) | not in glTF |
| `hide_repeats` | off | not in glTF |
| `curvature_widens_highlights` | off | not in glTF |
| `skip_screen_reflections` | off | off; `"screen_reflections": false` in the `extras` turns it on |

Sources: `material.rs:313-335`, `crates/vibe-assets/src/gltf_loader/materials.rs:139-160`. No
tiers. The import setting "green points down" is REQ-RND-038.

### Inputs, outputs and limits

Group 4 holds five textures and five samplers (`pbr/bindings.rs:73-109`). The surface shader uses
seven bind groups; the roadmap aims at four (`devlog/roadmap/render-engine.md:62`). With every
feature on, the forward pass binds the 16 sampled textures the device allows
(`docs/requirements/rendering/REQ-RND-087.md:77`), so a sixth material texture does not fit there
now (inference).

### Requirements and decisions

- Verified: REQ-RND-004 (normal maps follow glTF), REQ-RND-005 (detail stays smooth far away),
  REQ-RND-009 and REQ-RND-010 (materials and textures of their file), REQ-RND-038, REQ-RND-046
  (textures at their size in metres).
- Implemented: REQ-RND-011 (transparency mode), REQ-RND-057 (a normal map's highlight from afar
  keeps its brightness), REQ-RND-059 (glow luminance), REQ-RND-081 (light through thin glass).
- ADR-0003 (a model uses the materials of its file), ADR-0008 (textures stay compressed), ADR-0035,
  ADR-0041, ADR-0098 (spread in the roughness texture, curvature per material), ADR-0154, ADR-0155.

### Tests and measured costs

**Tests** in `crates/vibe-engine/tests/render_features/`: `materials.rs:24-319` (base colour, each
texture, normal scale, emission, cutoff, transparency, `normal_maps_follow_the_gltf_convention`
`:252`, `detailed_textures_do_not_shimmer_in_the_distance` `:279`); `models.rs`
`models_show_the_materials_of_their_file` (`:77`),
`textures_of_a_file_look_like_textures_of_a_material` (`:142`),
`opaque_parts_of_a_model_ignore_alpha` (`:323`), `masked_parts_of_a_model_have_holes` (`:332`),
`double_sided_materials_are_visible_and_lit_from_both_sides` (`:383`);
`highlights.rs:53-76`, three `req_rnd_057_*` tests. **Measured.** No measurement of materials alone.

### Known limits

- One model without layers. The G-buffer shader samples all five textures in every pixel,
  fallbacks included (`shaders/gbuffer.wgsl:114-118`).
- Comments give the glTF channels, not the GPU ones: "Roughness in green and metallic in blue"
  (`pbr/bindings.rs:285`), "G = roughness, B = metallic" (`material.rs:79`, `:524`); the shader
  reads red and green (`shaders/surface/forward.wgsl:217-218`).
- `ModelUniform` is documented as "Total: 192 bytes" (`material.rs:355-358`); shaders read
  `ModelUniformPbr`.

### Research

- **Technique and its age.** The metalness parameterisation "originates from the model of Burley"
  [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a), that is 2012; glTF 2.0 uses it. Toksvig
  2005 and Tokuyoshi and Kaplanyan 2019, cited in the code, were not read for this record.
- **State of the art.**
  - OpenPBR Surface v1.1.2 (November 2026; specification of 28 October 2026) has 41 parameters in
    the groups base, specular, transmission, subsurface, coat, fuzz, thin film, emission and
    geometry [ASF 2026](record-sources.md#asf2026). Albedo scaling is "a common approach" to its
    layers, not reciprocal, and an implementation may approximate the layering for real time (§1, §2.1)
    [Portsmouth 2025a](record-sources-m-z.md#portsmouth2025a).
  - Ratified glTF extensions: anisotropy, clearcoat, dispersion, emissive strength, IOR,
    iridescence, retroreflection, sheen, specular, transmission, volume
    [Khronos 2026a](record-sources-e-l.md#khronos2026a). Open pull requests align glTF with OpenPBR:
    diffuse roughness, a new coat, fuzz, specular edge colour
    [Khronos 2026b](record-sources-e-l.md#khronos2026b).
  - Sheen fits "a single 32 × 32 three-channel texture" as an LTC
    [Zeltner 2022](record-sources-m-z.md#zeltner2022). A rough coat over a Lambertian base shades the
    full screen at 720p in about 0.5 ms on an RTX 2070
    [de Dinechin 2022](record-sources.md#dedinechin2022).
  - Neural materials shade "up to 10× faster" than the original shading models in a path tracer on
    an RTX 4090 [Zeltner 2024](record-sources-m-z.md#zeltner2024). A 2025 course reports a 2×16 decoder
    at 1.97 ms against 1.26 ms for an untextured grey asset (path traced at 2K), and 5 times less
    memory in a commercial engine's rasteriser [Weidlich 2025](record-sources-m-z.md#weidlich2025).
  - Texture storage and sampling. Neural texture compression (2023) packs all textures of a
    material and their mips into features read by a small network per material: 16 times the
    texels of BC at similar size (Fig. 1: 4096² in 3.8 MB against BC at 1024² in 5.3 MB). A 4K
    full-screen quad costs 1.15 to 1.92 ms with it, against 0.49 ms with trilinear BC7, on an
    RTX 4090 (Table 4). Its trilinear filter is 8 times slower than its stochastic one (§6.5.2), it always
    decodes every channel, and anisotropic filtering in software would be "prohibitively expensive"
    (§7.2) [Vaidyanathan 2023](record-sources-m-z.md#vaidyanathan2023). Stochastic texture filtering
    (2023) picks one texel by its filter weight and filters after lighting, which is more correct for
    normal and roughness maps; bicubic and Gaussian filters cost what bilinear does. On hardware
    formats it brings no speed; on a texture set decoded in the shader it cut a 4K frame from 1.66 to
    0.57 ms on an RTX 4090. Its noise needs a temporal resolve or more samples, and it can change the
    look of existing assets [Fajardo 2023](record-sources-e-l.md#fajardo2023).
- **Gap to 2027–2030.** The engine imports three extensions beyond the core, emissive strength,
  transmission (`crates/vibe-assets/Cargo.toml`) and clear coat (ADR-0223). Specular, IOR, sheen, anisotropy,
  volume and iridescence are likely expected, and a layered model with feature bits per material so
  that simple materials stay cheap (inference, from the ratified list and OpenPBR).
- **Directions.**
  1. *glTF parity on the current path*: specular and IOR, sheen, anisotropy. Needs more
     of the object row and G-buffer, and a table channel for sheen. Risk: the 16-texture limit and
     the size of the G-buffer (inference).
  2. *A slab model shaped like OpenPBR*: base, coat, fuzz, thin film, EON, F82-tint. Needs several
     tables and a feature mask. Binding arrays would ease many textures; wgpu has them on native
     backends only, and not bounds-checked
     [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026),
     [wgpu issues 2026](record-sources-m-z.md#wgpu-issues-2026); WebGPU lists no such feature
     [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Risk: a deferred G-buffer must carry layer data.
  3. *Statistical layering* for correct coat darkening
     [de Dinechin 2022](record-sources.md#dedinechin2022). Risk: tables and fitting; little used in
     standards (inference).
  4. *Neural materials, as research only.* WebGPU lists `subgroups` and `shader-f16` but no matrix
     feature [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Risk: high; training and tools.

  The maintainer decides.

## The BRDF table (LUT)

### How it works

- **Content.** For each (N·V, roughness), the split-sum scale A and bias B of GGX: the means of
  G_vis (1 − F_c) and G_vis F_c, with F_c = (1 − V·H)⁵ (`brdf_lut.rs:205-229`).
- **Integration.** A compute shader, 8×8 per group: 1,024 Hammersley points, GGX importance
  sampling, height-correlated Smith, at texel centres, N·V at least 0.001 (`brdf_lut.rs:166-203`,
  `:231-245`).
- **Upload and use.** The f32 result is read back, converted to f16 and uploaded as `Rg16Float`
  (`brdf_lut.rs:123-160`, `:325-379`), once, when the sky maps are first made (`sky/maps.rs:255`,
  `crates/vibe-engine/src/render/state/sky.rs:158`). Each lit pixel reads it once
  (`shaders/surface/shared.wgsl:231-242`).

### Defaults and settings

`DEFAULT_BRDF_LUT_SIZE` 256 (`brdf_lut.rs:63`); 1,024 samples on the GPU (`:167`); 128
(`DEFAULT_SAMPLE_COUNT`) in the CPU path `generate_cpu` (`:67`, `:410-414`), which nothing outside
`brdf_lut.rs` calls (inference from a search of `crates/`). No setting and no tiers.

### Inputs, outputs and limits

`Rg16Float`, 256×256, one mip: 256 KiB (inference: 256 × 256 × 4 bytes). Group 5, binding 0, with a
linear, clamped sampler at binding 1 (`brdf_lut.rs:385-398`, `pbr/bindings.rs:111-119`).

### Requirements and decisions

REQ-RND-008 (sky reflections use the full range of blur): Verified. ADR-0006, section 1, rests on it
for the energy terms (`docs/decisions/ADR-0006-light-and-frame.md:19-21`).

### Tests and measured costs

**Tests** in `brdf_lut/tests.rs`: `test_hammersley_sequence` (`:4`), `test_radical_inverse_vdc`
(`:19`), `test_importance_sample_ggx` (`:28`), `test_geometry_smith` (`:46`),
`test_integrate_brdf_returns_valid_range` (`:60`), `test_f32_to_f16` (`:98`),
`test_generate_brdf_lut_data` (`:119`). They test the CPU functions; none compares the GPU table
with them (inference from `brdf_lut/tests.rs:1-134`). **Measured.** No measurement; the comment
"GPU generation completes in milliseconds" (`brdf_lut.rs:105`) cites none.

### Known limits

- The read-back waits for the GPU (`brdf_lut.rs:337`) and has three `unwrap()` on two lines
  (`:333`, `:338`); the backlog counts two (`devlog/roadmap/rendering-backlog.md:191`). Two
  channels only: a sheen or coat lobe has no room (`brdf_lut.rs:157`).
- `pbr/forward.rs:316-320` calls the IBL layout "not part of the default PbrPipeline"; it is group 5
  of every surface shader (`pbr/bindings.rs:111-119`).

### Research

- **Technique and its age.** The code names "Karis 2013, SIGGRAPH course on physically based
  shading" and a tutorial (`brdf_lut.rs:54-57`); neither was read for this record.
  [Fdez-Agüera 2019](record-sources-e-l.md#fdezaguera2019) reads A + B of the same table as the
  single-scattering albedo, as the engine does. The roughness axis is √α, the axis of
  [Turquin 2019](record-sources-m-z.md#turquin2019) (inference, as α = roughness²).
- **State of the art.** The albedo is kept in 32×32 tables in [Turquin 2019](record-sources-m-z.md#turquin2019);
  "a 32² table is sufficient. This is 'just' 4Kb if stored as floats" [Kulla 2017](record-sources-e-l.md#kulla2017). Fits replace tables, which their
  authors call "notoriously cumbersome to use, in particular on GPUs"
  [Sforza 2022](record-sources-m-z.md#sforza2022).
  New lobes bring tables: sheen in one 32×32 three-channel texture
  [Zeltner 2022](record-sources-m-z.md#zeltner2022), isotropic LTC in 64×64 tables
  [KT 2022](record-sources-e-l.md#kt2022). Sampling GGX for building them got faster: +7.58% and +3.28%
  in two path-traced tests [Dupuy 2023](record-sources.md#dupuy2023), and a bounded form in "only
  five lines of code" [Tokuyoshi 2024](record-sources-m-z.md#tokuyoshi2024-bounded-vndf).
- **Gap to 2027–2030.** The table has 64 times the entries one source calls sufficient for the albedo;
  whether the sky's split sum needs more is not measured (inference). More lobes will need more
  channels or tables (inference).
- **Directions.**
  1. *Keep the table* and remove the three `unwrap()`.
  2. *Make it once offline and ship it*, or keep it on the GPU without the read-back. Removes the
     wait. Risk: one more asset to keep in step with the BRDF.
  3. *A table array* with channels for sheen, coat and LTC when those lobes come. Risk: memory and
     bindings in group 5.
  4. *An analytic fit* [Sforza 2022](record-sources-m-z.md#sforza2022). Risk: the sky's split sum still
     needs A and B per roughness (inference).

  The maintainer decides.
