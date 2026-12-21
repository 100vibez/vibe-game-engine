# ADR-0072: The air between the camera and the surfaces is a volume fitted to the view, filled from the tables of the sky and read by every lit surface

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#768) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-055. Issue #756, found in #746 (pull request #754) |

## Context

Checked on `fix/746-atmosphere-ground` at eab16914, the branch of pull request #754, which this work builds on:

- The sky without a picture is drawn from the model of Hillaire (2020) into a cube map once for each sun (`sky_maps.wgsl`, `atmosphere.wgsl`). Three tables of the air are drawn once: the transmittance (256 × 64), the light scattered more than once (32 × 32) and, with #754, the light of the sky on the ground (64 × 1). Below the horizon the sky shows the ground of the air, lit by the sun and the sky and seen through the air in front of it (REQ-RND-054).
- The surfaces of a scene are not seen through that air. A floor 10 km away keeps its full colour and contrast, while the ground of the sky beside it, at the same distance, has half of its light replaced by haze. A floor and the sky's ground meet the horizon in two different ways, and a large level looks small.
- The renderer has one medium of its own, `FogSettings` (`fog.rs`, `fog.wgsl`): linear or exponential fog with a colour that the scene chooses, applied in `light_of` of the shader of surfaces, in the text shader and in the sprite shader. It is off by default and does not know the sky. There are no volumetrics.
- Surfaces are lit in one function, `light_of` (`shaders/surface/shared.wgsl`), which the deferred pass, the forward pass, transparent objects and texts in the world share. Its slots are versions of shader files chosen by `SurfaceShader` (REQ-RND-029).

## Research

Sources read: Hillaire 2020, "A Scalable and Production Ready Sky and Atmosphere Rendering Technique" (EGSR 2020), sections 5 and 7, and the code its author published with it (commit 183ead5); Bruneton 2017, the reference code of Bruneton and Neyret 2008, "Precomputed Atmospheric Scattering" (EGSR 2008), which names the paper's equations; Wronski 2014, "Volumetric Fog" (SIGGRAPH Advances course); Hillaire 2015, "Towards Unified and Physically-Based Volumetric Lighting" (SIGGRAPH Advances course). The PDF of Bruneton and Neyret 2008 could not be fetched; what is said of it here comes from the 2017 code that implements it.

- **Hillaire 2020, section 5.4.** In-scattering and transmittance towards the camera are kept in a volume fitted to the frustum of the camera: 32 × 32 over the screen and 32 slices "over a depth range of 32 kilometers", enough "for most games". In-scattering is stored in RGB, the transmittance in alpha "as the mean of the wavelength dependent RGB transmittance". The volume is applied to opaque surfaces after lighting, in a full-screen pass, and to transparent ones per vertex. Table 2 gives 0.04 ms on a GTX 1080 for 32³ with 30 steps.
- **The published code.** 4 km per slice with a quadratic distribution: slice *i* lies at 128 km × ((*i* + 0.5) / 32)², so the first is 31 m away and the last 124 km. Each froxel marches on its own from the camera (2 to 64 steps). Within 2 km of the camera, the value at 2 km is scaled down linearly with the distance. Below the ground, a froxel is moved up to it. Alpha holds 1 − the mean transmittance; colored transmittance is only on the per-pixel path.
- **Shadows.** The volume of the paper is never shadowed. Section 7 shadows the air by marching each pixel with the cascaded shadow maps (32 samples, the sky and the air then cost 1.0 ms) and says that shadow volumes [BN08] and epipolar sampling do not fit tables of this kind. Bruneton 2017 implements the length of the shadow along a ray (Bruneton and Neyret 2008, equations 17 and 18), but not the shadow volumes that find it.
- **Bruneton and Neyret 2008** get the air between the camera and a surface as the difference of two lookups of a 4D table, S(x) − T(x, x₀) S(x₀). Hillaire 2020 (page 2) names the artefacts of that difference at the horizon as the reason for the volume.
- **Froxels for fog** (Wronski 2014; Hillaire 2015) use 64 to 128 slices over 50 to 128 m with an exponential distribution, one sample of the cascades per froxel, and temporal jitter. They are for a medium near the camera, not for the air of the sky.

## Options considered

### 1. How the air is found for a surface

1. **A volume fitted to the view** (Hillaire 2020, section 5.4), filled in every frame by a compute pass. One pass of 32 K froxels, and two filtered reads per lit pixel.
2. **A march for each pixel.** Exact, and could read the shadow maps, but costs a march of 8 to 30 steps in every lit pixel: about 1 ms at 1440p by the paper's numbers, every frame.
3. **The difference of two lookups of a 4D table** (Bruneton and Neyret 2008). Needs a 4D table that the engine does not have, and shows artefacts at the horizon, exactly where this work is needed.

### 2. What the volume holds

1. **The in-scattering and the optical depth, per kilometre of the way, in RGB.** The shader multiplies by the distance of the surface. Near the camera both are nearly constant per kilometre, so a surface 1 m or 30 m away is read correctly from the first slice without the linear ramp of the published code, and between slices the values change slowly. The transmittance is exp(−depth), in RGB, so far surfaces turn red as the model says: at 10 km the model lets through 0.50 of red and 0.38 of blue, which a mean of 0.45 would miss by 10 %.
2. **In-scattering and the mean transmittance**, as the paper does. Half the memory, and colour errors at a distance.

The volume is one texture of 64 × 32 × 32 half floats (512 KB): the light on the left half, the optical depth on the right, each half read between the middles of its own texels. One binding instead of two keeps the shader of surfaces at 15 of the 16 sampled textures that a stage may read.

### 3. The depth of the volume

1. **32 slices over 32 km, quadratic** (the paper's range, the code's distribution). Slices at 7.8 m, 70 m, 195 m … 31 km. From 2 m the horizon is 5 km away, from 100 m 36 km. Beyond the last slice the air goes on as a uniform air with the light and the optical depth per kilometre of the way up to there, so that a floor keeps fading towards the horizon and meets the slices without a step. A floor 47 km away is then read with the in-scattering of the model within 0.3 %; its transmittance, 0.04, is 3.5 % too high.
2. **128 km**, as the published code. The first slice at 31 m, coarse at the scale of a building.

### 4. Below the ground

Columns of the volume that point below the horizon pass under the floor of the scene, and a place on the floor is read between such a column and one above it. With the air clamped to the density of the ground below it (as `media_at` does for the sky), a floor 20 km away was read 1.2 % too dark; with the air growing denser below the ground as it does above, the two neighbours change alike and the reading is right to 0.2 %. The volume uses the second.

### 5. Shadows

1. **None in the volume**, as the paper and its code. The in-scattering of the sun's light is also counted in the air inside a building.
2. **One sample of the cascades per step**, as fog volumes do. With 32 columns across the picture, a column crosses walls and windows; the light scattered more than once, lit by the sky, would stay unshadowed anyway; and the sun's cascades reach only some hundred metres, where the air is nearly invisible.
3. **A march for each pixel with the shadow maps** (Hillaire 2020, section 7): the right answer for light shafts, at about 1 ms.

### 6. Where it is applied

1. **In `light_of`, through a new slot `air`** with two versions: the volume, and none. Deferred and forward surfaces, transparent objects and texts in the world all read it, per pixel, before the fog of the scene, which is the nearer medium.
2. **A full-screen pass after lighting**, as the paper does for opaque surfaces, and per vertex for transparent ones. A pass more and a second way for transparent objects; the forward and deferred paths would differ.

### 7. When the air is there

1. **With the sky without a picture and a sun.** The volume is the rest of the model of that sky. With a picture, whose air is not known, with the same light everywhere, or without a sun, the pass writes no light and no depth, and surfaces are seen exactly as they are.
2. **With every sky.** The colour of the haze would not be that of the picture's horizon.

### 8. Whether it is on by default

1. **On**, in `RenderConfig::default()` and in `RenderChoices` (`aerial_perspective: true`). The sky without a picture is drawn by default, and a frame that draws it without its air shows two airs. The cost is small (below).
2. **Off, on for new projects.** Existing projects and games without a file of settings would keep the two horizons.

## Decision

Option 1 for each.

- **Slot `aerial_perspective`**: `AerialPerspective::Volume(AirVolumeSettings)` (the default) or `AerialPerspective::None`. `AirVolumeSettings { columns: 32, rows: 32, slices: 32, steps: 2 }`. `RenderConfig::for_2d()` has `None`. `RenderChoices::aerial_perspective: bool`, true by default; the editor's Project Settings show it as "Aerial perspective".
- **The pass** `air_volume` (`AirVolumePass`, `shaders/air_volume.wgsl`): one thread per column, 2 steps per slice, the same media, phase functions and tables as the sky, the integration of each step of Hillaire 2020 (section 5.3), the camera's height above y = 0 as its height above the ground. It runs before the surfaces, which read it through the handle `air`. It is chosen when a lit surface reads it.
- **The slot `air`** of the shader of surfaces (`surface/air_volume.wgsl`, `surface/air_none.wgsl`, group 6, bindings 10 and 11). `light_of` applies `light × through + in-scattered` before the fog. The depth of the slices is in `air_range.wgsl`, shared by the pass and the shader: 32 km, quadratic.
- **The sky gives the pass** its three tables and its sun (`SkyMaps::air`, `AirSource`): the direction, and the illuminance times the exposure of the camera and the intensity of the sky, scaled to the top of the air as `sky_light` does. `None` without the air.
- **No shadows in the volume.** Light shafts and the air inside buildings are left to a later decision; see Consequences.

## Consequences

- A floor or terrain that reaches the horizon fades into the haze of the sky's ground. Against a copy of the model on the processor, a floor 1 to 21 km away has its transmittance within 0.2 % and its in-scattering within 1 % (REQ-RND-055).
- At the scale of a courtyard the air is nearly invisible: a floor 30 m away changes by 0.01 %. The pictures of the benchmark's set change by at most 7 of 255 and 0.13 % on average; the six views of Sponza at 1920 × 1080 by at most 11 of 255 and 0.20 % on average, in the shaded arcades.
- **Cost.** Measured on the M5 with Intel Sponza at 2560 × 1440 and every effect on (`vibe-benchmark sponza`, whole frames by the clock, nine runs of each, alternating): a median frame of 22.21 ms with the air against 21.88 ms without, 0.33 ms or 1.5 %. Runs of the same code vary by about 0.5 ms, so the cost is known to lie between nothing and about 0.6 ms.
- **The air inside buildings is lit by the sun.** Indoors the haze adds the light of sunlit air over the distance to the wall: in Sponza a faint blue in the shaded arcades, at most 11 of 255. A shaded medium needs the march per pixel of option 5.3, or a volume of fog near the camera with its own shadows, each its own decision.
- Sprites are not seen through the air: their shader has its own bindings, and they are mostly drawn in 2D frames.
- The viewer of the sky stays at 10 m (REQ-RND-054), while the volume uses the camera's height. For a camera high above the ground the haze of the surfaces is right and the sky's is that of 10 m.
- The sky's cube map has 0.45 degrees per texel at the horizon (REQ-RND-054), so a thin, slightly darker line stays where a floor meets the sky. A table of the sky with more texels near the horizon (Hillaire 2020, section 5.3) would remove it.
- Counts of the benchmark: one buffer, two textures, one bind group and one pipeline more in the first frame, and 112 bytes uploaded per frame in which the camera moves.
