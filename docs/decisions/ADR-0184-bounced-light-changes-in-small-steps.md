# ADR-0184: Bounced light changes in small steps, and old light leaves the probes

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1414 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-105](../requirements/rendering/REQ-RND-105.md), issues #1330 and #1322, tracker #1353 |
| Supersedes | In [ADR-0166](ADR-0166-scene-changes-staged-off-the-frame.md), decision 3: 15 rounds before the picture of a scene. In [ADR-0140](ADR-0140-the-picture-passes-from-the-old-probes-to-the-new-ones.md): that surfaces read what was measured |

## Context

The probes measure 1,024 places in each frame, in turn. What they know changes in jumps:

- In the first frames of a street at night, parts of the picture stepped by up to 13 of 255 for 172 times, also after the repair of glowing surfaces ([ADR-0181](ADR-0181-probes-look-at-glowing-surfaces.md)).
- A lamp that is switched changed the bounced light by up to 9 of 255 in one frame.
- In a closed room with grey walls, 12.6 of 255 were left for good when the only lamp went off (#1322). With white walls it was more.

Four causes were found, each with a test or a measurement of its own:

1. The picture reads what was just measured.
2. The probes read each other's average. That average holds old light, and they hand it on to each other.
3. When the light changed, the probes also measured their distances anew. A probe then saw a place in one frame and not in the next.
4. All probes turned their rays the same way in each round. Their errors were the same at the same time, and did not even out.

## What others write

- [Majercik et al. (2019)](https://jcgt.org/published/0008/02/01/) average with a fixed part of the old light, .85 to .98.
- [Majercik et al. (2021)](https://arxiv.org/abs/2009.10796) write that abrupt changes of the light lag visibly, most of all from bright to dark. They cut the part of the old light when a texel changes by more than 25 or 80 %, for all probes by scene events, and warn that it may cause instability.

Both work on the average that the probes read and the picture shows. We separate the two.

## Options considered

| Way | Result |
|---|---|
| **A slower average**: each measurement counts less, for all light | Steady, and light arrives after many seconds at every change, also where nobody would see a step. Old light stays longer still. Majercik et al. (2021) name this lag as the weakness of the method |
| **Smooth the finished picture over time** | It cannot tell bounced light from a lamp's own, a shadow or an object that moves, so it smears them |
| **A window that grows** after a change, in the average | The first repair. 9 % of the old light stayed for good, see below |
| **Quick rounds with a fixed part** after a change | Old light leaves. A wall rose 9 % above its light at rest from the noise; the limit is 3 |
| **A shown set that goes to the measured one in small steps, and rays that read the last measurement** | Chosen |

## Decision

### The picture goes towards the measured light in small steps

A shown set of probes lies between the measured ones and the picture. In each frame a compute pass moves its light towards the measured light, by no more than the largest step. The step is counted as the eye sees it: in a picture with a gamma of 2.2, after everything that multiplies light until then. That is the exposure of the camera and of the output, the automatic exposure of the frame before, and the contrast of the colour grading, up to 2.2. Half of it is used, because the tone curve makes steps in the dark up to twice as large. All colours arrive together. The tints, the saturation and the white balance of the grading are not counted.

**The pass goes on until everything has arrived.** Only the GPU knows how bright the light was that has to go. So after the last measurement the pass says whether any pixel is still on its way, and the frame reads the answer four frames later, always the same number, so that a scene rests in the same frame each time. The first form counted frames for light up to about 50 times white; brighter light would have stayed in the picture for good. Where no answer comes, a count for the brightest light that a probe can hold ends the pass.

**The shown light is kept in 32-bit floats**, three for each pixel. In the 16-bit floats of the picture, a small step is lost on a GPU that cuts and does not round ([ADR-0179](ADR-0179-the-lens-of-the-camera.md)).

**Above half of white the step grows with the light.** With one step for all light, a wall that was far brighter than white fell for seconds before the picture showed any change: it stayed white, and then dropped alone in a dark room. Light above white may not fall to white at once either. A dark surface shows it: light of 5 times white, on a wall that gives back 10 %, is a middle grey. A surface that gives back a part of the light shows only that part of a step, and the light is below white on it only when the part is small. So above half of white the step is as many times larger as the light is, and no surface shows more than the largest step. For the six tone curves of the engine and surfaces that give back 2 to 100 %, the most is .96 of it. The wall takes 4.2 s until the last part of it is under 1 of 255, where it took 6.0 s; the largest step is 1.6.

How much a probe counts also changes in steps, over 30 frames.

**A probe that comes into use** starts from the shown light of the up to 26 probes around it that see it. One behind a wall is not asked: a closed room would start with the light of the sky outside.

**While the picture passes from older probes** (ADR-0140), it starts from what was shown, not from what was measured. When a scene or a volume of probes changes, each probe looks for its place anew, and is of no use while it is in a wall. Until then it is shown where it was, with the distances from there. Without these two, a volume that appeared while a lamp went dark made a step of 50 of 255; now the largest is 1.3. A probe that an object covers falls out of use over 30 frames, and is read with the distances that it had: with those from its place in the object, a wall stepped by 7.6.

A probe of a new volume starts from the light that the grid shows at its place. When the grid itself is another than before, its probes start from the light that the old one showed there.

### The largest step is a setting of the scene

`SceneBouncedLight::largest_step`, 2 of 255 by default. **Smaller steps are seen less, and the light arrives later.** Up to 60 frames a second, a frame takes a whole step. Above, the step follows the time. So light takes as long at 120 frames a second as at 60, twice as long at 30 and three times as long at 20. No frame takes more than a step, however long it was. While a game is paused, each frame takes a whole step. In slow motion, light arrives as slowly as everything else. Steps above 0 and below 0.1 count as 0.1.

Seconds until the light of a lamp that is switched has arrived, in a room with grey walls (albedo .5) and one with white walls (.8), 90 % of the way:

| | 20 a second | 30 | 60 | 120 | at once, 60 |
|---|---|---|---|---|---|
| Grey, on | 5.2 | 3.4 | 1.7 | 1.7 | 0.6 |
| Grey, off | 3.6 | 2.4 | 1.2 | 1.2 | 0.7 |
| White, on | 6.1 | 4.0 | 2.0 | 2.0 | 1.0 |
| White, off | 5.1 | 3.4 | 1.7 | 1.6 | 1.5 |

### The rays read the last measurement, the picture reads the average

**The first repair was a window that grows.** After a change, a probe kept only the later half of what it had measured, for 70 rounds. A simpler form before it, 40 quick rounds with a fixed part, made the noise so high that a wall rose 9 % above its light at rest; the limit is 3. With the growing window the noise was low again, but the probes still read each other's average:

| | Old light left, walls of .8 | Shown, of 255 |
|---|---|---|
| Average since the change (before) | 30 % | |
| Growing window | 9 % | 44, for good |
| **Rays read the last measurement** | less than 0.1 % | 0 |

9 % sounds small. In a dark room it is a grey glow that never leaves. So the first repair fell.

**Now the rays take what the others measured last.** Old light then loses the part that the walls swallow in every round. The picture reads the average of the measurements, which keeps the noise low. In the white room every part of the picture is at 1 of 255 or less after 240 frames, 4 seconds at 60 frames a second, and at 0 after 360.

The last measurement is a layer of its own in the picture of the probes, 2.1 MB for each 4,096 probes. With the shown light, 3.1 MB, the change takes 5.2 MB.

**The weights.** A new measurement counts 4 / (n + 8) after n others, and after a change of the light a probe goes on as if it had 4.

**The average until the light arrived gives way to the average since.** An average keeps a hundred thousandth of the old light. After light that was a thousand times brighter than white, that was 23 of 255. So once the measurements have arrived, after 36 % of the rounds, the average is kept apart. In the first half of the rounds that are left, each measurement takes an equal part of it away and puts itself in its place. After that the picture holds the mean of the later measurements only. With all of the rounds, a wall far brighter than white was dark after 357 frames; with half it is after 281.

The first form began the average again from one measurement, where it was more than twice or less than half of it. That cannot tell old light from noise. In the grey room, a narrow spot lamp on a small patch of the floor that the camera does not see, from 200 frames after it goes on (#1427):

| | Farthest part from its light at rest, of 255 | Largest step | With `largest_step` 0 |
|---|---|---|---|
| Begins again from one measurement | 50 | 1.4 | 77 |
| Nothing is forgotten | 15 | 1.3 | 8 |
| **Gives way evenly** | 14 | 1.2 | 2.9 |

The noise at rest is lower too: .105 of that of one measurement. The kept average takes no memory: it is packed into a number of each pixel that was free.

**How often the probes are measured** depends on the walls. It is 140 times, where it was 100, and up to 400 in a scene with white surfaces: 20 / (1 − the part that the whitest hundredth of the area gives back). What is left of the light of a lamp that went off, by a model of the loop, and the brightest part of the picture then:

| Walls give back | Measured | Left | Of 255 |
|---|---|---|---|
| 80 % | 140 times | less than a millionth | 0 |
| 90 % | 200 | .004 % | 0 |
| 95 % | 400 | .005 % | 0 |

A scene with 4,096 probes is measured in four frames. If one hundredth of its area gives back 95 % or more in any colour, 400 times take 1,600 frames after each change of the light: 27 seconds at 60 frames a second, in which the editor goes on drawing.

### A probe knows its scene and its light by numbers

A probe keeps 15 bits for the scene of the rays and 5 for the light, and compares them with those of the frame for equality. Before, one count held both and was compared by size. After 524,288 changes of the light, two and a half hours with a torch that flickers, every probe would have begun anew in each frame.

### A lamp that is switched changes the light, not the scene

The body of a lamp counts only while the lamp is dark (ADR-0181). Switching it changes a small table of the glowing triangles. The scene of the rays, and the tree over its glowing triangles, are built on another thread, and only when objects change. A sign that blinks makes no jump.

### Distances are kept when the light changes

A probe counts apart how often it measured its distances. Only a change of the still objects, or a move of the probe, starts them anew.

### Each probe has turns of its own

The turn of the rays depends on the round and on the probe. Where a new volume of probes was added during a change, the largest rise of a wall above its light at rest went from 3.3 to 1.5 %.

### A scene is shown when its light was measured 40 times

`SceneBouncedLight::rounds_before_picture` sets the number. The limit of 2 seconds stays. The street, 1920 × 1080, all shaders and textures ready, on an RTX 2080 SUPER:

| Rounds | Held frames | Wait | First picture against the one at rest, parts of 24 pixels, of 255: mean | 99 of 100 parts below | Worst |
|---|---|---|---|---|---|
| 6 | 2 | 60 ms | .37 | 2.0 | 5.9 |
| 15 | 3 | 92 ms | .30 | 1.7 | 4.9 |
| 25 | 5 | 160 ms | .26 | 1.3 | 4.0 |
| **40** | 8 | 260 ms | .19 | 1.1 | 3.0 |

**The wait is spread over frames.** Each held frame takes about 33 ms: 15 ms on the CPU and 18 ms on the GPU. No single frame takes the whole wait. In that time:

- The player sees the last picture of the old scene, or an empty one when the game starts. Menus are drawn over it and answer.
- The time of the scene stands still. `FixedStep` does not run, and `Update` runs with a time of zero.
- The new scene gets no input, and its sounds wait.

In the first scene of a program, the first held frame took 2.1 s in this measurement, because it makes the shaders and the textures.

## Consequences

**The street of the stability tool**, 1920 × 1080. A jump is a step of a part that its neighbours in time do not have; the largest step and the flicker of the parts are in steps of 255. Before is the first form of ADR-0181 alone, which looked at glowing surfaces and had none of the steps of this record:

| Walk | Jumps | Largest step | Flicker |
|---|---|---|---|
| Camera stands still | 66 → 0 | 12.3 → 0.5 | .046 → .003 |
| First frames | 172 → 0 | 13.0 → 0.8 | .084 → .005 |
| Change of the scene | 173 → 0 | 12.4 → 0.8 | .085 → .006 |
| Camera is set elsewhere | 71 → 5 | 10.9 → 5.0 | .023 → .005 |
| Camera turns | 176 → 12 | 201.9 → 45.0 | .101 → .030 |
| Camera walks | 349 → 52 | 184.3 → 235.2 | .149 → .096 |
| First frames without the wait | 456 → 26 | 158.8 → 66.3 | .370 → .071 |

What is left while the camera turns and walks is mostly at the upper edge of the picture, where the glow of a lamp goes out when the lamp leaves it (#1362). How large that step is depends on the place in the round of 16 samples of the temporal smoothing at which the walk begins. From eight places the turn gave 29.5 to 59.0, mean 38.7, and the same eight steps with bounced light switched off. So one run of a walk that begins when the light rests is no measure of a change. When the camera is set elsewhere, places outside the old grid have no probe in the first frame: that frame keeps a step (#1399). The last row shows the small steps without the wait: they alone do not make the first frames steady.

**Time** of the whole node, measuring and the passes that move the shown light, 2560 × 1440, RTX 2080 SUPER, median, all probes measuring, with the looking at glowing surfaces of ADR-0181:

| Glowing bodies | `develop` | Now |
|---|---|---|
| 0 | .451 ms | .393 ms |
| 1 | .456 ms | .412 ms |
| 100 | .512 ms | .476 ms |
| 1,000 | .647 ms | .647 ms |

The passes that move the shown light take .05 ms of it with 4,096 probes. They run in each frame while light changes and until it has arrived. The new work is paid by another repair: each pixel of a probe computed the directions of all its rays again. Now they are computed once for each probe, which saves .14 ms.

**The editor draws longer after a change**: a new scene for 595 pictures, where it was at most 430. Then it rests.

**The same on an Apple M5,** 2560 × 1440, release build: whole frames by the clock, the frame time while all probes measure, minus the frame time when they rest, in the same run. So this is all that a frame does more while they measure. "Before" is the state before #1414. Each row is the mean of three runs:

| Glowing bodies | Before | Now |
|---|---|---|
| 0 | 1.29 ms | 1.01 ms |
| 1 | 0.95 ms | 1.07 ms |
| 100 | 1.38 ms | 1.20 ms |
| 1,000 | 1.44 ms | 1.60 ms |
| All 12 runs, with the standard error | 1.27 ± 0.12 ms | 1.22 ± 0.11 ms |

Single runs lie between 0.5 and 2.2 ms. A difference of less than about 0.3 ms would not be seen, and none is, nor one between the numbers of bodies.

**The street with brighter bulbs,** Apple M5, 1920 × 1080, in steps of 255. The street of the tool has bulbs of 8,000 cd/m². The camera turns by 5 degrees a second for 180 frames, from eight starting points, as the mean with the lowest and the highest:

| Bulbs, cd/m² | 8,000 | 45,300 | 140,000 | 240,000 |
|---|---|---|---|---|
| Camera still: jumps | 0 | 0 | 0 | 0 |
| Camera still: largest step of a part | .5 | .5 | .5 | .5 |
| Camera still: flicker of the parts | .003 | .004 | .004 | .004 |
| A start: jumps | 0 | 0 | 0 | 0 |
| A start: largest step | .6 | .6 | .6 | .6 |
| A start: flicker of the parts | .005 | .005 | .005 | .005 |
| A turn: jumps | 12 (10 to 15) | 14 (11 to 19) | 16 (10 to 19) | 16 (12 to 22) |
| A turn: largest step | 39 (30 to 59) | 41 (32 to 62) | 41 (32 to 62) | 42 (32 to 63) |
| A turn: flicker of the parts | .029 | .039 | .044 | .046 |
| A turn: parts that flicker by more than .5 | 28 | 39 (38 to 40) | 47 (46 to 48) | 46 (45 to 47) |

## Limits

- **A place that only one probe sees** still changes at once when that probe comes into use without a wait: there is no light around it to start from.
- **The camera set far away**, and how long a change of the scene may be held, are not settings yet (#1399).
- The glow of a lamp still goes out when the lamp leaves the picture (#1362).
- **`Scenes::change_to` and `Scenes::load` do not wait** for the light, and neither does the Viewport of the editor. Their first pictures may step as those of the row "without the wait" (#1420). `change_to_in_background` and the first scene of a program wait.
- **A scene without the setting** has the one of the program, or the default, as with all settings of scenes (#1421). So a level waits 40 rounds, whatever the title before it asked.
- **Walls that give back more than 95 %** of the light keep some of it when a lamp goes off: at 97 %, about .07 % of it. Only the freshest snow is as white.
- **A lamp that flickers in every frame** shows it. In the street, one far lamp that changed between 500 and 1,100 cd from frame to frame made no jump. The flicker of the parts was .041 of 255, and .016 from its direct light alone.
- **A contrast above 2.2** makes steps larger where light also falls straight on the same surface: 4.3 of 255 at a contrast of 4 (#1426). The slider of the editor ends at 1.5.
- **The temporal smoothing** can catch up in one frame with light that changes. A step of 1.2 was 2.8 in the smoothed picture (#1424).
- **The timer of a pass is no measure on an Apple M5,** because passes overlap there. The time of the node alone is not known on it.
- **While the camera turns, brighter bulbs make the street less calm** ("The street with brighter bulbs"). The cause was not looked for: it can be the bounced light, the glow or the smoothing.
- Light that falls straight from a lamp changes at once. It is not bounced light.

## New public items

`vibe-renderer`: `gi::SceneBouncedLight`, and `PassResources::even_light` with `pass::EvenLight`, which hand the setting, the grading and the automatic exposure to the pass. `vibe-engine`: `HeadlessRenderer::probe_rounds`, `measure_light`, which waits as a game does but without the limit of 2 seconds, and `set_frame_seconds`, for tests and tools. `SCENE_SETTINGS` has a sixth name.
