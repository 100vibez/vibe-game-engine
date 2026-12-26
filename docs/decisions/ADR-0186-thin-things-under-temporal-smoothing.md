# ADR-0186: A still pixel remembers at which sample places its history was cut

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-26 |
| Serves | [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criteria 9 and 10, issue #1398, tracker #1353 |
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

**A round has 17 sample places,** and had 16 before ([below](#why-17-places)).

**The memory.** A still pixel remembers in 17 bits in which of the last 17 frames its history was past the limits. That is one round of the sample places. Five more bits hold a state. When the history is past the limits again:

1. **It was cut at this sample place one round ago, and a pixel around it agrees with this frame.** Then the sample has missed a thin thing. The history stays.
2. **It was cut one round ago, and nothing around agrees.** That can be a wide area whose light has changed. The history stays only after the same difference has come back exactly one round later.
3. **It is clearly past the limits (1.5 times) at a new place.** Then the light has changed. The history is cut at once, and for 8 frames the pixel is cut as before this change.
4. **It was cut in more than 15 of 17 frames.** Then the light itself is changing, and the history is cut.

Pixels that move, and light above white, are cut as before. Bloom has the true brightness of such light (ADR-0182). A pixel with cuts averages 12 frames instead of 32, so that changed light reaches it sooner.

**Where the memory is.** In the last 7 of the 23 bits behind the point of red and green in the history, and in the last 8 of blue. There is no new texture and no new pass.

- **What the colours lose.** 15 or 16 bits behind the point are left, and the picture itself has 10.
- **Colours without light.** A GPU may take a number that has nothing but these bits for 0. A colour of 0 is therefore stored as 1e-30, and its memory stays too. In the picture it is 0 again.
- **Filtered reads.** A pixel in motion mixes the history from 12 pixels. The memory changes each of them by less than 1/32,768 of its light, and the mixture has no memory that could be read. That cannot reach a still pixel: it takes its memory from the one stored pixel at its own place, as whole bits. A pixel that moves stores an empty memory.
- **A new history** has an empty memory: the first frame, a pause, a new size, and what comes from outside the picture. For the first round such a pixel is cut as before.

## Why 17 places

The memory cannot tell a thing that the samples miss from a light that really changes, if the light repeats after exactly one round. With 16 places that is everything that repeats after 2, 4, 8 or 16 frames, and games are full of such lights and pictures. The first form of this change had that fault. A line one pixel wide that was on for 8 of 16 frames showed 37 % of its light when it was on and 31 % when it was off, instead of 22 and 0 %.

**17 is a prime number,** so only a period of 17 frames itself is left, and its multiples. At 60 frames a second, 17 frames are 3.5 blinks a second. Part of its light that is shown, on and off:

| | Before | Now, 17 frames | Now, 34 frames | Now, 2 to 32 frames |
|---|---|---|---|---|
| A line of one pixel, on for half of the time | 20 and 0 % | 35 and 29 %: the blinking almost disappears | 25 and 0 % | As before |
| A wide area, on for half of the time | 100 and 0 % | 94 and 0 % | 100 and 5 %: about one frame late | As before |
| A wide area, on for one frame | 100 and 0 % | 52 and 0 %: the flash has half its strength | | As before |

A lamp of one pixel that is off for one frame in 16 or 17 keeps more than half of its light in that frame, and nothing before.

It takes a steady rate of frames: when a frame is late, the light no longer meets the same places.

**Not chosen: 13 places.** They fit into the 16 bits of the first form, and repair the same blinking. But a still picture is further from one with 16 samples for each pixel: 0.19 to 0.25 of the error without smoothing in the five scenes of REQ-RND-021, against 0.14 to 0.26 with 16 places and 0.14 to 0.23 with 17.

**Not chosen: tell the two apart by the places between.** The memory holds where the history was past the limits. A light that goes out is past them once. After that the history is dark too, and the next frames have nothing to cut, so they look like frames in which all is well.

**What else changed with the places.** Every picture with temporal smoothing has other samples now, and differs a little.

- Two tests had the number 16 in them and now take it from the code: the first frame after a pause, and the thin line in motion.
- The test of a lamp that is turned on asked that its first frame shows light. That held only for the place it happened to meet. At 7 of the 16 places the samples miss the lamp in its first frame, also before this change, and never for more than two frames. The test now asks from the third frame on.
- **The walk that sets the camera to another place** has 8 jumps with a largest step of 5.4, and had 3 with 4.1. That is luck of the place and not a worse picture. The walk has one step that counts, from the first frame at the new place to the second, and its size depends on where in the round it falls. Started from six places of the round, without the memory, 16 places give 1 to 9 jumps and largest steps of 3.0 to 6.4, and 17 places give 0 to 9 jumps and largest steps of 3.0 to 5.4.

## Options considered

| Way | Result |
|---|---|
| Only rule 1, without rule 2 | Two of the four parts still flicker, with 0.86 and 0.78 |
| Every cut that comes back after one round is left out | Light comes in patches after a start, and lags after a change |
| A second read of the history for the memory | 0.13 ms more on an Apple M5. The filter reads that pixel anyway |
| **All rules above** | Chosen |

This holds for the years ahead because it depends only on the samples having a round of known length. It needs no learned model, no data from the scene and no special hardware. A longer round needs more bits, and its length has to stay a prime number.

## Consequences

Apple M5 at 1920 × 1080 where nothing else is said.

**The still street:**

| | Before | Now |
|---|---|---|
| Parts above 0.5 of 255 | 4 | 0 |
| The worst part | 0.90 | 0.23 |
| The worst hundredth of the parts | 0.159 | 0.077 |
| Largest step of a part | 2.99 | 0.57 |

**The street of the measuring tool.** The column in the middle has 17 places without the memory, to tell the two changes apart:

| Walk | Jumps: before | Only 17 places | Now | Largest step, before and now | Parts above 0.5, before and now |
|---|---|---|---|---|---|
| Still | 0 | | 0 | 0.8, 0.4 | 0, 0 |
| Start | 753 | 733 | 845 | 239.8, 239.8 | 2491, 2492 |
| New scene | 723 | 755 | 954 | 239.7, 239.7 | 2497, 2498 |
| Turning | 10 | 8 | 8 | 58.8, 43.9 | 28, 28 |
| Camera set to another place | 3 | 8 | 8 | 4.1, 5.4 | 0, 0 |
| Walking along | 69 | | 69 | 235.1, 235.8 | 224, 223 |

**After a start and after a new scene there are more jumps,** by 12 and 32 %. The largest steps and the flicker are the same. The tool calls a step a jump if it is above a limit and four times the median of the frames around it, so more of the same steps stand out in a calmer picture. These steps are the bounced light, which arrives while the picture is already shown. That is repaired on its own under #1353.

**When the light changes,** thin edges are behind for the first frames and ahead later. Mean distance to the calm picture in steps of 255, at 36 bright wires of half a pixel over dark ground:

| Frames after the change | 1 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|
| Sun goes out, before | 40.3 | 23.3 | 17.0 | 13.0 | 8.9 |
| Sun goes out, only 17 places | 40.7 | 21.2 | 16.0 | 12.7 | 8.4 |
| Sun goes out, now | 40.5 | **24.9** | **18.9** | 10.4 | 4.2 |
| Lamp goes on, before | 12.6 | 8.5 | 6.9 | 5.4 | 3.7 |
| Lamp goes on, only 17 places | 12.5 | 8.1 | 6.7 | 5.4 | 3.5 |
| Lamp goes on, now | **15.3** | **10.7** | **8.1** | 5.3 | 2.7 |

Frames until that mean is below 2:

| | Before | Now |
|---|---|---|
| Sun goes out | 144 | 60 |
| Sun falls to a tenth at once | 144 | 65 |
| Sun falls to a tenth over 60 frames | more than 150 | 128 |
| Lamp goes on | 70 | 43 |
| Lamp goes out | 144 | 14 |

Away from thin edges nothing changes.

**Time** of the smoothing at 2560 × 1440, medians of two runs. On the RTX that is a first form with 16 places, which does the same work:

| | Before | Now |
|---|---|---|
| RTX 2080 SUPER, first run | 0.786 and 0.786 ms | 0.792 and 0.794 ms |
| RTX 2080 SUPER, second run | 0.756 and 0.769 ms | 0.766 and 0.760 ms |
| Apple M5 | 2.26 and 2.28 ms | 2.15 and 2.16 ms |

On the RTX that is nothing the runs can tell apart. The M5 was slower than usual in that hour, for both. In a quieter one, with 16 places, it was 1.63 and 1.62 ms before and 1.56 and 1.56 ms after. Bloom takes as long as before.

## Limits

- **A thin edge above white still flickers.** Its light is cut as before.
- **In motion nothing changes.** Thin things in a moving picture flicker as before.
- **Thin edges are not exact for long after a change.** In four of the five changes above, fewer than 95 of 100 of their pixels were within 2 of 255 after 150 frames, and before in all five (#1403).
- While the sun fades over 60 frames, thin edges are behind the former result until the fade ends.
- **A light that repeats after exactly 17 frames** is taken for a thing that the samples miss ([above](#why-17-places)).
- The number of places is in the code (`SAMPLE_PLACES`) and in the shader. A test fails if only one is changed.
