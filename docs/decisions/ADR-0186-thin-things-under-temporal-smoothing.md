# ADR-0186: A still pixel remembers which sample places miss a thing

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-26 |
| Serves | [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criteria 9 to 11, issue #1398, tracker #1353 |
| Supersedes | In [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): the limit "fine bright edges in the picture itself still flicker" |

## Context

- Temporal smoothing keeps old light only within limits, which it takes from the nine pixels around. That removes the light of things that are gone.
- A thing thinner than a pixel is missed by the samples of some frames. In those frames nothing around the pixel looks like it, so the limits cut its light out of the history. In the next frames it comes back. The edge flickers, although nothing moves.
- **Measured:** the flicker repeats exactly with the places of the samples, of which there were 16. The picture changes in the same way 16 frames later, with a correlation of 0.96 to 1.00.
- In a still street at night, four parts of 24 × 24 pixels changed by more than 0.5 of 255 per frame on average, the worst by 0.90.
- The limits of the work: no part above 0.5 while nothing moves, no trail, and 0.1 ms at 2560 × 1440 for all repairs of steadiness together, on an RTX 2080 SUPER.

## What others write

- The survey of [Yang, Liu and Salvi (2020)](http://behindthepixels.io/assets/files/TemporalAA.pdf) describes the cause (6.1) and the conflict: a wider limit "avoids the flickering", but may show trails, and the two aims "are often contradicting goals" (6.3).
- [Salvi (2016)](https://developer.download.nvidia.com/gameworks/events/GDC2016/msalvi_temporal_supersampling.pdf) shows the same flicker with nothing moving, and names more samples or filtering before the samples are taken.

That the flicker has the period of the sample places, and can be told from a change by it, is our own measurement and method.

## Decision

**Sample places.** A round still has 16 places, and each round has every place once. **New is the order, which changes from round to round:**

- The two frames of a pair change places at random, and so do the two pairs of a quarter.
- Quarters change places with the ones beside them: in one round the two in the middle, in the next the first two, the last two or both.

A place comes back after 5 to 27 frames. Each quarter stays spread over the whole pixel, as before.

**The memory.** A still pixel has one mark for each place: was the history past its limits when this place was last sampled? The history stays although it is past the limits if all of this is true:

1. **This place has a mark.** It was the same the last time.
2. **The marks have been right for 15 frames.** A mark is wrong if the history is more than three times as far out as the limits without one, or closer to the middle than 0.4 of them with one. Then the count starts again.
3. **The difference is clear:** at least 15 % of the brighter of the two, the history or what is around the pixel now.
4. **At most 14 of the 16 places have a mark.** With more, the light itself changes.

In the first 7 frames after a cut, a history inside its limits says nothing about a place: it is still like the frame that cut it. Such a frame changes neither the marks nor the count.

Pixels that move are cut as before, and so are pixels whose smoothed light is above white. Bloom has the true brightness of such light (ADR-0182). A pixel with marks averages 12 frames instead of 32, so that changed light reaches it sooner.

**Where the memory is.** 20 bits: in the last 7 of the 23 bits behind the point of red and blue in the history, and in the last 6 of green. There is no new texture and no new pass.

- **What the colours lose.** 16 or 17 bits behind the point are left, and they are rounded, not cut off. The picture itself has 10. The history feeds itself, so cutting off would make a colour settle up to a whole step too dark.
- **Colours without light.** A GPU may take a number that has nothing but these bits for 0. A colour of 0 is therefore stored as 1e-30, and its memory stays too. In the picture it is 0 again.
- **Filtered reads.** A pixel in motion mixes the history from 12 pixels. The memory changes each of them by less than 1/65,536 of its light, and the mixture has no memory that could be read. That cannot reach a still pixel: it takes its memory from the one stored pixel at its own place, as whole bits. A pixel that moves stores an empty memory.
- **A new history** has an empty memory: the first frame, a pause, a new size, and what comes from outside the picture.

## Why it is so

**The order changes, because with a fixed one, place and time are the same.** The first form of this change remembered in which of the last 16 frames the history was past the limits. A light that repeats after 2, 4, 8 or 16 frames looks exactly like a thing that is missed, and almost stopped blinking. With 17 places, a prime number, that was left for periods of 16.5 to 17.5 frames: 3.4 to 3.6 blinks a second at 60 frames a second, 1.8 at 30 and 8.5 at 144. When the order changes, only what the samples miss stays at its places.

**Quarters change places, because pairs alone are not enough.** If only the frames inside a quarter change places, a light that is on for 4 of 8 or for 8 of 16 frames, in step with the round, still meets the same places. A line of one pixel then had up to 30 % of its light left in the dark.

**The marks have to be right for 15 frames and the difference has to be clear, because light can come and go slowly.** On a smooth wall it puts the history past its narrow limits at almost every place. A rule that holds wherever there is a mark holds this light for about ten frames, and then lets it go in one jump (#1424). There, the history trails by a few percent. What the samples miss differs by far more.

**A mark is wrong only if it is clearly wrong,** because the history of a thin thing goes up and down a little with the order. With narrower bounds, two parts of the still street never became calm.

**What else changed with the order.** Every picture with temporal smoothing has the same samples as before, in another order, and differs a little. Three tests rested on the fixed order:

- The first frame after a pause is compared with the first frame of a new renderer. The test now takes a pause after which both have the same place.
- The veil of thin snow (REQ-RND-100) hung before a wall full of bright bars, 1.5 pixels wide. The test compared a frame in which it moves with one 48 frames later. With a fixed order of 16, these two have the same place and the same places before them, so the still bars were equal to the last bit. Now they have not, and the bars differ by 0.7 % of their light, with and without the veil. The limit is 0.5 %. The test now compares with the same frame of a renderer in which the veil hangs still, and its limit stays.
- A text that moves (REQ-TEXT-006) has more light in one frame than at rest, by the place in the round at which the motion starts: at worst 10.8 % before this change on an Apple M5, an RTX 2080 SUPER and the software driver, and 10.4, 10.4 and 10.7 % after it. The test allowed 7 % and always started at a place below it. It now measures every start, and allows 12 %. The rule for thin things adds at most 0.5 %. The fault itself is #1464. What shows a trail, light behind the text and light missing in it, keeps its limits, and they hold at every start.

In that scene, two still frames always differed if they were not 16 frames apart: by up to 5.2 % of the light before, and up to 4.0 % now. The change from frame to frame is under Limits.

A lamp that is switched on can stay almost dark for up to two frames at some places, before this change and after it. That is #1416. The test of criterion 5 of REQ-RND-103 met a place where it does not happen, and now asks for the light from the third frame on.

## Options considered

The ways to change the order and the rule were first tried in a model of the pass: grey pixels with thin lines, 35 ways to blink from 16 starts, walls whose light rises and falls, and the real input of five parts of the street. What the model chose was then measured in the renderer.

| Way | Result |
|---|---|
| A fixed order of 16 or 17 places | Takes light that repeats with the round for a missed thing. 13 places do the same at 13, and a still picture is further from one with 16 samples |
| All four rules, but a fixed order of 16 places | The still street is a little better: largest step 0.76 and not 0.86, worst part 0.40 and not 0.41. On the street of #1424 there are twice as many steps above 2 of 255: 114 (99 to 128) and not 51, the largest 2.62 and not 2.46. In the model, light that repeats with the round is nearly lost: a line that is lit in every other frame keeps 3 of its 28 steps of contrast, and one that is lit for 8 of 16 frames 5 of 18. The changing order keeps all of them |
| One mark for each place in a changing order, and hold wherever there is one | Blinks well. On the street of #1424 as many large steps as with 17 places |
| The same, and what is missed must always differ to the same side | Good on the walls. But where half of the samples hit a thin thing, the history is in between, and past the limits to both sides although nothing changes. Two parts of the still street stayed at 0.85 and 0.78 |
| No bound for a clear difference | With tolerant marks the walls jump, with strict ones thin things flicker. No bounds in between were good at both |
| Marks right for 8 frames | A lamp that is dark for one frame in 16 loses an eighth of the difference. Calm after about 60 frames, and not 90 |
| A wholly random order | A place can stay away for 31 frames. The glow of small lamps changed by 0.55 of 255 between two frames, where REQ-RND-103 allows 0.5 |
| A wider limit for thin things | Trails. The survey above describes that conflict |
| More samples, or filtering before sampling | Shading costs a multiple, or the picture is softer |
| A texture of its own for the memory | Leaves the colours all their bits, for 4 bytes more in each pixel to read and write |
| **All four rules above** | Chosen |

This holds for the years ahead because it depends only on the samples having a set of places that is known. It needs no learned model, no data from the scene and no special hardware. More places need more bits.

## Consequences

Apple M5 at 1920 × 1080 where nothing else is said. "Fixed" is the first form of this change with 17 places in a fixed order.

**The still street:**

| | Before | Fixed | Now |
|---|---|---|---|
| Parts above 0.5 of 255 | 4 | 0 | 0 |
| The worst part | 0.90 | 0.23 | 0.41 |
| The worst hundredth of the parts | 0.159 | 0.077 | 0.103 |
| Largest step of a part | 2.99 | 0.57 | 0.86 |

The changing order gives a little back. A pixel with marks averages about 12 frames, and a place comes back after 5 to 27 of them and not always after 17. So the average has now more and now fewer frames that hit the thing, and goes up and down with it.

**Light that comes and goes** (#1424): a lamp that dims and brightens twice a second behind a wall, in the parts of the street that see only its bounced light. From eight starting points, on the state of #1414. Without any smoothing the largest step is 1.15:

| | Before | Fixed | Now |
|---|---|---|---|
| Largest step of a part | 2.78 (2.70 to 2.82) | 4.08 (3.56 to 4.57) | 2.46 (2.33 to 2.54) |
| Steps above 2 of 255 in 20 seconds | 162 (148 to 181) | 571 (515 to 669) | 51 (43 to 61) |
| Parts with such a step, of 2,932 | 8 (7 to 8) | 177 (159 to 201) | 5 (5 to 6) |

The same on an RTX 2080 SUPER with Vulkan. The parts that are quiet without the lamp are 2,935 there:

| | Before | Fixed | Now |
|---|---|---|---|
| Largest step of a part | 2.78 (2.71 to 2.83) | 4.07 (3.59 to 4.37) | 2.46 (2.33 to 2.54) |
| Steps above 2 of 255 in 20 seconds | 159 (146 to 178) | 569 (503 to 663) | 50 (44 to 59) |
| Parts with such a step | 7 to 8 | 145 to 195 | 5 |

**Light that blinks.** The pass alone, 26 patterns from eight starting points each. The part of the light that is left in the dark frames, and the part that a wide area shows in the lit ones. Before, it was 0 and 100 % of a wide area:

| Pattern | Left in the dark: mean, worst start | Wide area, lit: mean, worst start |
|---|---|---|
| Half of 2, 4, 8, 13, 16, 18, 30, 34, 51 or 60 frames | 0.9 %, 2.8 % | 99.1 %, 98.0 % |
| Half of 32 frames | 0.9 %, 6.5 % | 99.8 %, 99.1 % |
| 8 of 16.5 to 17.5 frames | 0.1 %, 0.2 % | 100 %, 100 % |
| One lit frame in 8, 17, 20 or 30 | 0 %, 0 % | 98.9 %, 95.4 % |
| One lit frame in 16 | 0.1 %, 0.3 % | 97.3 %, 90.5 % |
| One dark frame in 8 | 3.3 %, 12.2 % | 99.9 %, 99.6 % |
| One dark frame in 16 | 3.3 %, 15.4 % | 100 %, 100 % |
| One dark frame in 17 or 30 | 0.7 %, 4.0 % | 100 %, 100 % |

**When the light changes,** thin edges are behind for the first frames and ahead later. Mean distance to the calm picture in steps of 255, at 36 bright wires of half a pixel over dark ground, at 960 × 540. Mean and worst of eight starting places:

| Frames after the change | 1 | 2 | 4 | 8 | 16 | 32 | 64 |
|---|---|---|---|---|---|---|---|
| The sun falls to a tenth, before | 45.3, 46.9 | 35.6, 39.3 | 27.5, 29.0 | 21.6, 21.9 | 16.6, 17.0 | 11.4, 11.7 | 5.7, 6.0 |
| Now | 49.4, 50.3 | 41.7, 42.6 | 34.1, 35.4 | 25.0, 25.6 | 15.0, 15.8 | 6.8, 7.6 | 2.8, 3.0 |
| The sun rises to ten times, before | 45.8, 46.9 | 35.9, 39.1 | 28.8, 29.8 | 22.4, 22.9 | 16.0, 16.1 | 9.5, 9.7 | 4.4, 4.5 |
| Now | 51.9, 53.0 | 43.6, 44.6 | 34.8, 35.7 | 24.7, 25.2 | 15.2, 15.6 | 7.8, 8.1 | 2.9, 3.1 |

In the scene of the light tests, the thin edges are on the mean within 2 of 255 after this many frames, from three starting places. All other pixels are there as soon as before:

| Change | Before | Now |
|---|---|---|
| The sun goes out | 134 to 144 | 63 to 65 |
| The sun falls to a tenth | 139 to more than 150 | 67 to 69 |
| The sun fades to a tenth in 60 frames | more than 150 | 122 to 123 |
| A lamp goes on | 69 to 70 | 51 to 55 |
| A lamp goes out | 139 to more than 150 | 37 to 85 |

**The street of the measuring tool,** on top of #1414, from three starting places:

| Walk | Largest step, before | Now | Jumps, before | Now | Steps above 2, before | Now |
|---|---|---|---|---|---|---|
| The camera stands still | 0.5 | 0.6 | 0 | 0 | 0 | 0 |
| The camera jumps to another place | 3.3 to 6.6 | 3.3 to 5.4 | 2 to 4 | 3 to 6 | 20 to 75 | 53 to 61 |
| A start | 0.6 to 0.7 | 0.6 to 0.7 | 0 | 0 | 0 | 0 |
| A new scene | 0.6 to 0.7 | 0.6 | 0 | 0 | 0 | 0 |
| A start, from the very first frame | 66.2 | 66.2 | 24 to 29 | 24 to 27 | 1,152 to 1,159 | 1,151 to 1,157 |

A jump is a step of a part that stands out from the changes before and after it. After a start and after a new scene the picture is shown when its bounced light has arrived, and then nothing jumps, before this change and after it. On the state before #1414, where that light arrived in the picture shown, this change had about a fifth more jumps after a start and a third more after a new scene.

On that state, two walks were also measured from one starting place each, which shows no more than that nothing is far off. When the camera turns, the largest step was 58.8 before and 42.8 now; along the street it was 235.1 and 235.5.

**Time** of the smoothing at 2560 × 1440, medians of each run:

| Apple M5 | Before | Now |
|---|---|---|
| At rest, four runs | 1.87 to 1.93 ms | 1.79 to 1.89 ms |
| In motion, four runs | 1.62 to 1.68 ms | 1.57 to 1.63 ms |

On an RTX 2080 SUPER with Vulkan it takes 0.79 to 0.86 ms before and now. In twelve pairs of runs, at rest and in motion, the difference is -0.019 to +0.026 ms, with a mean of +0.003. The ranges overlap in every pair.

## Limits

- **A flash or a dark frame can be lost. This is worse than before,** when a wide area always showed all of it. If light changes for one single frame, does so again, and meets the same sample place, it looks like a thing that the samples miss. The picture then shows about a twentieth of the change in that frame, and after it is right again.
  - **Which light:** one that is on, or off, for exactly one frame, 17 ms at 60 frames a second and 7 ms at 144. A strobe, a broken tube or the flash of a gun can do that. Light that is on for two frames in 16 loses 2 % of its light in the model, and longer light less.
  - **How often:** two single flashes are only lost if they are 24 to 34 frames apart, 0.4 to 0.6 seconds at 60 frames a second and 0.17 to 0.24 at 144, and then at most one in ten. In the model, no flash more than 34 frames after the last one is lost. If they repeat, it happens at some shorter distances too: with a flash in every 16 frames, 3.75 a second at 60, one in 35 is lost.
  - **What a player sees:** of such a strobe, one flash missing in about ten seconds. Of a tube that is dark for one frame in 16, about one dark frame in 30 that does not come.
- **Thin things need about 100 frames to become calm,** after the first frame, a cut or a change of the light. Until then they flicker as before. A picture counts as settled after 32 frames as before (REQ-RND-053), so an editor that stops drawing then stops before that. A picture that is not drawn anew does not flicker.
- **A thin edge above white still flickers.** What counts is the light of the smoothed pixel, not that of the thing. Its light is cut as before.
- **Faint things still flicker.** If a thin thing differs by less than 15 % from what is around it, its light is cut as before.
- **A wall full of thin things is calmer, but above the limit.** Where bars of 1.5 pixels at full contrast fill the picture, the worst part changes by 0.61 to 0.66 of 255 per frame. Before, it was 3.68. The limit for the street is 0.5.
- **In motion nothing changes** but the order of the places.
- **Thin edges are not exact for long after a change** (#1403).
- The number of places is in the code (`SAMPLE_PLACES`) and in the shader. A test without a GPU fails if only one is changed.
