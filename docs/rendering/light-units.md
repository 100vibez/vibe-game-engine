# Light Units and Exposure

The renderer takes light in the units of real light ([REQ-RND-047](../requirements/rendering/REQ-RND-047.md), [ADR-0040](../decisions/ADR-0040-light-in-physical-units.md)). Values can be taken from a table of real light, and the camera is exposed as a photographer would expose it.

## Units

| Field | Unit | Note |
|---|---|---|
| `DirectionalLight::intensity` | lux | The illuminance on a surface that faces the light. `color` is multiplied in: a white light of 100,000 gives 100,000 lux |
| `PointLight::intensity`, `SpotLight::intensity` | candela | The illuminance at 1 m, which falls with the square of the distance. A light of `L` lumens that shines in all directions has `L / 4π` candela |
| `Material::emissive` × `emissive_intensity` | cd/m² | The luminance of the glow, as that of a screen |
| `AmbientLight` color × intensity | cd/m² | The luminance of light that comes from everywhere. A scene without one has 0.1 |
| `Skybox::intensity` | factor | Without a picture: of the sky of a clear day, which the sun of the scene lights. With a picture and no `illuminance`: cd/m² for a value of 1 in the picture |
| `Skybox::illuminance` | lux | With a picture: what the sky gives a horizontal surface without its sun. The picture is scaled to it, and its sun is cut off |
| `CameraExposure::ev100` | EV100 | The exposure value at ISO 100 |

The Inspector of the editor shows the unit next to each of these fields.

A model file gives the glow of its materials as a colour from 0 to 1 times a strength (`KHR_materials_emissive_strength`). In a glTF file, a value of 1 is 1 cd/m²; in a file written by the exporter of Blender, it is 683 cd/m², because that exporter writes the strength of emission of Blender without converting it ([REQ-RND-059](../requirements/rendering/REQ-RND-059.md), ADR-0040, section 5). The import settings of the file can give another value: `"emissive_luminance": 1.0` in its `.vmeta`.

## Values of real light

| Light | Value |
|---|---|
| The sun on a clear day, high in the sky | 100,000 lux |
| The sun an hour after sunrise | 10,000 to 30,000 lux |
| The full moon | 0.1 to 0.3 lux |
| A light bulb of 100 W (1,700 lm) | 140 cd |
| A candle | 1 cd |
| A phone screen | 400 to 1,000 cd/m² |
| A neon sign | 1,000 to 3,000 cd/m² |

## The sky

A `Skybox` without a picture is the sky of a clear day: the light of the sun scattered by the air (Hillaire 2020). The sun is the first directional light of the scene, the one that casts shadows. The sky follows its direction (blue overhead at noon, orange near the horizon at sunset) and its illuminance: on a horizontal surface, the sky adds about a sixth of the light that the sun gives, as a clear sky does ([REQ-RND-048](../requirements/rendering/REQ-RND-048.md)). The background shows the disc of the sun.

Without a directional light, the sky without a picture is dark.

A picture of the sky is seldom calibrated: its values are relative, and its sun is a few very bright texels. Give it an `illuminance` ([REQ-RND-049](../requirements/rendering/REQ-RND-049.md)). The texels brighter than 64 times the median of the sky are taken as its sun and cut off, because the directional light is the sun of the scene. The rest is scaled to give a horizontal surface that many lux. Turn the picture (`rotation`) so that its sun is where the directional light comes from.

| Sky, without the sun | Illuminance on a horizontal surface |
|---|---|
| Clear, sun at 60 degrees | 10,000 to 21,000 lux |
| Clear, sun at 30 degrees | 9,000 to 18,000 lux |
| With clouds that the sun lights | more, up to 60,000 lux |

The clear skies are the model of the European Solar Radiation Atlas for a Linke turbidity of 2.5 to 4.5, with 120 lumens for each watt of the light of the sky. The largest light from the sky is the one measured in the UK (both in the annex to CIBSE Guide A, 2015).

## Exposure

`CameraExposure` on the entity of the camera sets how bright the light is shown. The light of a luminance `L` cd/m² becomes `L / (1.2 · 2^EV100)` before the curve of tone mapping (Lagarde and de Rousiers 2014). Each step of 1 halves the brightness of the picture.

| Scene | EV100 |
|---|---|
| Snow or sand in the sun | 16 |
| A sunny day (f/16 at 1/100 s, the "sunny 16" rule) | 14.6 to 15 |
| In the shade on a sunny day, or a cloudy day | 12 to 13 |
| A bright office | 7 to 8 |
| A room at home in the evening | 5 to 6 |
| A street at night | 0 to 2 |
| Moonlight | −2 to −3 |

```json
"Camera": { "is_active": true },
"CameraExposure": { "ev100": 15.0 }
```

Without `CameraExposure`, the light is shown as it is: a luminance of 1 becomes 1. That is EV100 −0.26, the exposure of a scene lit by about 1 lux, and the exposure that scenes made before the units had. A scene without any light gets a sun of π lux from the engine, which gives a white surface that faces it the luminance 1, so that it is seen at that exposure.

With automatic exposure (`Exposure::Adapting`), the renderer measures the picture after the exposure of the camera and adds its own, so that both together are the EV100 that a light meter shows. Its limits are in stops around the exposure of the camera.

## A late afternoon

The courtyard of the demo uses these values:

```json
"DirectionalLight": { "intensity": 40000.0, "color": [1.0, 0.8, 0.6], "direction": [0.548, -0.407, -0.731], "cast_shadows": true },
"Skybox": { "picture": "Content/Fetched/Sky/qwantani_late_afternoon_puresky_2k.hdr", "rotation": 179.17, "illuminance": 14000.0 },
"CameraExposure": { "ev100": 13.0 }
```

The picture is turned so that its sun is where the directional light comes from, at the same bearing. Its sun stands at 19 degrees; the light of the scene comes from 24 degrees, so that the walls of 4 metres throw shadows of 9 metres and not of 11, and the difference is not seen on the sky. Without a picture, the sky of a clear day follows the directional light by itself. The room of the demo has the same sky, with its sun at 19 degrees so that it reaches far into the room through the window, and an exposure of 7.2, for a room lit by day and by its lamps.

The colour of the sun is that of the sun of the picture, low in the sky. In the light of a clear day high in the sky it would be about [1.0, 0.95, 0.88], daylight at about 5,500 K. Fog is lit by the sun and the sky (ADR-0129), so it suits any exposure; only fog with `lit: false` keeps a colour that the exposure does not change.
