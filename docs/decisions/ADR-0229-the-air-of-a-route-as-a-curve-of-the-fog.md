# ADR-0229: The air of an outdoor route: a curve of the fog by distance, and more air in the look of a surface

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-159](../requirements/rendering/REQ-RND-159.md), [REQ-RND-160](../requirements/rendering/REQ-RND-160.md), issue #1681 |
| Rests on | [ADR-0129](ADR-0129-fog-lit-by-the-sun-and-the-sky.md), [ADR-0218](ADR-0218-looks-of-surfaces.md) |

## Context

The design of an outdoor route gives its air as measurements: what is added to a black thing and what comes through of a grey one, for red, green and blue, at 17 distances up to 900 m, once looking towards a low sun and once away from it; and for a backing of trees a short way off, how much more air it has to show so that it stands for wood much deeper. The engine could not draw that. Its fog had one density for all colours and three fixed curves, and no object could say more than its distance. The route was built with painted and self-lit backings instead, which hold for one sun and failed on a hill behind a weir.

Measured against those sheets (issue #1681): the curve by distance is the gap, the colours the smaller part of it; one lobe of lit fog cannot make the two colours; and the air of the sky model, where a scene has it, is of the size of the whole curve for open air.

Every level of hardware has to show the same scene (#1585), the lowest a phone of some years ago. The shader of surfaces binds all 16 pictures that every device gives a pass, and the four pictures of the G-buffer are full (ADR-0218).

## Options considered

For the curve:

1. **A fourth fixed curve**, with more numbers (two densities and a bend). It fits one route and not the next, and still has one colour.
2. **A density for each colour** in the exponential modes. Measured: it leaves 0.10 to 0.14 of error at 312 m where 0.02 is allowed.
3. **A picture of one row that holds the curve.** Any shape. It needs a place among the pictures of the shader of surfaces, and there is none.
4. **Knots in the block of numbers of the fog**: the optical depth for each colour at up to 24 distances, straight between them. Any shape that a route measures, no picture, no pass.

For the two colours:

- a. **Lit fog with one lobe**, as it is. Measured: towards the sun all three colours rise together or not at all.
- b. **The light of the sky in the direction of the ray** in place of its mean. Right for a sky that the engine draws; it makes the colours depend on the sky and cannot meet numbers that a design gives.
- c. **Two colours and two angles as numbers**, blended by the angle of the ray to the sun.

For the air of one object:

- i. **A number for each object in the G-buffer.** There is no place for it.
- ii. **A volume of fog around the object** (the media of a place that issue #1681 names later). It also lies on what is seen through the holes of a backing.
- iii. **The object drawn after the others, lit as it is drawn.** Two ways to light a solid thing in one frame, as ADR-0218 refused for looks.
- iv. **A row of the table of looks.** The row of a pixel already reaches the pass that lights all pixels, in four bits above the occlusion of the material, and a material names its look in a scene file.

## Decision

Option 4 with c, and iv.

**The curve.** The fog gets the mode `Curve`. Its settings carry the knots: a distance in metres and the optical depth for red, green and blue, with a second depth for the ray that looks away from the sun. The depth is 0 at the camera, straight between the knots, and goes on with the last slope beyond the last, so one knot is fog of one density for each colour. The other numbers of the fog (density, height falloff, clear distance) play no part in this mode: a curve says all of it, and a curve bent by a second rule would meet no measurement.

**Two colours.** The colour of the fog is its colour towards the sun; the curve can carry a second one for away from it, with the two angles between which the results are blended by a smooth step of the cosine. Each end is computed whole (what comes through and what is added) and the two results are blended, as the sheets of the design define it. Without a sun there is one direction.

**What comes through is a number for each colour** in every shader that applies the fog. The three older modes fill it with one number, by the same arithmetic as before.

**The sky.** A setting of the fog says whether the sky is seen through it. By default it is (REQ-RND-078). A route whose air has the colours of its low sky leaves the sky alone; so do the glow of the sun and the sky that level water mirrors.

**More air for a surface.** A look gets the optical depth of the air that its surfaces stand for, towards the sun and away from it, and a switch that leaves its surfaces lit as without a look. The shader of surfaces adds that depth to the depth of the pixel's distance before the fog is applied: one fog, counted once, with the same light. In the older modes it multiplies what comes through. Without fog it does nothing. The small picture of what glows beside the picture (ADR-0187) reads the same table, so that a lamp whose look stands for air glows no more beside the picture than in it; in a scene without looks it reads a table of zeros of 2,048 bytes, made when the first body is drawn there.

## Levels

| Part | Lowest | Middle | High |
|---|---|---|---|
| Curve by distance, each colour | as the scene gives it | the same | the same |
| Two colours by direction | the same | the same | the same |
| More air for a surface | the same | the same | the same |

Nothing is left out at a lower level, because nothing costs a picture or a pass: the curve is found twice for a place, at the beginning of the way and at the place, each time with a search of at most 22 steps (a read of a knot and a comparison of its distance), two or four reads more and one or two exponentials of three numbers. On a way from the camera the first search ends at its first step: at most 23 comparisons. On a way that begins later, as behind level water, at most 44. With a second colour it is four exponentials in both cases. The numbers are counted in the shader (REQ-RND-159, notes). Measured on an RTX 2080 SUPER with a trial of 17 knots and two colours on the grey model of the route (issue #1681): no difference to a frame without fog at 1920 × 1080 at three settings, about 0.06 ms at 2560 × 1440 in the lowest. **A phone was not measured.** If a device shows a cost, the level is fewer knots, which is data of the scene: with 10 of the 17 knots of the route the error stays inside what its design allows (REQ-RND-159, notes).

The block of the fog grows from 96 to 896 bytes. It is written when its contents change: the counts of the benchmark show 800 bytes more in the first frame of a scene and no more in the frames after it. The table of looks grows from 1,536 to 2,048 bytes.

## Consequences

- A scene can hold 15 named looks, and a look with air is one of them. Objects that stand for different amounts of air need a look each. A row costs nothing when it is drawn: objects of different looks are different materials and so different draws already, and the table is one block. What it costs is the count: a route with eight backings of different depth and a cartoon look for its things has six names left. If that binds, the number of rows is the thing to raise, in the four bits of ADR-0218.
- A look that only carries air switches the scene to the shaders with looks while the fog reads that air, and not without fog. Their surfaces without bands are lit as before (REQ-RND-144). The frame of the switch waits for its shader; the notes of [REQ-RND-160](../requirements/rendering/REQ-RND-160.md) say how long, and how a game avoids it.
- Sprites, text in the world and level water have no look and so no air of their own. They lie in the fog of their distance.
- Light in the air (REQ-RND-094) reads exponential fog only and adds nothing to the fog of a curve. Shadows of the sun in this air, and media that belong to a place, are the next steps of issue #1681.
- The fog of a curve under the built-in sky with the air of the sky model is two airs over each other. The engine says so once in the log; it does not switch either off, because which of them the scene means is the scene's to say.
- The settings of the fog are no longer copied bit by bit (`Copy`): they hold the knots. Code that copied them clones them.
- The numbers of a design that are measured on displayed pictures have to be fitted through the tone mapping of the scene; the engine applies the fog before it.
