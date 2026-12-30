# REQ-RND-171: A body darkens the light of the sky on what lies near it

| Field | Value |
|---|---|
| ID | REQ-RND-171 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1744, from a car that looked as if it floated over a wet road |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

A game SHALL be able to give a body that moves a simple shape by which it takes the even and the mirrored light of the sky from the surfaces near it, on every level of hardware, also where no camera sees the side of the body that a surface faces.

## Rationale

The road right under a car should be the darkest place around it. The picture does not show the underside of the car, so every effect that reads the picture leaves the road there as bright as the open road, or brighter where it is wet. The eye then takes the mirror image of the tail, which lies apart from the car, for its shadow, and the car floats.

## Acceptance criteria

1. An entity with `BodyShade` has a box of its own, given by its middle and half of its size in the space of the entity, that follows the entity. Several boxes are several entities below it. A scene file holds it.
2. A black box of 1.9 × 0.9 × 4.4 m, 0.25 m over a road of roughness 0.3 under an even sky, is seen from a height of 1.9 m and 3.4 m behind it. Of the light that the road has without the box, these parts are left behind the box, each within 0.05:

   | Behind the box, in metres | -0.3 | 0.05 | 0.3 | 0.7 | 1.1 | 1.6 |
   |---|---|---|---|---|---|---|
   | Even light | 0.14 | 0.54 | 0.66 | 0.81 | 0.89 | 0.95 |
   | Mirrored light | 0.01 | 0.01 | 0.02 | 0.05 | 0.23 | 0.87 |

3. Criterion 2 holds on every level, with the effects that read the picture off. While the body moves the road has the light that it has under the body at rest in the same place.
4. A scene in which nothing has a `BodyShade` gives the picture that it gave before, to one step of 255 at the most, and has no pass, texture or buffer more. The first one that comes in play makes no shader anew.
5. The effect of a box ends without a border that can be seen, and surfaces inside of the box keep their light.
6. The light of the sun and of lamps is not changed.
7. At least 16 boxes count in a frame. In a scene with more, those count that look largest from the camera, and none comes or goes with a step.

## Verification

Named with the tests when they are built. The values of criterion 2 were counted with 30,000 rays or more for each place, outside of the engine.
