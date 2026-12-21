# ADR-0129: The fog of the scene is lit by the sun and the sky, is measured along the way through it, and covers the sky too

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#1006) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-16 |
| Serves | REQ-RND-077, REQ-RND-078. Issue #995, found in #970 (pull request #994) |

## Context

Checked on `develop` at a6021090:

- **The fog** (`fog.rs`, `fog.wgsl`) has a mode (linear, exponential, exponential squared), a colour, a density, a start and an end for the linear mode, a height falloff and a base height. `apply_fog` mixes the colour over the light of a place by a factor of the distance from the camera, then scales the amount of fog by `exp(−falloff · (y − base))` of the height `y` of the place alone, not of the way to it.
- **Its colour is light as the camera shows it.** It is mixed into the light after the exposure (ADR-0040) but is not multiplied by it, so the default colour (0.7, 0.8, 0.9) is a pale blue-grey of about 0.8 of the brightness of white, whatever the sun and the sky. In the demo's Courtyard (late-afternoon sun of 40,000 lux, coloured 1.0, 0.8, 0.6, at 24 degrees; EV100 13) the haze reads cool and flat, unrelated to the warm light around it (pictures of pull request #994).
- **Where it is applied:** in `light_of` of the shader of surfaces (deferred, forward, transparent objects, texts in the world, the captures of the reflection probes), and in the sprite shader. Not in the sky: the background pass (`skybox.wgsl`) has no binding for it. On a new scene's floor of 2 km, the fog turns the far floor into the fog's colour, and the sky above it starts at the horizon with its own colour: a hard white line, 1 pixel high, across the picture.
- **The air of the sky** (ADR-0072, Hillaire 2020) is a separate medium of the planet's scale: a volume of in-scattering and optical depth per kilometre, applied in `light_of` before the fog (`apply_fog(through_air(light, air))`), and drawn into the sky's table for the background (ADR-0074). The sky's irradiance map (the "matt" cube of `SkyMaps`), which lights every surface, holds the light of the sky with its air but without the sun, whose light is the scene's directional light.

## Research

- **Wenzel 2006**, "Real-time Atmospheric Effects in Games" (SIGGRAPH 2006 course "Advanced Real-Time Rendering in 3D Graphics and Games", chapter 6): height fog as a density that falls exponentially with the height, `b · e^(−c · y)`, integrated in closed form along the ray from the camera to the point: the optical depth is `b · e^(−c·y₀) · (1 − e^(−c·Δy)) / c / Δy · distance`, with the limit `b · e^(−c·y₀) · distance` for a level ray.
- **Quílez 2010**, "Better Fog" (iquilezles.org/articles/fog): the same integral (`(a/b) · exp(−ro.y·b) · (1 − exp(−t·rd.y·b)) / rd.y`), and a fog whose colour depends on the direction to the sun: `mix(blue, yellow, pow(max(dot(rd, sun), 0), 8))`, the yellow kept to the area around the sun.
- **Hillaire 2015**, "Towards Unified and Physically-Based Volumetric Lighting" (SIGGRAPH course "Physically Based Shading in Theory and Practice"): a participating medium described by its scattering and extinction, whose ratio is the albedo; it is lit by the sun with a phase function (Henyey-Greenstein) and by the sky's ambient light; the same medium covers opaque surfaces, transparent ones and the sky.
- **Henyey and Greenstein 1941**, "Diffuse radiation in the galaxy" (Astrophysical Journal 93): the phase function `p(θ) = (1 − g²) / (4π (1 + g² − 2g cos θ)^1.5)`, normalised over the sphere; `g` from −1 (back) to 1 (forward). Haze and fog droplets scatter strongly forward, g ≈ 0.7 to 0.85 (Mie scattering); the air of the sky uses the Cornette-Shanks variant with g = 0.8 (`atmosphere.wgsl`).
- **Wronski 2014**, "Volumetric Fog" (SIGGRAPH course "Advances in Real-Time Rendering in Games"): the same lighting computed in a volume fitted to the frustum, shadowed per froxel. Light shafts belong there; issue #762 covers them.
- **What shipped renderers do** with a fog that is not a volume: exponential height fog integrated along the ray; an in-scattering colour for the light from all directions, either set by the user or taken from the sky's cube map; a directional in-scattering lobe towards the sun, a power of the cosine or a phase function, with the sun's colour; the sky drawn through the same fog, so that the fog's colour meets the sky at the horizon. A fog colour that is independent of the scene's light is kept as an option for a stylised look.

## Options considered

### 1. What the colour of the fog means

1. **The albedo of the fog, lit by the scene's sun and sky** (chosen, the default): the light of fully fogged air in a direction is `albedo · (E_sun · p(θ) + L_sky)`, the single-scattering in-scattering of a uniform medium (Hillaire 2015), with `E_sun` the illuminance of the first directional light (with its colour), `p` the Henyey-Greenstein phase function of the angle between the view and the direction towards the sun, and `L_sky` the average radiance of the sky around the fog. The fog follows the time of day and the colour of the sun without a change of its settings.
2. **The old meaning, light as the camera shows it**, kept with `lit: false`: a stylised fog of a fixed colour (a dark-blue fog at night, a green one under water) that ignores the lights. It does not change with the exposure.
3. **A colour that the user sets for the light of the fog, scaled by the exposure** (a luminance, as the glow of a material): physically placed, but the user must know the luminance of the sky to match it, and it still does not follow the sun.

Option 1 is the default and option 2 the alternative, behind one setting. A scene file that has fog and no `lit` gets option 1: no scene of the repository has fog, and a scene with fog from before keeps a sensible fog, lit by its sun.

### 2. The light of the sky in the fog

1. **The average of the sky's irradiance map up and down** (chosen): for a uniform sky of radiance `L`, the irradiance map holds `L` in every direction (it is the irradiance divided by π), so the mean of up and down is `L`; for a real sky it is the mean of the upper and lower half, each weighted by the cosine. Two reads of a cube map of a few texels per side, the same for every pixel. The scene's `AmbientLight` is added to it.
2. **The sky's light in the direction of the view**, weighted by the phase function: closer to a forward-scattering medium at the horizon, but a phase-weighted integral of the sky is a table of its own, made again whenever the sky changes.
3. **A colour that the CPU measures**: the CPU does not know the sky without a picture, which the GPU draws from the model of the air.

### 3. The phase function

1. **Henyey-Greenstein with `anisotropy` g, 0.6 by default** (chosen): normalised, so that the sun's light in the fog is physical at every angle, with one setting that runs from isotropic (0) to a narrow glow around the sun (0.9). 0.6 makes the fog towards the sun about 65 times as bright as away from it (by the sun's part alone); 0.8, the value of haze, leaves the fog away from the sun almost only lit by the sky, darker than the sky beside it.
2. **A power of the cosine** (Quílez 2010): cheap, but not normalised; its brightness is a second setting with no unit.

### 4. How thick the fog is along the way to a place

1. **The integral of the height fog along the ray** (chosen; Wenzel 2006, Quílez 2010), with the density held at its base value below the base height, as the old function held the amount: the way through the fog counts as an equivalent distance `s` in fog as thick as at the base, and the three modes apply to `s` as they applied to the distance (linear: `(s − start) / (end − start)`; exponential: `1 − e^(−density · s)`; exponential squared: `1 − e^(−(density · s)²)`). With a falloff of 0, `s` is the distance and the fog is as before. A ray that rises leaves the fog: the sky above the horizon gets a band of fog that thins with the angle, which a height of the end point alone cannot give (the sky has no end point).
2. **The old factor of the height of the end point**: the sky would be fogged only in the direction of the horizon, a step a fraction of a pixel high.

### 5. The sky

1. **The background is seen through the fog, as a surface at the far plane along each ray** (chosen): the same function as for surfaces, so that the floor just before the far plane and the sky just after it get the same fog. With a falloff above 0, the fog of a rising ray hardly depends on the far plane: past a few hundred metres the ray is above the fog. With no falloff, the sky is as fogged as a place at the far plane: fog that hides a place at 1 km also hides the sky.
2. **The sky to infinity**: with no falloff every direction of the sky would be only fog.
3. **Not fogged**, as before: the step at the horizon.

The fog is nearer to the camera than the air of the sky in both places: for surfaces as before, and for the sky the table (which holds the air to the end of the atmosphere) is seen through the fog. The two media are separate; the fog's light comes from the sun and the sky at the ground, which already passed through the air above, so nothing is counted twice.

### 6. Shadows in the fog

The fog is not shadowed: the sun lights it also inside a building or behind a wall, as in the shipped fogs that are not volumes. Shadowed fog needs a march with the shadow maps or a volume of froxels (Wronski 2014), issue #762.

## Decision

- `FogSettings` gets `lit` (true by default) and `anisotropy` (0.6 by default). With `lit`, `color` is the albedo of the fog; the default colour becomes white (1, 1, 1), the albedo of water droplets. With `lit: false`, `color` is the light of the fog after the exposure, as before.
- `FogUniform` grows from 48 to 96 bytes: the direction towards the first directional light and its light (colour times illuminance, after the exposure), the scene's ambient light after the exposure, `lit` and `anisotropy`.
- `fog.wgsl` computes the equivalent distance `s` along the ray in closed form and the fog's light, and returns the transmittance and the in-scattered light, which `through_fog` applies as `light · through + in`. Each shader that includes it defines `fog_sky_light()`: the surfaces read their irradiance map (group 5), the background and the sprites read the sky's irradiance map, bound to them for this. Sprites in a frame that does not read the sky get black, and are lit by the sun and the ambient light alone.
- The background pass reads the fog and the irradiance map and draws the sky, with the disc of the sun, through the fog over the distance to the far plane. It has two pipelines: `fs_main`, the sky as before, for frames without fog, and `fs_fogged`, made in the first frame with fog; `SceneBuffers::fog_enabled` chooses. With one entry point that skipped the fog by a branch, the shader compiler arranged the sky's own arithmetic differently, and one pixel in 9 of the 31 pictures of `scripts/same_pictures.sh` differed by 1 of 255.
- Without fog, every picture stays the same in every byte: the shaders of surfaces and sprites skip the fog by a branch, before they read the new fields, and the background draws with its old entry point.

## Consequences

- The fog of a scene follows its sun and sky: warm and bright towards the late-afternoon sun of the Courtyard, lit by the sky away from it, and dark at night. A fog colour that was chosen for the old meaning becomes the albedo, so a blue-grey fog becomes a slightly bluer version of the sky's light; `lit: false` gives back the old look.
- The sky at the horizon of a scene with fog meets the fogged ground without a step, with a band of fog that thins upwards when the fog has a height falloff.
- With a height falloff, a far place at the same height as the camera gets a little more fog than before (the old factor used the height of the place only; the integral counts the fog of the whole way), and a place below the camera seen from above gets less where the way passes through thin fog.
- Each pixel with fog reads the irradiance map twice more and computes one phase function. Without fog, the cost does not change. The background pass has two more bindings and a second pipeline in scenes with fog; the sprite pass two more bindings, with a black cube map of its own for frames without a sky. The fog's buffer grows by 48 bytes, which the counts of the benchmark show in the bytes of the first frame.
- The fog in a shadow is lit as in the sun. Light shafts and shadowed fog are left to issue #762.
