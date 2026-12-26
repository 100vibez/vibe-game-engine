# ADR-0186: A still pixel remembers which sample places miss a thing

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1406 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criteria 9 to 11, issue #1398, tracker #1353 |
| Changed by | [ADR-0205](ADR-0205-thin-things-come-and-go-step-by-step.md): how marks are trusted, 23 bits and not 20, what is held grows and fades in steps, and with it the limits about a slow drift, the time after a motion, the switch and the lost flashes |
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

**The memory.** A still pixel has one mark for each place: was the history past its limits by more than a quarter when this place was last sampled? The history stays although it is past the limits if all of this is true:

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

**A mark needs more than a touch of the limits.** In the middle of a still lamp of about a pixel, the history lies just at its limits. If every touch gave a mark, that pixel would average 12 frames and not 32, and change more than before. What the samples miss is past the limits by far more.

The three bounds side by side, in steps of 255 on an Apple M5. The lamps are 1.0 to 1.2 pixels wide, 0.8 of white before 0.1, at 16 places inside the pixel and from three starts. "Any touch" was the rule until the last review of #1406, whose model found the fault.

| | Before | Any touch (1.0) | **1.25** | 2.0 |
|---|---|---|---|---|
| Lamp exactly on a pixel, its middle: mean step | 0.45 to 0.65 | 0.92 to 1.18 | 0.50 to 0.72 | 0.50 to 0.72 |
| Its largest step | 0.9 to 1.7 | 2.2 to 3.9 | 1.5 to 4.1 | 1.5 to 4.1 |
| Lamp between pixels, its middle: mean step | 0.77 to 0.92 | 0.85 to 1.08 | 0.78 to 0.93 | 0.78 to 0.93 |
| Its largest step | 2.2 to 3.0 | 5.6 to 8.1 | 2.4 to 4.4 | 2.4 to 4.4 |
| Largest step of a pixel beside it | 7.3 to 9.0 | 11.3 to 17.0 | 11.3 to 17.0 | 11.3 to 17.0 |
| Lines of 0.25, 0.5 and 0.75 pixels: mean step | 16.1, 32.3, 22.8 | 2.9, 3.3, 2.8 | 2.9, 3.3, 2.8 | 2.9, 3.3, 2.8 |
| Wires: mean step | 2.39 | 0.71 to 0.73 | 0.70 to 0.72 | 0.72 to 0.75 |
| Wires: distance to the calm picture 64 frames after a change of the light | 4.4 to 6.0 | 2.6 to 3.1 | 3.0 to 3.5 | 3.2 to 4.1 |
| Still street: worst part | 0.90 | 0.41 | 0.34 | 0.34 |
| Still street: largest step of a part | 2.99 | 0.86 | 0.75 | 1.12 |
| Street of #1424, eight starts: largest step | 2.78 | 2.46 | 2.46 | not measured |
| Street of #1424: steps above 2 in 20 seconds | 162 | 51 | 51 | not measured |

So 2.0 helps the lamps no more than 1.25, but takes marks from thin things too. Criterion 10 of REQ-RND-021 allows a distance of 4 after 64 frames.

**A mark is wrong only if it is clearly wrong,** because the history of a thin thing goes up and down a little with the order. With narrower bounds, two parts of the still street never became calm.

**What else changed with the order.** Every picture with temporal smoothing has the same samples as before, in another order, and differs a little. Three tests rested on the fixed order:

- The first frame after a pause is compared with the first frame of a new renderer. The test now takes a pause after which both have the same place.
- The veil of thin snow (REQ-RND-100) hung before a wall full of bright bars, 1.5 pixels wide. The test compared a frame in which it moves with one 48 frames later. With a fixed order of 16, these two have the same place and the same places before them, so the still bars were equal to the last bit. Now they have not, and the bars differ by 0.7 % of their light, with and without the veil. The limit is 0.5 %. The test now compares with the same frame of a renderer in which the veil hangs still, and its limit stays.
- A text that moves (REQ-TEXT-006) has more light in one frame than at rest, by the place in the round at which the motion starts: at worst 10.8 % before this change on an Apple M5, an RTX 2080 SUPER and the software driver, and 10.4, 10.4 and 10.7 % after it. The test allowed 7 % and always started at a place below it. It now measures every start, and allows 12 %. The rule for thin things adds at most 0.5 %. The fault itself is #1464. What shows a trail, light behind the text and light missing in it, keeps its limits, and they hold at every start.

In that scene, two still frames always differed if they were not 16 frames apart: by up to 5.2 % of the light before, and up to 4.0 % now. The change from frame to frame is under Limits.

A lamp that is switched on can stay almost dark for one to three frames at some places. In the fixed order it was two at most: of the places that miss most of the lamp, no more than two followed each other, and now three can. That is worked out from the places, not measured, and #1383 holds the repair. The test of criterion 5 of REQ-RND-103 met a place where it does not happen, and now asks for the light from the third frame on.

## Options considered

The ways to change the order and the rule were first tried in a model of the pass: grey pixels with thin lines, 35 ways to blink from 16 starts, walls whose light rises and falls, and the real input of five parts of the street. What the model chose was then measured in the renderer.

| Way | Result |
|---|---|
| A fixed order of 16 or 17 places | Takes light that repeats with the round for a missed thing. 13 places do the same at 13, and a still picture is further from one with 16 samples |
| All four rules, but a fixed order of 16 places | Measured when any touch of the limits gave a mark. The still street is a little better: largest step 0.76 and not 0.86, worst part 0.40 and not 0.41. On the street of #1424 there are twice as many steps above 2 of 255: 114 (99 to 128) and not 51, the largest 2.62 and not 2.46. In the model, light that repeats with the round is nearly lost: a line that is lit in every other frame keeps 3 of its 28 steps of contrast, and one that is lit for 8 of 16 frames 5 of 18. The changing order keeps all of them |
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

Three kinds of numbers here and under Limits were taken when any touch of the limits still gave a mark, and not with the bound of 1.25: the times on both machines, those of the moving text from the software driver, and all that are said to be from the model. Those about flashes, late switches, and thin things that go out or stand at rest were taken again in the shader for #1475. All others are from the shader as it is, also those of #1424 on the RTX 2080 SUPER, which are the same with both bounds.

**The still street:**

| | Before | Fixed | Now |
|---|---|---|---|
| Parts above 0.5 of 255 | 4 | 0 | 0 |
| The worst part | 0.90 | 0.23 | 0.34 |
| The worst hundredth of the parts | 0.159 | 0.077 | 0.103 |
| Largest step of a part | 2.99 | 0.57 | 0.75 |

The changing order gives a little back. A pixel with marks averages about 12 frames, and a place comes back after 5 to 27 of them and not always after 17. So the average has now more and now fewer frames that hit the thing, and goes up and down with it.

**Light that comes and goes** (#1424): a lamp that dims and brightens twice a second behind a wall, in the parts of the street that see only its bounced light. From eight starting points, on the state of #1414. The numbers are the mean of the eight, with the lowest and the highest. The first of the eight alone gave 2.79, 157 and 8 before, and 2.48, 44 and 5 now. Without any smoothing the largest step is 1.15:

| | Before | Fixed | Now |
|---|---|---|---|
| Largest step of a part | 2.78 (2.70 to 2.82) | 4.08 (3.56 to 4.57) | 2.46 (2.33 to 2.54) |
| Steps above 2 of 255 in 20 seconds | 162 (148 to 181) | 571 (515 to 669) | 51 (43 to 61) |
| Parts with such a step, of 2,932 | 8 (7 to 8) | 177 (159 to 201) | 5 (5 to 6) |

The same on an RTX 2080 SUPER with Vulkan. The parts that are quiet without the lamp are 2,935 there, and without any smoothing the largest step is 1.16:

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
| Now | 48.7, 49.4 | 40.7, 41.8 | 33.5, 34.5 | 25.5, 25.9 | 16.9, 17.1 | 8.7, 9.1 | 3.4, 3.5 |
| The sun rises to ten times, before | 45.8, 46.9 | 35.9, 39.1 | 28.8, 29.8 | 22.4, 22.9 | 16.0, 16.1 | 9.5, 9.7 | 4.4, 4.5 |
| Now | 51.0, 52.1 | 42.3, 43.5 | 34.0, 34.9 | 24.9, 25.3 | 15.9, 16.5 | 8.5, 8.8 | 3.2, 3.4 |

In the scene of the light tests, the thin edges are on the mean within 2 of 255 after this many frames, from three starting places. All other pixels are there as soon as before:

| Change | Before | Now |
|---|---|---|
| The sun goes out | 134 to 144 | 68 to 69 |
| The sun falls to a tenth | 139 to more than 150 | 75 to 77 |
| The sun fades to a tenth in 60 frames | more than 150 | 127 to 128 |
| A lamp goes on | 69 to 70 | 51 to 52 |
| A lamp goes out | 139 to more than 150 | 37 to 42 |

**The street of the measuring tool,** on top of #1414, from three starting places:

| Walk | Largest step, before | Now | Jumps, before | Now | Steps above 2, before | Now |
|---|---|---|---|---|---|---|
| The camera stands still | 0.5 | 0.5 | 0 | 0 | 0 | 0 |
| The camera jumps to another place | 3.3 to 6.6 | 3.3 to 5.4 | 2 to 4 | 3 to 6 | 20 to 75 | 53 to 61 |
| A start | 0.6 to 0.7 | 0.6 to 0.7 | 0 | 0 | 0 | 0 |
| A new scene | 0.6 to 0.7 | 0.6 | 0 | 0 | 0 | 0 |
| A start, from the very first frame | 66.2 | 66.2 | 24 to 29 | 24 to 28 | 1,152 to 1,159 | 1,152 to 1,157 |

A jump is a step of a part that stands out from the changes before and after it. Where the camera jumps to another place there are 3 to 6 now and 2 to 4 before: three starts cannot tell these two apart. After a start and after a new scene the picture is shown when its bounced light has arrived, and then nothing jumps, before this change and after it. On the state before #1414, where that light arrived in the picture shown, this change had about a fifth more jumps after a start and a third more after a new scene.

On that state, two walks were also measured from one starting place each, which shows no more than that nothing is far off. When the camera turns, the largest step was 58.8 before and 42.8 now; along the street it was 235.1 and 235.5.

**Time** of the smoothing at 2560 × 1440, medians of each run:

| Apple M5 | Before | Now |
|---|---|---|
| At rest, four runs | 1.87 to 1.93 ms | 1.79 to 1.89 ms |
| In motion, four runs | 1.62 to 1.68 ms | 1.57 to 1.63 ms |

On an RTX 2080 SUPER with Vulkan it takes 0.79 to 0.86 ms before and now. In twelve pairs of runs, at rest and in motion, the difference is -0.019 to +0.026 ms, with a mean of +0.003. The ranges overlap in every pair.

## Limits

- **A flash or a dark frame can be lost. This is worse than before,** when a wide area always showed all of it. If light changes for one single frame, does so again, and meets the same sample place, it looks like a thing that the samples miss. The picture then shows about a twentieth of the change in that frame, and after it is right again. With the memory off, none of the cases below is ever lost or late ([amendment](#amendment-of-26-december-2026-the-memory-can-be-turned-off)).
  - **Which light:** one that is on, or off, for a frame or a few, 17 ms each at 60 frames a second and 7 ms at 144. A strobe, a broken tube or the flash of a gun can do that. The worst measured is light that is on for one frame in 24: 254 of 3,840 flashes are lost, about 6 % of its light. With two frames in 24 it is 2.3 %, with one in 16 about 2 % (2.2 % by the table below, 1.9 % in a second count over 2,560 frames), and with two or three in 16 0.5 to 0.6 %.
  - **How often:** of two single flashes 1 to 60 frames apart, 12 pairs of 4,800 lost the second one. All were 23 to 35 frames apart, 0.4 to 0.6 seconds at 60 frames a second, and at the worst distance it was 3 of 80. If flashes repeat, it happens at shorter distances too:

    | One lit frame in | 8 to 15 | 16 | 17 to 20 | 23 | 24 | 25 to 31 | 32 | 33 to 35 | 2 to 7, 21, 22, 36 to 40 |
    |---|---|---|---|---|---|---|---|---|---|
    | Lost, of 3,840 flashes | 0 to 3 | 89 | 0 to 7 | 86 | 254 | 5 to 73 | 106 | 13 to 65 | 0 |

    One dark frame is lost as often, but 137 times in 16 frames and 35 times in 8.
  - **How sure these numbers are:** the counts and the times with the memory on were measured once, in the shader on an Apple M5. No test repeats them. That no single flash is lost with the memory off has a test, `req_rnd_021_without_the_memory_no_flash_is_lost`.
  - **What a player sees:** of a strobe with a flash in every 16 frames, 3.75 a second at 60, one flash missing in about 11 seconds on average, and every three seconds if it meets the worst step of the round. With a flash in every 24 frames it is one in six seconds. Of a tube that is dark for one frame in 16, one dark frame in 28 does not come.
  - **A switch that is late.** Of 5,120 switches of a wide light that is on for 8 of 16 frames, 4 came late, by up to three frames. A light that is on for only two to four frames can be missed whole: 10 of 5,120 switches with four frames in 16 were late, 33 with two. Of two plain switches 22 to 33 frames apart, the second is late in at most 4 cases of 80, and at other distances never.
- **Light that comes and goes on a wall still makes steps** (#1424). The largest step of a part is 2.46 of 255, where the picture without smoothing has 1.15. Steps above 2 come 51 times in 20 seconds, and without smoothing never. Before this change they came 162 times.
- **The repair is for a picture at rest only** (#1476). In the model, a line of half a pixel that drifts by 0.002 pixels or more in each frame flickers exactly as before. A camera that sways a little, or a wire in the wind, is enough.
- **Thin things change their brightness when the picture comes to rest** (#1477). About two seconds after the last motion they get brighter, in the model within 8 to 20 frames. At rest, in the shader, a line that 8 of the 16 places hit shows 0.34 of its light, and 0.16 without the memory; one that 4 hit 0.13 and 0.05; one that 14 hit 0.70 and 0.51. That is closer to what the samples see on average, which is 0.50, 0.25 and 0.88. When motion starts, the added light is gone at once, and the flicker is back. A dark thing before a bright ground gets darker in the same way.
- **A thin thing that goes out can stay for up to nine frames,** where it is gone in the next frame without the memory. At the worst start it is two frames for a thing that 14 of the 16 places hit, seven for 8 and nine for 4 or 3. The mean over the starts is 0.2 to 1.9 frames.
- **Thin things are up to three frames later when the light changes, and exact sooner.** The wires are half way to the new light after two to five frames, and after one or two without the memory. When the sun goes out, they are within a tenth of the way after 24 to 31 frames, and 36 to 38 without it. When it goes on, both need 33 to 35.
- **Things of half a pixel need about 100 frames to become calm, and thinner ones several hundred.** In the model it is 130 to 172 frames where 5 to 12 of the 16 places hit the thing, about 470 where 4 do, and about 1,200 where 3 do. Things that only one or two places hit are not held at all. The count starts again after every motion, and after the first frame, a cut and a change of the light. Until then thin things flicker as before. A picture counts as settled after 32 frames as before (REQ-RND-053), so an editor that stops drawing then stops before that. A picture that is not drawn anew does not flicker.
- **A thin edge above white still flickers.** What counts is the light of the smoothed pixel, not that of the thing. Its light is cut as before.
- **Faint things still flicker.** What counts is again the smoothed pixel, which has only a part of the thing's light: if it differs by less than 15 % from what is around it, its light is cut as before. In the model, a line of light 0.8 before a ground of 0.5 is held only if at least 10 of the 16 places hit it, although the line itself is 60 % brighter.
- **A wall full of thin things is calmer, but above the limit.** Where bars of 1.5 pixels at full contrast fill the picture, the worst part changes by 0.61 to 0.66 of 255 per frame. Before, it was 3.68. The limit for the street is 0.5.
- **Beside a small lamp, single steps are larger than before.** Where a still lamp of about a pixel lies between pixels, the largest step of a pixel beside it is 11 to 17 of 255, where it was 7 to 9. That comes once or twice a second. It is the changing order, not the memory: the shader from before shows the same steps when it gets the new order. The mean step around such a lamp is as before, and before black it is a third. The order stays all the same, because without it blinking light is nearly lost (see "Options considered"), and the walk of #1424 has 114 large steps and not 51. #1383 holds the lamps.
- **In motion nothing changes** but the order of the places.
- **Thin edges are not exact for long after a change** (#1403).
- The number of places is in the code (`SAMPLE_PLACES`) and in the shader. A test without a GPU fails if only one is changed.

## Amendment of 26 December 2026: the memory can be turned off

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criterion 12 (#1475). It replaces the limit "the memory cannot be turned off alone".

- A project has "Keep thin things", `keep_thin_things` in `RenderConfig`. It is on by default.
- A scene can have the setting `SceneSmoothing { keep_thin_things }`. It counts more than the project. A scene without it leaves the choice to the project.
- Off means that a still pixel takes no marks, keeps none and holds no light because of them. The marks that were there are gone in the next frame, and after the memory is on again it starts anew.
- It is a number that the shader reads, not another shader. So it can change in any frame. When a scene or a game changes `SceneSmoothing`, no pass is built again. When the choice of the project changes, the frame is put together again, as after every change of its settings, but the pass of the smoothing and its history are kept.

**Why a scene and not only a project.** It is the light of a scene that decides: one scene of a game has strobes, and the next one has wires against the sky.

**Off is not the engine from before this record.** The changing order of the sample places stays, because everything that uses the round shares it. What is gone is the memory: thin things flicker about as before, and light that lasts one frame is always shown.

**With the memory on, the picture is the same as before this amendment,** bit for bit: 400 of 400 frames of the pass alone, with thin lines, a flash in every 16 frames and noise.

**What a switch shows.** Changing the scene is a cut, and nothing of the switch is seen. In a running picture it can be:

- **From on to off, a thin thing jumps as a whole, once.** A line of light 0.8 before 0.1 that 8 of the 16 places hit goes from 0.34 of its light to 0.16 in one frame. One that 14 hit goes from 0.70 to 0.51 in about six frames, and about half of that is in the first. The jump is no larger than a step of the flicker that begins then, but all thin things take it in the same frame. It is a stated exception to the rule that nothing in a picture at rest jumps (#1353), because someone makes this change on purpose. A fade over some frames could take it away, for a second state in the pass (#1478).
- **From off to on, nothing jumps as a whole.** The flicker goes on until the memory has learnt, for about 130 to 200 frames, and then ends.

The largest steps from one frame to the next, in steps of 255, at 36 wires (960 × 540, three starting places) and in the still street (1920 × 1080). "All thin things" is the mean of all their pixels with its sign, "a part" has 24 × 24 pixels:

| | All thin things: wires | Street | The worst part: wires | Street | The worst pixel: wires | Street |
|---|---|---|---|---|---|---|
| At rest, on | 0.15 | 0.15 | 0.32 | 0.46 | 46 | 52 |
| The first frame after on to off | 1.05 to 1.19 | 0.96 | 2.06 to 2.49 | 1.10 | 61 to 65 | 74 |
| The next 200 frames | 0.59 | 0.51 | 2.36 | 2.32 | 72 | 95 |
| At rest, off | 0.52 | 0.37 | 2.13 | 1.89 | 72 | 92 |
| The first frame after off to on | 0.11 to 0.19 | 0.00 | 0.90 to 1.33 | 1.35 | 54 to 67 | 40 |
| The next 200 frames | 0.58 | 0.34 | 2.29 | 1.77 | 72 | 85 |

**Time** of the smoothing on an Apple M5 at 2560 × 1440, two medians each, taken in turn in one run. A tenth of a millisecond is within the spread of a run:

| | Before | On | Off |
|---|---|---|---|
| At rest | 1.98, 2.00 ms | 2.00, 2.04 ms | 1.92, 1.95 ms |
| In motion | 1.69, 1.71 ms | 1.72, 1.71 ms | 1.71, 1.71 ms |
