# ADR-0234: The shade of a body from boxes that a game gives it

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-30 |
| Requirements | [REQ-RND-171](../requirements/rendering/REQ-RND-171.md) |

## Context

A car on a wet road looked as if it floated. The mirrored ray from the road under and just behind it meets its underside. No camera sees that, so the search on the screen finds nothing and the road keeps the light of the open sky (#1744). Ambient occlusion darkens the mirrored light with the same number as the even light, and it reads the same picture. The openness of the sky ([ADR-0227](ADR-0227-openness-of-the-sky-in-blocks-around-the-camera.md)) leaves out what moves.

## What others do

These were read for this decision:

1. **A volume of cones around a body.** Reed, *Ambient Occlusion Fields and Decals* (talk about a shipped game). A volume texture around a rigid thing, a car among them, holds in each cell the direction and the width of what hides the sky, made before the game runs, 32 × 16 × 8 cells for a car. It is drawn as a box over the picture. The talk names our gap: occlusion on the screen knows nothing of what lies behind something else. Where the volume ended, a box showed in the picture, until the values were brought to zero at its border. It darkens the even light only.
2. **Ellipsoids and capsules for figures.** Iwanicki, *Lighting technology* (2013). Only a summary of it and what a talk of 2020 on the next game says were read: it works well between things, and is too coarse for the shade of a thing on itself.
3. **The even light behind a box, exactly.** Quilez, [*Box occlusion*](https://iquilezles.org/articles/boxocclusion/) and [*Box functions*](https://iquilezles.org/articles/boxfunctions/). The part of the even light that a polygon hides is a sum over its edges (Lambert). The same page has a soft shadow of a box for one ray. It is full as soon as the middle ray hits and soft only outside, so it is too dark for a mirrored lobe.
4. **The same sum for a glossy lobe.** Heitz, Dupuy, Hill and Neubelt, *Linearly transformed cosines* (2016; [the notes of the talk](https://www.advances.realtimerendering.com/s2016/s2016_ltc_rnd.pdf) were read). Directions that are stretched to the shape of the lobe turn its integral over a polygon into the sum for even light. The matrices come from a table. The notes also give the sum without an arc cosine, whose errors show as rings.
5. **Occlusion of the mirrored light from the occlusion, the roughness and the view.** Lagarde and de Rousiers, course notes (2014), listing 26. The authors call it "not physically based", and useful where the search on the screen finds nothing.
6. **A cone of what is open against the cone of the lobe.** Jimenez and others, *Practical real-time strategies for accurate indirect occlusion* (2016).

## Decision

**A game gives a body one box or a few** (`BodyShade`). For each point outside of a box the shader takes the box out of the light of the sky: out of the even light with the sum over the outline of the box as the point sees it (3), and out of the mirrored light with the same sum over stretched directions (4).

- **The stretch needs no table.** The slopes of the half vectors of the GGX lobe with `alpha` have the density `1 / (1 + t² / alpha²)²`, and that of a stretched cosine has the same form. Around the mirrored ray the slopes are twice as wide, so the stretch is `2 alpha` in the plane of the view and `2 alpha (N·V)` across it. What of the lobe lies under the surface is left out by the slope of the horizon.
- **Checked before it was built** against rays that were counted, for a box of 1.9 × 0.9 × 4.4 m that is 0.25 m over a road of roughness 0.3. At the six places of REQ-RND-171 both parts were within 0.01. In 180 other places, with a roughness from 0.1 to 0.6 and views from flat to steep, the even part was within 0.03 everywhere. The mirrored part was off by 0.02 on average, by less than 0.06 in nine places of ten, and by 0.38 at the worst, on a rough road at a flat view.
- **A box and not capsules.** The underside of a car is flat, wide and close to the road, and what the road mirrors is its straight lower edge. A capsule as wide as a car is as high as it is wide; several beside one another leave gaps between them and cost more than the six edges of one outline. For the limbs of a figure capsules would be right. They can come later as a second shape.
- **Not a volume texture** (1): it takes a tool, memory and a texture for every body, and holds one cone, which cannot give the edge that a wet road mirrors.
- **The game gives the box.** The engine does not guess it from the mesh: the box around a car holds its mirrors and its spoiler, reaches down to the road with the tyres, and would hide the gap that is to be shaded.
- **Levels.** The boxes are the same on every level, without a texture or a pass of their own. A ray, where the hardware has them, may follow. Whether the lowest level bears the price of 16 boxes is a matter of the measured times, and its number may be lower.

## Consequences

- A box is not the outline of a body. Its border in the mirrored light is as soft as the lobe, and sharp only on what is close to a mirror.
- What lies inside of a box is left as it is. A cabin does not get darker by it.
- Where the search on the screen finds something, that is shown, as before. The box counts where it finds nothing.
- **On a rough road at a flat view the mirrored part can be too bright.** At the worst place of the check (roughness 0.55, the camera about 8° over the road) 0.67 of the light was left where 0.29 is right. Someone who looks along a dry, coarse road from close to the ground sees the shade near the body lighter than it should be, and its end softer. On a wet road, where a body seemed to float, the error is small: a smooth lobe is what the sum fits best.
- **A game that gives no box pays for one comparison in each lit pixel**, of a number with zero. Its pictures stay as they are, no pass and no texture is added, and no shader is made when the first box comes.
- **A box that moves is no new light for the reflection probes.** They show nothing that moves, and one step of a car would draw all of them again. The boxes that are there while a probe is drawn still darken the ground in its picture, until it is drawn again for another reason.
- **A frame has 16 boxes.** A pixel first asks for each whether it is within reach, which is twice the way from the middle of the box to its corner, and only then adds up its edges. Where several boxes reach one pixel, each takes its part of what the others left. In a scene with more than 16, those count that look largest from the camera, by their size over their distance. The last ones reach less far the closer they are to being left out, so none goes with a step. A field of sixteen karts with one box each is whole. A box whose half diagonal is under a fiftieth of its distance fades out in the same way: for a car from about 120 to 240 m.
- **Boxes that stand behind each other count twice.** What one box leaves is multiplied by what the next one leaves, also where both hide the same part of the sky. More boxes are not always better. The outline of a car, built from its measures and counted with rays outside of the engine at 36 places and looks, was met best in the even light by one box around the lower body, up to the edge of the tail (off by 0.014 on average, 0.03 at the worst). With a second box for the cabin it was off by 0.043 and 0.12, because the body already hides the cabin from the road beside it. The mirrored light was a little better with the cabin: 0.025 on average against 0.032. One box up to the roof was the worst in the mirrored light, 0.069 and 0.62: it makes the road too dark far behind the tail. A game should begin with the part of a body that is lowest and widest.
- With the openness of the sky (ADR-0227) or light probes a body at rest is also met by their rays. The ground under it then loses the light twice and is too dark. ADR-0227 stays off in games with a cabin that is driven, so no game has both today.
- Rejected after a count: the formula (5) on `Medium` and the cone (6) on `High`. The mirrored light of an even sky was counted with rays on a road beside a black wall 3 m high, in 180 cases: open road and 0.1 to 4 m from the wall, roughness 0.15 to 0.9, the camera 8°, 20° and 45° over the road, looking at the wall, along it and away from it. The count was made in a script with the true part of the even light, not in the engine, so it shows the best that both can do. The part under the horizon was divided out of the cone, whose overlap with the lobe is an approximation. The mean distance from the count:

  | | Today: the even part | Formula (5) | Cone (6) |
  |---|---|---|---|
  | All cases | 0.231 | 0.230 | 0.212 |
  | Looking at the wall | 0.377 | 0.376 | 0.066 |
  | Looking along the wall | 0.120 | 0.119 | 0.386 |
  | Camera 8° over the road | 0.264 | 0.265 | 0.351 |

  The formula gains nothing. The cone is right where the road mirrors the wall, too dark along the wall, and worse than today at the flat view of a driver. Both would also change the mirrored light of every picture without a box, and neither sees the underside of a body.
- Rejected: a wider or thicker occlusion on the screen. It reads the same picture, without an underside.
