# Light Units and Exposure

The renderer takes light in the units of real light ([REQ-RND-044](../requirements/rendering/REQ-RND-044.md), [ADR-0040](../decisions/ADR-0040-light-in-physical-units.md)). Values can be taken from a table of real light, and the camera is exposed as a photographer would expose it.

## Units

| Field | Unit | Note |
|---|---|---|
| `DirectionalLight::intensity` | lux | The illuminance on a surface that faces the light. `color` is multiplied in: a white light of 100,000 gives 100,000 lux |
| `PointLight::intensity`, `SpotLight::intensity` | candela | The illuminance at 1 m, which falls with the square of the distance. A light of `L` lumens that shines in all directions has `L / 4π` candela |
| `Material::emissive` × `emissive_intensity` | cd/m² | The luminance of the glow, as that of a screen |
| `AmbientLight` color × intensity | cd/m² | The luminance of light that comes from everywhere. A scene without one has 0.1 |
| `Skybox::intensity` | factor | Without a picture: of the sky of a clear day, which the sun of the scene lights. With a picture: cd/m² for a value of 1 in the picture |
| `CameraExposure::ev100` | EV100 | The exposure value at ISO 100 |

The Inspector of the editor shows the unit next to each of these fields.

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

A `Skybox` without a picture is the sky of a clear day: the light of the sun scattered by the air (Hillaire 2020). The sun is the first directional light of the scene, the one that casts shadows. The sky follows its direction (blue overhead at noon, orange near the horizon at sunset) and its illuminance: on a horizontal surface, the sky adds about a sixth of the light that the sun gives, as a clear sky does ([REQ-RND-045](../requirements/rendering/REQ-RND-045.md)). The background shows the disc of the sun.

Without a directional light, the sky without a picture is dark. A sky with a picture is as its picture is.

## Exposure

`CameraExposure` on the entity of the camera sets how bright the light is shown. The light of a luminance `L` cd/m² becomes `L / (1.2 · 2^EV100)` before the curve of tone mapping (Lagarde and de Rousiers 2014). Each step of 1 halves the brightness of the picture.

| Scene | EV100 |
|---|---|
| Snow or sand in the sun | 16 |
| A sunny day | 15 |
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

With automatic exposure (`Exposure::Adapting`), the renderer measures the picture after the exposure of the camera and adds its own. Its limits are in stops around the exposure of the camera.

## A sunny day

The scenes of the demo use these values:

```json
"DirectionalLight": { "intensity": 100000.0, "color": [1.0, 0.95, 0.88], "direction": [-0.4, -1.0, -0.3], "cast_shadows": true },
"Skybox": { "intensity": 1.0 },
"CameraExposure": { "ev100": 15.0 }
```

The colour of the sun is that of daylight at about 5,500 K. Fog keeps a colour that the exposure does not change, so it suits a scene at EV100 −0.26 and is too dark in a sunny one.
