# ADR-0231: Level water is lit once, by its own pass, before the reflections on the screen

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-093](../requirements/rendering/REQ-RND-093.md), [REQ-RND-163](../requirements/rendering/REQ-RND-163.md), [REQ-RND-164](../requirements/rendering/REQ-RND-164.md), issues #1711 and #1736 |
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
- **The water has a list of its own** beside the opaque and the masked things. In it are exactly the meshes that the pass draws: flat, opaque, in the picture, seen from above and at one height. The height is that of the first flat piece of the entity, seen or not: chosen from what the camera sees, a second height became the water when the first one left the picture. Everything else of the marked entity stays an ordinary surface in the main view: a side wall, a second height, also where it is a piece of the same mesh, and all of it when the camera is below the water. The views for debugging show the water as an ordinary surface. The mirrored view of the water leaves out the whole entity, as it did before.
- **With deferred lighting its pixels are marked in the G-buffer** by a number in the place of the occlusion and the look that no material can give, whatever its glow is, and the lighting leaves them out. With forward lighting the solid pass does not draw them.
- **Its pixels send no rays on the screen.** They have the roughness of a matt surface in the G-buffer, and no clear coat: the mirrored picture is their reflection. Where a frame has reflections on the screen, the pass of the water also draws a mark for each of its pixels into a small picture (`R8Unorm`). The search sends no ray from a marked pixel and the resolve leaves it as it is, whatever limit of the roughness a game sets.
- Nothing is decided for the whole frame because there is water in the scene: water that something hides has no pixel and no mark, and the picture is the one without it, bit for bit. The first two cures moved the limit of the rays, for all frames and then for frames with water in the view, and both took reflections from dry floors.
- **Where the mirrored picture ends, the water is an ordinary surface.** No other pass has lit it there, so the same shader lights it with the sky and the reflection probes.

## Where the water stands against things that are not solid

| Thing | Order | Test |
|---|---|---|
| Glass and other blended surfaces | After the water. They are blended over it | `req_rnd_093_what_stands_before_the_water_takes_as_much_light_as_before_a_wall` |
| Sprites, and with them particles and smoke | After the water, in the same pass | The same |
| Fog by distance | The water puts it on itself: from the mirrored thing to the water, and from the water to the eye | `req_rnd_093_reflected_object_receives_each_fog_segment_once`, `req_rnd_093_far_water_and_ground_meet_in_the_same_fog` |
| The air and the light in it | The water reads it at its own distance, as a wall does | `req_rnd_094_level_water_has_the_air_of_a_floor` |

The same holds for water with a bed, with the tests `req_rnd_163_glass_and_sprites_stand_before_the_water` and `req_rnd_163_the_water_has_the_fog_of_its_own_distance`.

## Water with a bed

`WaterDepth` lets the bed be seen through the water ([REQ-RND-163](../requirements/rendering/REQ-RND-163.md)). It is drawn **in the same place, before the reflections on the screen**.

The plan of issue #1711 had put it after them, so that the reflections of the bed are finished when the water covers it. Other surfaces would then have mirrored the bare bed and no water, and the cure for that would have been a kept picture of the frame before, with a frame of delay. Before the reflections, others mirror the water with the bed in it, and nothing has to be kept. This has one price, and it is the right one: a shiny thing **under** the water must not search a reflection, because what it finds would be laid on top of the water. The pass of the water writes the roughness of a matt surface into the G-buffer for its pixels, in a frame that has these reflections.

- **The sheet counts as a thing that is seen through.** So it is in no depth, no shadow map, no reflection probe and no ray, and the bed gets its light. Everything else of the same entity stays solid, also a second height in the same mesh. This is decided where the table of objects is made, once for the whole mesh and piece by piece, and nothing that draws had to learn a new kind. When a turn of the entity makes other pieces level, the table is made again.
- **It is lit as glass is**: with the shadow maps, and without the occlusion that is measured on the picture. Rays and occlusion belong to the depth, and there that is the bed.
- **How the bed is seen is a choice** (`water_bed`), apart from what the water mirrors, since a game can want the mirror on weak hardware too.
  - `Blended` covers the bed by one number. A blended pixel has one factor for what is behind it. The water's own light comes in by colour.
  - `FromPicture` copies the lit picture before the water is drawn and writes the finished pixel. So each colour has its own loss, the ripples can move the bed, and the depth of the pass, which it only reads, says how deep each thing stands. The depth needs no copy. The copy that the reflections on the screen read cannot serve: it is made after the water, because they mirror the water.
- **The fog is that of the water's distance**, on the share of the pixel that the water covers. The bed has its own in the picture already.
- **The mirrored view is a choice** (`water_reflection`), and of the levels only Ultra has it. The others mirror the sky and the reflection probes.
  - It draws the scene again. In a wooded valley with a pond of 110 × 75 m, on an RTX 2080 SUPER, its pass took the card 0.97 ms and the processor 0.68 ms to record, at 1920 × 1080 and the level Medium, with 290 to 415 draws and about 300,000 triangles more. The lists of what it draws, which are made before the pass, are not in these times. This is a floor: terrain is not drawn in it yet (issue #1620). A small scene of 320 cubes, where the view costs about 0.15 ms on an Apple M5, says nothing about a valley.
  - It is drawn in full when the water is in the view and something hides it.
  - High is open to it again when the view has rules of its own for what it draws (a distance, coarser models, no small things) and these bring it near 1 ms there, with the ground in it.
  - A search of the picture along the mirrored ray was tried and is not built: 16 steps cost 0.96 ms at 1440p on an Apple M5, for a mirror without anything that is outside of the picture.

The map is a picture with 8 bits a channel and no format of its own. It is a new kind of texture, `Numbers`, which no setting can compress in blocks. A height field of floats was the other way: four times the memory for steps that nobody sees in deep water.

## Water in a wind

`WaterWind` gives the water the waves of a wind ([REQ-RND-164](../requirements/rendering/REQ-RND-164.md)). The three waves that `LevelWater` has without it stay as they are.

- **The waves are a sum in the shader**, 4 to 16 of them, and no picture that repeats. The processor gives each its length, its direction and its phase at the time of the world, counted from the camera, so that a far place of the world has no coarser waves. The lengths go down in even steps of their logarithm from the longest that the wind and the open water allow, and each step has the same share of the slope. Their crests come in groups, which take no slope away and add none.
- **The wind says how steep they are, and the water how long.** The mean square slope is that of Cox and Munk. The longest wave is that of Hasselmann and others for a wind that has gone over so much water. A pond of 100 m has waves of less than half a metre, so waves of 4 m, which the issue asked for at first, are not on it.
- **What a pixel cannot show goes into the roughness.** Each wave is kept by `exp(-h² / 4)`, where `h` is how many radians of it the pixel holds. The part that is lost is added to the variance of the slopes, with that of the waves that are too short to be drawn.
- **The mirrored picture is read along the tilt to the eye.** At a flat angle the ripples stretch a thing far down and hardly aside. So a pixel looks 6 to 16 times, with the normal tilted to the eye and away from it, each time as far as the thing there is away. How much is mirrored is the closed form of Bruneton and others (2010). On water whose waves lie level it is within 0.04 of the sum over all tilts, for slopes from 0.04 to 0.2 and from 1 to 60 degrees. On the side of a steep wave it is farther off: 0.37 for 0.42, for a wave as steep as 0.6 that is seen from 38 degrees.
- **The glare of the sun is a formula and not in the mirrored picture.** The disc is so small that single looks find it or miss it, and the water sparkles. So the mirrored sky has no disc for water in a wind, and the sun and the lamps are added as on any other surface of that roughness.
- **The steepest slope is held** at three standard deviations, so that the cut of the mirrored view (ADR-0173) has a limit to go by. Both sides read the same two numbers.
- **Not built:** looks that are shifted from pixel to pixel in squares of 2 × 2. With four looks the squares can be seen, and they flicker.

Cost on an Apple M5 at 2560 × 1440, release build, the pond of 110 × 75 m from 1.2 m above its bank, where the water has a quarter of the picture. Medians of 200 whole frames, the middle one of five rounds in turns, 30 December 2026, on a quiet machine:

| | Sky and probes | Mirrored view |
|---|---|---|
| Without a wind | 2.03 ms | 2.29 ms |
| 4 waves, 6 looks | 2.23 | 2.80 |
| 8 waves, 8 looks | 2.32 | 2.99 |
| 12 waves, 10 looks | 2.41 | 3.20 |
| 16 waves, 16 looks | 2.50 | 3.70 |

So 12 waves take 0.38 ms, and 0.91 with the mirrored view. A wave takes 0.023 ms, and the looks into the mirrored picture take the rest.

**The aim for the time.** The first one was 0.1 ms for 12 waves in this very picture. It was a guess from before the first measurement, it is missed, and it was wrong: at 0.023 ms a wave, it leaves room for four waves and for no look into the mirrored picture. The aim now is a fiftieth of a frame at 60 pictures a second: **0.3 ms for the wind at High, with the mirrored view, at 1920 × 1080 on an RTX 2080 SUPER, at the pond of a real place.** It was set before anything was measured there. If it is missed, what gives way is fewer looks or fewer waves on High, not the aim a second time. A cheaper way to draw a wave has not been tried. The fold into the roughness takes less than 0.01 ms.

## Consequences

- A shiny surface beside the water mirrors the finished water.
- Pictures change where a surface with reflections on the screen has water in its view.
- A pass that reads the occlusion of the G-buffer must know the mark, besides the one for thin surfaces (ADR-0225). Today the deferred lighting is the only one.
- A pass that reads the roughness of the G-buffer finds a matt surface at the water.
- A pass of a game at `AfterSolid` now gets a picture with the water in it.
- A camera below the surface sees an ordinary surface from below, if the material has two sides. A look under water is not part of this.

## Cost

Measured on 29 December 2026 at `750d3e1e`, before the cures of the review, on an Apple M5 at 2560 × 1440, release build, the harbour of `measure_req_rnd_093_harbour`, 400 frames in each of six rounds in turns, without pauses. Medians of whole frames:

| | Time |
|---|---|
| Water lit twice, as after issue #1374 | 2.90 ms |
| Water lit once | 2.04 ms |
| The same surface as ordinary ground, without a mirror | 2.05 ms |

Measured again on 30 December at `8cbf1932`: 2.89 ms lit twice, 2.03 ms lit once. The scene without a mirror went from 2.02 to 2.04 ms with this decision.

The gain is 0.86 ms in every round (0.85 to 0.87). The times of the passes on the GPU say where it comes from: the light of the solid surfaces takes 0.25 ms in place of 1.00, the pass of the water 0.76 in place of 0.83, and the G-buffer 0.21 in place of 0.25. The first light had the highlights and the mirrored sky in it, so it cost more than the light of the matt base colour alone.

With the reflections on the screen at `High`, the rays that the hidden ground sent out go away too: that pass takes 1.13 ms in place of 5.64 in this scene, where the water fills the lower half of the picture. This is the time of the pass alone, of a build with debug information, from two runs of each.

## Evidence

`crates/vibe-renderer/src/water/`, `crates/vibe-renderer/src/objects/lists.rs`, `crates/vibe-engine/tests/render_features/level_water_order.rs`, `level_water_marks.rs`, `level_water_hidden.rs`, `level_water_wind.rs`.
