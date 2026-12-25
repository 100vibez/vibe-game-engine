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
- **Measured:** the flicker repeats exactly with the 16 places of the samples. The picture changes in the same way 16 frames later, with a correlation of 0.96 to 1.00.
- In a still street at night, four parts of 24 × 24 pixels changed by more than 0.5 of 255 per frame on average, the worst by 0.90.
- The limits of the work: no part above 0.5 while nothing moves, no trail, and 0.1 ms at 2560 × 1440 for all repairs of steadiness together, on an RTX 2080 SUPER.

## What others write

- The survey of [Yang, Liu and Salvi (2020)](http://behindthepixels.io/assets/files/TemporalAA.pdf) describes the cause (6.1) and the conflict: a wider limit "avoids the flickering", but may show trails, and the two aims "are often contradicting goals" (6.3).
- [Salvi (2016)](https://developer.download.nvidia.com/gameworks/events/GDC2016/msalvi_temporal_supersampling.pdf) shows the same flicker with nothing moving, and names more samples or filtering before the samples are taken.

That the flicker has the period of the sample places, and can be told from a change by it, is our own measurement and method.

## Decision

A still pixel remembers in 16 bits in which of the last 16 frames its history was past the limits. That is one round of the sample places. Five more bits hold a state. When the history is past the limits again:

1. **It was cut at this sample place one round ago, and a pixel around it agrees with this frame.** Then the sample has missed a thin thing. The history stays.
2. **It was cut one round ago, and nothing around agrees.** That can be a wide area whose light has changed. The history stays only after the same difference has come back exactly one round later.
3. **It is clearly past the limits (1.5 times) at a new place.** Then the light has changed. The history is cut at once, and for 8 frames the pixel is cut as before this change.
4. **It was cut in more than 14 of 16 frames.** Then the light itself is changing, and the history is cut.

Pixels that move, and light above white, are cut as before. Bloom has the true brightness of such light (ADR-0182). A pixel with cuts averages 12 frames instead of 32, so that changed light reaches it sooner.

**Where the memory is.** In the last 7 of the 23 bits behind the point of red, green and blue in the history. There is no new texture and no new pass.

- **What the colours lose.** 16 bits behind the point are left, and the picture itself has 10.
- **Colours without light.** A GPU may take a number that has nothing but these bits for 0. A colour of 0 is therefore stored as 1e-30, and its memory stays too. In the picture it is 0 again.
- **Filtered reads.** A pixel in motion mixes the history from 12 pixels. The memory changes each of them by less than 1/65,536 of its light, and the mixture has no memory that could be read. That cannot reach a still pixel: it takes its memory from the one stored pixel at its own place, as whole bits. A pixel that moves stores an empty memory.
- **A new history** has an empty memory: the first frame, a pause, a new size, and what comes from outside the picture. For the first round such a pixel is cut as before.

## Options considered

| Way | Result |
|---|---|
| Only rule 1, without rule 2 | No more jumps after a start (746), but two of the four parts still flicker, with 0.86 and 0.78 |
| Every cut that comes back after one round is left out | Light comes in patches after a start, and lags after a change |
| A second read of the history for the memory | 0.13 ms more on an Apple M5. The filter reads that pixel anyway |
| **All rules above** | Chosen |

This holds for the years ahead because it depends only on the samples having a round of known length. It needs no learned model, no data from the scene and no special hardware. A longer round needs more bits.

## Consequences

Apple M5 at 1920 × 1080 where nothing else is said.

**The still street:**

| | Before | Now |
|---|---|---|
| Parts above 0.5 of 255 | 4 | 0 |
| The worst part | 0.90 | 0.30 |
| The worst hundredth of the parts | 0.159 | 0.076 |
| Largest step of a part | 2.99 | 0.68 |

**The street of the measuring tool:**

| Walk | Jumps, before and now | Largest step | Parts above 0.5 |
|---|---|---|---|
| Still | 0, 0 | 0.8, 0.4 | 0, 0 |
| Start | 753, **1454** | 239.8, 239.8 | 2491, 2492 |
| New scene | 723, **1631** | 239.7, 239.7 | 2497, 2504 |
| Turning | 10, 10 | 58.8, 58.8 | 28, 28 |
| Camera set to another place | 3, 2 | 4.1, 4.0 | 0, 0 |
| Walking along | 69, 69 | 235.1, 235.1 | 224, 224 |

**The count of jumps after a start and after a new scene doubles, and the steps do not.** The tool calls a step a jump if it is above a limit and four times the median of the frames around it. In a calmer picture, more of the same steps stand out. All steps of the start, counted without that rule:

| Steps above | 2 | 4 | 10 | 30 |
|---|---|---|---|---|
| Before | 64,096 | 31,394 | 11,064 | 4,896 |
| Now | 62,226 | 30,717 | 11,206 | 4,750 |

These steps come from the bounced light, which arrives while the picture is already shown. That is repaired on its own under #1353. If the count is still doubled after it, the first round after a new history will use rule 1 alone.

**When the light changes,** thin edges are behind for the first frames and ahead later. Mean distance to the calm picture in steps of 255, at 36 bright wires of half a pixel over dark ground:

| Frames after the change | 1 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|
| Sun goes out, before | 40.3 | 23.3 | 17.0 | 13.0 | 8.9 |
| Sun goes out, now | 40.3 | **29.1** | **21.4** | 12.1 | 5.0 |
| Lamp goes on, before | 12.6 | 8.5 | 6.9 | 5.4 | 3.7 |
| Lamp goes on, now | **14.3** | **10.7** | **8.1** | 5.2 | 2.8 |

Frames until that mean is below 2:

| | Before | Now |
|---|---|---|
| Sun goes out | 144 | 56 |
| Sun falls to a tenth at once | 144 | 66 |
| Sun falls to a tenth over 60 frames | more than 150 | 124 |
| Lamp goes on | 70 | 42 |
| Lamp goes out | 144 | 14 |

Away from thin edges nothing changes.

**Time** of the smoothing at 2560 × 1440, medians:

| | Before | Now |
|---|---|---|
| RTX 2080 SUPER, first run | 0.786 and 0.786 ms | 0.792 and 0.794 ms |
| RTX 2080 SUPER, second run | 0.756 and 0.769 ms | 0.766 and 0.760 ms |
| Apple M5, two runs | 1.63 and 1.62 ms | 1.56 and 1.56 ms |

On the RTX that is nothing the runs can tell apart. It ran the prototype there, which gives the same picture. On the M5 the prototype took 0.07 ms more than the code before it, and the final shader takes 0.06 ms less, so the form of the shader counts for more there than the method. Bloom takes as long as before.

## Limits

- **A thin edge above white still flickers.** Its light is cut as before.
- **In motion nothing changes.** Thin things in a moving picture flicker as before.
- **Thin edges are not exact for long after a change.** With either shader, fewer than 95 of 100 of their pixels were within 2 of 255 after 150 frames (#1403).
- While the sun fades over 60 frames, thin edges are behind the former result until the fade ends.
- The round has 16 places in the code of the engine and 16 bits in the shader. Whoever changes one has to change the other.
