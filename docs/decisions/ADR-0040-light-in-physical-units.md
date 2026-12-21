# ADR-0040: Light in physical units, a sky lit by its sun, and the exposure of the camera

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#680) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-047, REQ-RND-048, REQ-RND-049, REQ-RND-059, REQ-EDITOR-088. Issues #658 and #819 |

## Context

The courtyard of the demo, with a sun of intensity 1.2 and the sky without a picture, looked washed out in the game and in the editor (issue #658): walls, floor and sky were the same pale blue-grey, and the shadows were faint. What the code on `develop` did:

- **No unit.** `DirectionalLight::intensity` was a "brightness multiplier". The shader treats colour × intensity as the illuminance on a surface that faces the light: a white matt surface gets `intensity / π`. A point or spot light is divided by the square of the distance, so its intensity is a luminous intensity. Nothing said so.
- **The sky did not depend on the sun.** The sky without a picture was a fixed gradient with a radiance of 0.4 to 0.95, and a glow towards (0.5, 0.3, 0.8), wherever the sun was. A horizontal surface got about 1.9 from it: almost twice the 1.04 that the sun of the demo gave it. On a clear day, the sky gives a sixth of what the sun gives (see "Sources").
- **The exposure was fixed at 1, with ACES.** The sky and most surfaces were between 0.4 and 0.9 before the curve, where it is flat, so they all became light grey.
- **An ambient light of 0.1** was added when a scene had none.

The sky was the main cause: with the sun fixed, the shadow on the floor was two thirds as bright as the floor in the sun, where a clear day gives a fifth to a tenth.

## Decision

### 1. Units

| What | Unit | A sunny day |
|---|---|---|
| `DirectionalLight::intensity` × the luminance of `color` | illuminance in lux, on a surface that faces the light | 100,000 |
| `PointLight::intensity`, `SpotLight::intensity` | luminous intensity in candela (lux at 1 m) | a 100 W bulb: 140 (1,700 lm / 4π) |
| `Material::emissive` × `emissive_intensity`, `AmbientLight` | luminance in cd/m² | a screen: 200 to 1,000 |
| `Skybox::intensity` | without a picture: a factor of the sky of a clear day; with a picture: cd/m² for a value of 1 | 1 |
| `CameraExposure::ev100` | exposure value at ISO 100 | 15 |

The numbers that the shaders compute did not change: they were already these quantities, without a name. A scene that set 1.2 for its sun had a sun of 1.2 lux.

### 2. The sky without a picture is lit by the sun of the scene

It is the sky of Hillaire (2020): the light of the sun scattered by molecules and aerosols, once and more often, from a table of the transmittance (as Bruneton and Neyret 2008 lay it out) and one of the light scattered more than once, which are drawn once, and a march of 40 steps along each direction of the cube map, which is drawn again when the sun or the exposure changes. The sun is the first directional light of the scene, which casts the shadows. Its illuminance on the ground divided by the transmittance of the air towards it gives the light at the top of the air, which the sky is made of. So the sky is always the one that goes with that sun, at any value of the sun.

The air is that of Hillaire (Earth, molecules and ozone), with more aerosols: an optical depth of 0.08 in place of 0.005, the air of a clear day and not of the clearest. With it, the sky gives a horizontal surface 0.17 of the light that the sun gives it at 60 degrees. The clear-sky model of the European Solar Radiation Atlas gives 0.11 to 0.28 for a Linke turbidity of 2.5 to 4.5 (the range of clear days). The ground below the horizon reflects a fifth of the light that the sun and the sky give it (Bruneton and Neyret 2008, equations 14 and 15; REQ-RND-054, issue #746).

The background shows the disc of the sun, 0.53 degrees wide, with the illuminance of the sun spread over its solid angle and the edge darkened. The disc is not in the maps that light the surfaces, because the directional light already gives that light. A sky with a picture is not changed: its picture has its own sun.

Without a directional light, the sky without a picture is dark.

### 3. The exposure of the camera, applied where the light is made

`CameraExposure { ev100 }` is a component on the entity of a camera. When that camera is active, all light of the scene is multiplied by `1 / (1.2 · 2^EV100)`, the exposure of Lagarde and de Rousiers (2014, section 5.1) from the saturation-based speed of ISO 12232: a luminance of 1.2 · 2^EV100 cd/m² reaches 1. The factor is applied to the lights, the sky, the ambient light and the glow of materials before the frame is drawn, so the picture holds the light as the sensor receives it: values around 1 at every exposure. The 16-bit floats of the picture, the squeezing of temporal anti-aliasing, the threshold of bloom and the curve of tone mapping all work in that range, as they did before. Without it, a sunlit white wall is 30,000 cd/m², half of the largest 16-bit float; the highlight of the sun on a smooth surface is more than that, and the disc of the sun, 1.4 · 10⁹ cd/m², does not fit at all.

Without `CameraExposure`, the factor is 1: the light is shown as it is, as before. Automatic exposure (`Exposure::Adapting`) works on the light after this factor, so its limits are in stops around the exposure of the camera.

The editor draws the scene with the exposure of the scene's active camera, so the viewport shows what the game shows.

### 4. A picture of the sky is set by the illuminance that it gives without its sun (amendment of 2026-12-14)

The demo's levels got a picture of a partly cloudy sky. Its values are relative, about 1, as in most pictures that are not calibrated. With the exposure of a sunny day it was black, and shadows had no light from the sky. Its sun is a few texels of up to 72,000 that give three times the light of the rest of it.

A `Skybox` with a picture has an `illuminance`: the lux that the sky gives a horizontal surface without its sun. When it is greater than 0:
- the texels brighter than 64 times the median above the horizon are the sun, and are cut off to that luminance;
- the picture is scaled so that the rest gives that illuminance, measured once when the picture is loaded.

The scene's directional light is then the only sun, and nothing is lit by the sun twice. Without `illuminance`, the values of the picture are cd/m² times `intensity`, as before.

A clear sky gives 10,000 to 20,000 lux with the sun at 48 degrees, by the same tables of ESRA. The demo's partly cloudy sky gets 20,000, the upper end, because its clouds are lit by the sun.

Options considered:

1. **A factor only (`intensity` in cd/m² per value).** The person has to know the values of the picture. Kept as the case without `illuminance`.
2. **Calibrate by the luminance of a part of the picture,** such as the zenith. One point of a cloudy sky says little about its light.
3. **Calibrate by the illuminance with the sun of the picture.** The sun of the picture would light the scene a second time beside the directional light, and its few texels decide the scale.
4. **Calibrate by the illuminance without the sun, and cut the sun off.** Chosen. It is the quantity that the tables of daylight give, and the directional light keeps its shadows.
5. **Find the sun of the picture and make the directional light from it.** Possible later: the direction is known from the brightest texels, but not the illuminance, since pictures clip their sun.

The cut-off factor of 64 is chosen, not measured over many pictures. With the demo's picture, factors from 16 to 256 change the measured light by 12 %.

### 5. The glow of a model file is in the units of the program that wrote it (amendment of 2026-12-15)

The lamps of the demo are models of Poly Haven in glTF. Their glow was less than 1 cd/m², and they looked switched off at every exposure of a lit scene (issue #819).

**What glTF says.** The emissive colour of a material, from 0 to 1, times its emissive texture, is a luminance: a value of 1 is "a luminance of one candela per square meter" of the reference white D65 (glTF 2.0, "Materials", "Emissive Parameter"). The extension `KHR_materials_emissive_strength` adds `emissiveStrength`, 1 by default, which multiplies that colour; it is "a unitless multiplier" that "does not alter the physical units" of glTF. A file that follows the specification is therefore in cd/m², the unit of `Material::emissive` × `emissive_intensity`, at 1 cd/m² for a value of 1.

**What the files of Blender hold.** All 21 models of Poly Haven that the demo fetches were written by the exporter of Blender (`asset.generator` "Khronos glTF Blender I/O", versions 1.6 to 4.4), as are most free models. Measured with Blender 5.2.1 and its exporter 5.2.40, in a scene without other light:

- Cycles draws a surface with an emission strength of 100 with the radiance 100. A sun of 4 gives a white Lambert surface 1.2732 (4 / π), so the strength of emission is a radiance in the same watts as the lights of Blender.
- The exporter, in its default lighting mode "Standard: Physically-based glTF lighting units (cd, lx, nt)", writes `emissiveStrength` 100: the strength of Blender without a conversion. Its code multiplies the watts of its lights by 683 lm/W (`PBR_WATTS_TO_LUMENS`) and leaves emission as it is; the description of the option says "Applies to lights", with a note to do the same for emissive materials. The issue of the exporter that asks for it (KhronosGroup/glTF-Blender-IO #1766) is open since 2022; a comment there found that 683 times the value matches what Cycles draws.
- The exporter folds a strength up to 1 into the emissive colour, so a file without the extension, written before it existed, is in the same units.

**Checked against lamps of known luminance.** The mean of the lit texels of the emissive textures, as linear luminance, times the strength of the file:

| Lamp | In the file | 1 cd/m² | 176.67 cd/m² | 683 cd/m² |
|---|---|---|---|---|
| `industrial_wall_lamp` | 100 × 0.27 | 27 | 4,750 | 18,400 |
| `hanging_industrial_lamp` | 25 × 0.58 | 14 | 2,550 | 9,850 |
| `lantern_chandelier_01`, without the extension | 0.77 | 0.77 | 135 | 520 |

A fluorescent tube is 12,000 cd/m², a frosted incandescent bulb 130,000, the white of a monitor 80 to 250. With 683 cd/m² for a value of 1, the bulbs of Poly Haven are between a fluorescent tube and a frosted bulb; with 1, they are darker than a monitor.

The decision:

- A value of 1 in a file is 1 cd/m², as glTF says.
- In a file whose `asset.generator` begins with "Khronos glTF Blender I/O", a value of 1 is 683 cd/m²: the factor that the exporter gives the lights of the same file, so that the glow keeps the ratio to the lights that the author saw in Blender.
- The import settings of a file (`emissive_luminance`) give the value for it, in place of both.

Options considered:

1. **1 cd/m² for every file, as glTF says.** Correct for files that follow it. For the files of Blender, the lamps are off. Kept for files of other programs.
2. **176.67 lm/W for the files of Blender.** Since November 2026 the specification names 176.67 lm/W as the luminous efficacy of its white light (KhronosGroup/glTF pull request #2703), and an issue of the exporter proposes it (#2554). It is the right number to convert a radiance of white light, but the exporter still converts its lights with 683, so the glow would be 3.9 times too dim against the lights of its own file, and the bulbs below a fluorescent tube.
3. **683 cd/m² for the files of Blender.** Chosen.
4. **One value for a whole project.** A project has models of several programs.
5. **Only the import setting, 1 by default.** Every model of Blender would need a setting by hand to glow.

When the exporter converts emission itself, its newer files will be 683 times too bright. Its version is in `asset.generator`, so the rule can then end at that version; until it is known, the import setting covers a file.

## Options considered

### For the sky

1. **A fixed gradient with a factor (before).** No ratio to the sun. Rejected: it is the defect.
2. **The gradient multiplied by the sun.** Gives the right total with a tuned factor, but the colour does not change with the height of the sun, the sky around the sun is not brighter, and the factor is a guess.
3. **Preetham et al. (1999), or Hosek and Wilkie (2012).** Fitted formulas for the radiance of a clear sky from the height of the sun and the turbidity. Cheap. Hosek and Wilkie show the errors of Preetham for a low sun and near the horizon; Hosek and Wilkie need about 1,600 numbers of fitted data, and both give a radiance per sun of their own, so the sun of the scene has to be matched to them.
4. **Hillaire (2020).** Physically based, without fitted data: the parameters are those of the air. Correct for a low sun, and the same model can later give aerial perspective and a sky seen from above. The cost is in drawing the cube maps, only when the sun changes. Chosen.

### For the exposure

1. **A fixed exposure in the configuration of the renderer, in EV100.** The default would be 15 for daylight, and every scene of the tests and examples, which are lit by 1 to 3 lux, would become black; or it would be about 0, and a scene in lux would be white. The editor uses the default configuration, so it could not follow the scene.
2. **Automatic exposure by default.** Every scene looks right without a setting. But "white wall and black wall become the same grey" (REQ-RND-023), the editor needs a picture that is settled at once (REQ-EDITOR-068), and every test that measures light would measure the meter instead.
3. **The exposure on the camera, applied at the end** (in tone mapping). The picture would hold 30,000 for a sunlit wall: bloom, temporal anti-aliasing and the 16-bit picture would have to know the exposure.
4. **The exposure on the camera, applied where the light is made.** Chosen.

### For where the exposure lives

`CameraExposure` is a component of its own and not a field of `Camera`, so that `Camera` keeps its fields and a scene without it keeps its picture. A setting of the whole scene, as `AmbientLight` is, was considered; the exposure belongs to the camera, as it does in a photograph, and a scene with two cameras, one outside and one inside, can give them different ones.

## Sources

| Topic | Read |
|---|---|
| Sky | Hillaire 2020, "A Scalable and Production Ready Sky and Atmosphere Rendering Technique", Computer Graphics Forum 39(4), EGSR 2020: sections 4 and 5, and the parameters of the air. Bruneton and Neyret 2008, "Precomputed Atmospheric Scattering", EGSR 2008: the layout of the table of the transmittance, and the light of the sky on the ground (equations 14 and 15) |
| Light of the sun and the sky | The clear-sky model of the European Solar Radiation Atlas (Rigollier, Bauer and Wald 2000, Solar Energy 68(1)), in the annex "Solar radiation, longwave radiation and daylight" to CIBSE Guide A (2015): table 8, beam irradiance, and figure 8, diffuse irradiance, by solar altitude and Linke turbidity; section 5.3, luminous efficacy of Kinghorn and Muneer |
| Exposure | Lagarde and de Rousiers 2014, course notes of the SIGGRAPH 2014 course "Physically Based Shading in Theory and Practice", section 5.1 |
| Glow of model files | The Khronos Group, glTF 2.0 specification: "Coordinate System and Units" and "Materials", "Emissive Parameter"; the extension `KHR_materials_emissive_strength`, "Physical Units"; pull request #2703 of KhronosGroup/glTF ("Clarify light units", 2026). The exporter of Blender (KhronosGroup/glTF-Blender-IO), version 5.2.40: `blender/exp/lights.py`, `blender/exp/material/extensions/emission.py`, and its issues #1766 and #2554. Luminance of lamps: Philips Lighting Academy, *Basics of light and lighting* (2008), and the table "Orders of magnitude (luminance)" of Wikipedia |

## Consequences

- A scene in physical values needs `CameraExposure` on its camera; the scenes of the demo have it.
- The sun that the engine gives a scene without any light had an illuminance of 1 and now has π, so that a white surface facing it has the luminance 1 and the sky that follows it is seen at the exposure of 1. A new, empty scene in the editor is therefore shown in daylight, as before.
- Scenes that rely on the old sky get less light from it, about a sixth of their sun on a horizontal surface instead of 1.6 times. Scenes with only lamps and the sky without a picture get none from the sky. The tests that this changed are named in the pull request.
- The sky without a picture is drawn again when the sun or the exposure changes: 6 faces of 256 × 256 with 40 steps each, and the maps that are filtered from it.
- `SkySource::BuiltIn` has a `sun`. `SkyboxUniform::with_sun`, `Lighting::expose` and `Lighting::sun` are new. `LightingUniform` has an `exposure` in place of padding.
- Fog keeps a colour that is not multiplied by the exposure. Its colour is what it shows at an exposure of 1; in a scene in lux it is too dark. Lighting the fog by the sun and the sky is open.
