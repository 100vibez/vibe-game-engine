# ADR-0231: Level water is lit once, by its own pass, before the reflections on the screen

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-093](../requirements/rendering/REQ-RND-093.md), issue #1711 |
| Rests on | [ADR-0173](ADR-0173-level-water-mirror.md), [ADR-0223](ADR-0223-a-clear-coat-over-a-material.md) |

## Context

Since issue #1374 the scene lights the base colour of level water. The water was drawn twice for that: with the solid surfaces, which lit it as ordinary ground, and again by its own pass, which lit it a second time and laid the mirrored picture over it. The first light was thrown away.

The pass of the water also came after the reflections on the screen. These take the picture that is there. So a shiny wall beside the water mirrored the ground that was drawn under the water, and not the water.

## Options considered

1. **The water before the reflections, and marked in the G-buffer.** The solid surfaces leave its light out. Its depth and its normal stay, because the occlusion, the shadows of lamps from rays and the smoothing over time read them.
2. **The water after the reflections, and out of the solid surfaces.** Other surfaces then mirror unlit water, which is black.
3. **The water out of the depth as well, drawn as a transparent thing.** It then has no occlusion and no motion of its own, and every pass that reads the depth sees the ground below it.

## Decision

- **The pass of level water comes directly after the light of the solid surfaces** (option 1), before the passes of a game that ask for `AfterSolid`, the reflections on the screen and everything that is blended.
- **The water has a list of its own** beside the opaque and the masked things. In it are exactly the meshes that the pass draws: flat, opaque, in the picture, seen from above and at one height. Everything else of the marked entity stays an ordinary surface: a side wall, a second height, and all of it when the camera is below the water. The views for debugging show the water as an ordinary surface.
- **With deferred lighting its pixels are marked in the G-buffer** by a glow less than zero, which no other surface has, and the lighting leaves them out. With forward lighting the solid pass does not draw them.
- **Its pixels send no rays on the screen.** They have the roughness of a matt surface in the G-buffer, and no clear coat: the mirrored picture is their reflection.
- **Where the mirrored picture ends, the water is an ordinary surface.** No other pass has lit it there, so the same shader lights it with the sky and the reflection probes.

## Where the water stands against things that are not solid

| Thing | Order | Test |
|---|---|---|
| Glass and other blended surfaces | After the water. They are blended over it | `req_rnd_093_what_stands_before_the_water_takes_as_much_light_as_before_a_wall` |
| Sprites, and with them particles and smoke | After the water, in the same pass | The same |
| Fog by distance | The water puts it on itself: from the mirrored thing to the water, and from the water to the eye | `req_rnd_093_reflected_object_receives_each_fog_segment_once`, `req_rnd_093_far_water_and_ground_meet_in_the_same_fog` |
| The air and the light in it | The water reads it at its own distance, as a wall does | `req_rnd_094_level_water_has_the_air_of_a_floor` |

## Consequences

- A shiny surface beside the water mirrors the finished water.
- Pictures change where a surface with reflections on the screen has water in its view.
- A pass that reads the glow of the G-buffer must know the mark, besides the one for thin surfaces (ADR-0225). Today the deferred lighting is the only one.
- A pass that reads the roughness of the G-buffer finds a matt surface at the water.
- A pass of a game at `AfterSolid` now gets a picture with the water in it.
- A camera below the surface sees an ordinary surface from below, if the material has two sides. A look under water is not part of this.

## Evidence

`crates/vibe-renderer/src/water/`, `crates/vibe-renderer/src/objects/lists.rs`, `crates/vibe-engine/tests/render_features/level_water_order.rs`. The cost is in the pull request of #1711.
