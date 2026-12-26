# ADR-0187: Bloom draws what glows just beside the picture

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-26 |
| Serves | [REQ-RND-106](../requirements/rendering/REQ-RND-106.md), issue #1362, tracker #1353 |
| Supersedes | In [ADR-0126](ADR-0126-bloom-without-a-threshold-that-adds-no-light.md): bloom takes its light from the picture alone |

## Context

- Bloom spreads the light of the picture. A lamp that passes the edge of the picture takes its whole glow with it, within the frames in which its last pixels leave. In the street of the tool `vibe-benchmark stability`, a part of 24 × 24 pixels beside the edge then jumped by up to 149 of 255 in one frame.
- The goal was set before the work: no jump above 2 of 255 at the edge, on the way out and on the way in, by the tool's measure of what stands out. The plain step of the glow of a near and bright lamp that moves by many pixels in a frame is a motion of the picture. It is reported here and not limited.
- The limit for the time was 0.1 ms at 2560 × 1440 on an RTX 2080 SUPER.

## Options considered

All were built as a trial and measured with the tool and the timers of the GPU, on an RTX 2080 SUPER, on 26 December 2026. The times are what each adds to bloom at 2560 × 1440, which takes 0.135 ms.

1. **Only a fade.** Light above white fades out of the glow on the last pixels inside the edge. 0.017 ms. No jump, but a bulb near the edge stands there as a bare dot without a glow. Not chosen.
2. **A true border.** The whole picture is drawn wider and cut. It covers every kind of light. 0.78 ms with 5 % of the height on each side, and 1.65 ms with 10 %. Not chosen, for its time.
3. **A small picture of what glows just beside the edge**, at half or a quarter of the size. At a quarter it is 0.03 ms cheaper, but a small lamp lies between the samples of some frames: small distant lamps still jumped by about 3. Half the size is chosen.

## Decision

**The canvas.** Bloom is computed on a canvas that is wider than the picture by a border on each side: `edge` percent of the height, rounded so that the levels of bloom fit. At the default of 6 % it is 32, 64, 96 and 128 pixels at 540, 1080, 1440 and 2160 lines.

**The small picture.** One pass with half the pixels across and down and 4 samples draws the glowing bodies that reach out of the picture, with their light above white, and the depth of the bodies that hide them. It shades nothing. When nothing glows in the band it is not drawn.

- The light is that of the material: the `emissive` colour and its texture, the holes of a masked material, and the fog between the body and the camera. A wall between the lamp and the camera hides it.
- A body is drawn at least 12 pixels of the picture wide, with the same light in all. A narrower one lies between the samples of some frames. At a least width of 8 pixels, small lamps still jumped by 2.6.

**The way over the edge.** On the last half border inside the picture, the light above white is handed over from the picture to the small picture. Outside, it fades to nothing over the border. So a lamp that leaves loses its glow over a distance, and one that comes gains it over the same.

**Light up to white** of surfaces beside the picture is not known. It is taken as in a mirror at the edge. Without that, the picture would get darker towards its edge.

**The setting.** `edge` in `SceneBloom` and `BloomSettings`, on by default. At `0` the canvas is the picture, the pass is not there, and picture and time are those of before.

## Result

The largest jump beside the edge by the tool's measure, in steps of 255, as the mean of eight starting places. "None" is none above 2.

| Walk | Before | Now |
|---|---|---|
| Along the street, lamps go out | 147.9 | 2.7, a lit wall |
| The same backwards, lamps come in | 124.7 | 3.6, a lit wall |
| Turn | 14.3 | none |
| Turn backwards | 47.3 | none |
| Small distant lamps go out, 3 degrees a second | 98.2 | none in seven places, 2.1 in one |
| Small distant lamps come in, 3 degrees a second | 75.9 | none in seven places, 2.0 in one |
| Still camera, small distant lamps in the band | none | none |

- **The wall** is a lit house wall that passes the right edge. It is no lamp, and it jumped as much before: 2.6 to 2.8 along the street and 3.3 to 4.1 backwards.
- **The plain step**, reported and not limited: 26 along the street, before 235; at most 5.1 in the turn, before 49; 5.8 with the small lamps, before 190.
- **Flicker with a still camera** did not grow: 0.0010, before 0.0020.

## The time

Bloom at 2560 × 1440, the median of 200 frames, two runs that differ by at most 0.004 ms.

| Scene | `edge` 0 | `edge` 6 | More |
|---|---|---|---|
| Nothing glows beside the edge | 0.133 | 0.203 | 0.070 |
| The street, small lamps in the band | 0.135 | 0.245 | 0.110 |
| 1,000 bodies that hide, one that glows | 0.137 | 0.250 | 0.113 |
| 1,000 bodies that glow | 0.136 | 0.290 | 0.154 |

- **Known excess.** The street is over the limit of 0.1 ms by 0.01, and 1,000 glowing bodies beside the edge by 0.05. It is accepted: the second case is rare, the number of bodies in a band is bounded by the scene, and the width is a setting whose 0 costs nothing. The trial, without textures, holes and fog, added 0.059 ms with nothing beside the edge and 0.098 ms on the street.
- 0.07 ms of it is the wider canvas, in every frame. Near the edge, the first step of bloom reads the picture and the small picture.
- On the processor, choosing the bodies takes up to 0.14 ms with 1,000 that glow, and 0.06 to 0.09 ms on the street.
- The Apple M5 is not measured. Issue #1428 has it.

## What is not drawn beside the picture

The disc of the sun, sprites, transparent bodies and bright reflections are not in the small picture. Their light above white leaves the glow over the last half border inside the edge, so it goes over a distance and is gone when they are. Each was measured once in a slow turn, on the way out and in. The largest jump:

| Light | Out, before | Out, now | In, before | In, now |
|---|---|---|---|---|
| Disc of the sun | 4.8 | 2.2 | 3.8 | 2.3 |
| Bright reflection | 25.7 | none | 40.2 | none |
| Transparent body | 111.5 | none | 82.6 | none |
| Sprite | 128.4 | 83.7 | 127.2 | 87.3 |
| Solid body, for comparison | 111.0 | none | 91.6 | none |

The sun and the sprite still jump. Issue #1442 has the sprite, whose glow now goes little by little and whose last pixels still jump, and issue #1443 the sun.

## Limits

- The small picture knows the fog, and not the air between the camera and a distant body, nor the light that the air scatters. A lamp in thick lit air is a little too bright while it is beside the picture.
- The fog is taken at the middle of a body, so a long tube that reaches into the fog has one brightness.
- A light that shows only in a mirror beside the picture is not known.
