# ADR-0184: Bounced light changes in small steps, and old light leaves the probes

| Field | Value |
|---|---|
| Status | Proposed |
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

## Decision

### The picture goes towards the measured light in small steps

A shown set of probes lies between the measured ones and the picture. In each frame a compute pass moves its light towards the measured light, by no more than the largest step. The step is counted as the eye sees it: in a picture with a gamma of 2.2 at the exposure of the camera. Half of it is used, because the tone curve makes steps in the dark up to twice as large. All colours arrive together.

**Above half of white the step grows with the light.** With one step for all light, a wall that was far brighter than white fell for seconds before the picture showed any change: it stayed white, and then dropped alone in a dark room. Light above white may not fall to white at once either. A dark surface shows it: light of 5 times white, on a wall that gives back 10 %, is a middle grey. A surface that gives back a part of the light shows only that part of a step, and the light is below white on it only when the part is small. So above half of white the step is as many times larger as the light is, and no surface shows more than the largest step. For the six tone curves of the engine and surfaces that give back 2 to 100 %, the most is .96 of it. The wall now takes 4.2 s until the last part of it is under 1 of 255, where it took 6.0 s; the largest step is 1.6.

How much a probe counts also changes in steps, over 30 frames.

**A probe that comes into use** starts from the shown light of the up to 26 probes around it that see it. One behind a wall is not asked: a closed room would start with the light of the sky outside.

**While the picture passes from older probes** (ADR-0140), it starts from what was shown, not from what was measured. When a scene or a volume of probes changes, each probe looks for its place anew, and is of no use while it is in a wall. Until then it is shown where it was, with the distances from there. Without these two, a volume that appeared while a lamp went dark made a step of 50 of 255; now the largest is 1.2.

A probe of a new volume starts from the light that the grid shows at its place. When the grid itself is another than before, its probes start from the light that the old one showed there.

### The largest step is a setting of the scene

`SceneBouncedLight::largest_step`, 2 of 255 by default. **Smaller steps are seen less, and the light arrives later.** Up to 60 frames a second, a frame takes a whole step. Above, the step follows the time. So light takes as long at 120 frames a second as at 60, and twice as long at 30. No frame takes more than a step, however long it was.

Seconds until the light of a lamp that is switched has arrived, in a room with grey walls (albedo .5) and one with white walls (.8), 90 % of the way:

| | 30 a second | 60 | 120 | at once, 60 |
|---|---|---|---|---|
| Grey, on | 3.5 | 1.7 | 1.7 | 0.6 |
| Grey, off | 2.4 | 1.2 | 1.2 | 0.7 |
| White, on | 4.2 | 2.0 | 2.1 | 1.0 |
| White, off | 3.5 | 1.7 | 1.6 | 1.6 |

The times at 30 and at 120 were measured before the step grew with the light. At 60 that made the white room faster by .1 s, and the grey one not at all. With a lamp five times as bright in the white room, whose walls are then far above white: on 3.2 s, off 3.0 s, where it was 3.5 and 3.8.

### The rays read the last measurement, the picture reads the average

**The first repair was a window that grows.** After a change, a probe kept only the later half of what it had measured, for 70 rounds. A simpler form before it, 40 quick rounds with a fixed part, made the noise so high that a wall rose 9 % above its light at rest; the limit is 3. With the growing window the noise was low again, but the probes still read each other's average:

| | Old light left, walls of .8 | Shown, of 255 |
|---|---|---|
| Average since the change (before) | 30 % | |
| Growing window | 9 % | 44, for good |
| **Rays read the last measurement** | less than 0.1 % | 0 |

9 % sounds small. In a dark room it is a grey glow that never leaves. So the first repair fell.

**Now the rays take what the others measured last.** Old light then loses the part that the walls swallow in every round. The picture reads the average of the measurements, which keeps the noise low. The white room is under 1 of 255 after 180 frames, 3 seconds at 60 frames a second.

The last measurement is a layer of its own in the picture of the probes: 2 MB for each 4,096 probes.

**The weights.** A new measurement counts 4 / (n + 8) after n others, and after a change of the light a probe goes on as if it had 4.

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

**The street of the stability tool**, 1920 × 1080. A jump is a step of a part that its neighbours in time do not have; the largest step and the flicker of the parts are in steps of 255. Before is the state without this record and ADR-0181:

| Walk | Jumps | Largest step | Flicker |
|---|---|---|---|
| Camera stands still | 66 → 0 | 12.3 → 0.5 | .046 → .003 |
| First frames | 172 → 0 | 13.0 → 0.8 | .084 → .005 |
| Change of the scene | 173 → 0 | 12.4 → 0.8 | .085 → .006 |
| Camera is set elsewhere | 71 → 6 | 10.9 → 4.7 | .023 → .005 |
| Camera turns | 176 → 11 | 201.9 → 33.5 | .101 → .030 |
| Camera walks | 349 → 57 | 184.3 → 235.7 | .149 → .095 |
| First frames without the wait | 456 → 26 | 158.8 → 66.3 | .370 → .071 |

What is left while the camera turns and walks is mostly at the upper edge of the picture, where the glow of a lamp goes out when the lamp leaves it (#1362). When the camera is set elsewhere, places outside the old grid have no probe in the first frame: that frame keeps a step (#1399). The last row shows the small steps without the wait: they alone do not make the first frames steady.

**Time** of the pass that measures, 2560 × 1440, RTX 2080 SUPER, median, all probes measuring, with the looking at glowing surfaces of ADR-0181:

| Glowing bodies | Before | Now |
|---|---|---|
| 0 | .451 ms | .389 ms |
| 1 | .459 ms | .409 ms |
| 100 | .517 ms | .483 ms |
| 1,000 | .651 ms | .637 ms |

The new work takes .07 ms, .12 ms with 1,000 bodies. It is paid by another repair: each pixel of a probe computed the directions of all its rays again. Now they are computed once for each probe, which saves .14 ms.

**The editor draws longer after a change**: at most 613 frames, 10 seconds at 60 frames a second, where it was 430. Then it rests.

## Limits

- **A place that only one probe sees** still changes at once when that probe comes into use without a wait: there is no light around it to start from.
- **The camera set far away**, and how long a change of the scene may be held, are not settings yet (#1399).
- The glow of a lamp still goes out when the lamp leaves the picture (#1362).
- Light that falls straight from a lamp changes at once. It is not bounced light.
