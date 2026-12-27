# ADR-0207: The picture can be sharpened, inside tone mapping

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1568 on 2026-12-27 |
| Date | 2026-12-27 |
| Serves | [REQ-RND-135](../requirements/rendering/REQ-RND-135.md), issue #1328, tracker #1353 |
| Supersedes | Nothing |

## Context

Temporal smoothing makes the picture softer than it should be. Of the finest detail, which is what a pixel has besides the mean of its 3 × 3, 63 to 68 % is left in a still picture of Sponza and 43 % while the camera moves, against a picture of 16 samples for each pixel.

Two ways were shown to the maintainer on 24 December 2026: textures read half a level finer with sharpening, and sharpening only while the picture rests. The second was ruled out: the picture must not change when the camera stops. The maintainer ruled that each choice of the look is a setting of the scene, sharpening among them.

## Decision

**One number, `sharpness`, from 0 to 1.** A project has it in its render settings, and a scene can have its own in `SceneFilm`, with `sharpening` as `Own`. The default is 0: the picture is then the same in every byte. It is the same in motion and at rest.

**The weight is that of RCAS** (Robust Contrast Adaptive Sharpening), the sharpening step of [FSR 1](../rendering/record-sources.md#amd2025-fsr1). It takes a part of the four neighbours away from each pixel. The part is the largest with which the result does not leave the range from black to white, and at most 0.1875 for each neighbour. So strong edges are sharpened less than faint detail. `sharpness` multiplies this part. The source is under the MIT licence; its notice is in `sharpen.wgsl`.

**It runs inside tone mapping, on the light before the glow.** It is no pass of its own.

| What | Why |
|---|---|
| Before film grain and dithering | The source asks for this. Sharpened grain would be stronger grain |
| Before the glow | The glow is smooth and has no detail to bring back |
| It works on the brightness, and scales the colour by the result | The hue stays. By colour, as the source has it, each number of the table below is the same within 0.0005 of FLIP, and it takes 0.27 ms and not 0.12 |
| The light is squeezed to 0 to 1 for the step, and spread again | RCAS needs that range. The root of the squeezed light is about as even to the eye as the picture on the display |
| Local exposure takes its stops from the light as it was | Otherwise a sharpened pixel would also get another exposure |
| A debug view is never sharpened | Its colours are values to be read |

## Options considered

| Way | Result |
|---|---|
| A pass after tone mapping, as the source has it | It needs one more texture and one more pass. The picture has its grain and its rounding there already |
| CAS, the older step of the same maker ([page](../rendering/record-sources.md#amd2025a)) | Also under MIT. It reads eight neighbours and not four |
| The noise test of RCAS, which sharpens single pixels less | Not taken: the grain comes after this step, so there is no noise to spare |
| Textures read finer | Not taken here. It brings flicker of its own, and is not needed for the numbers below |
| Sharper only at rest | Ruled out by the maintainer: the picture changes when the camera stops |

## Consequences

**Against 16 samples for each pixel**, Sponza in full light at 960 × 540 on an Apple M5, drawn by the engine itself. FLIP is the difference that an eye sees, so less is better. A rim is a pixel more than 8 of 255 outside the range of its true 3 × 3. Flicker is the change of the error from frame to frame, in steps of 255.

| Sharpness | Still: FLIP | Detail | Rims | Moving: FLIP | Detail | Flicker |
|---|---|---|---|---|---|---|
| 0 | 0.0356 | 63 % | 0 % | 0.0452 | 43 % | 8.1 |
| 0.25 | 0.0337 | 72 % | 0 % | 0.0433 | 48 % | 7.7 |
| 0.5 | 0.0332 | 86 % | 0.06 % | 0.0418 | 54 % | 7.3 |
| 0.75 | 0.0395 | 113 % | 1.2 % | 0.0431 | 69 % | 6.8 |
| 1 | 0.0651 | 178 % | 13 % | 0.0595 | 103 % | 7.9 |

In sunlight alone, the order is the same for a still picture: 0.0072 without, 0.0063 at 0.5 and 0.0095 at 1. While the camera moves, 0.75 is best there, with 0.0064. **0.5 is the value that we recommend.** The step from 0.75 to 1 is much larger than the others, because the part that is taken away is divided by what is left.

**The street of `vibe-benchmark stability`** at 0 and at 0.5, 1920 × 1080: the same number of jumps (0 still, 3 along the street, 0 in the turn), the same largest steps in the walk and the turn (26.0 and 2.1 of 255), and 0.6 and not 0.5 still. The mean change of a pixel in a frame grows by less than 0.004 of 255.

**Small lamps at night**, eight of them past which the camera turns fast: 14 and not 13 jumps, and the largest is 3.1 of 255 in both. Standing, driving ahead and turning slowly change nothing.

**Time** at 0.5 on an Apple M5, 2560 × 1440: tone mapping takes 0.60 and not 0.48 ms, and with local exposure 0.69 and not 0.56 ms. At 0 the shader reads nothing more. On an RTX 2080 SUPER, in a street under the sun at the same size, tone mapping takes 0.19 and not 0.13 ms, and with local exposure 0.21 and not 0.16 ms: 0.06 and 0.05 ms more, as the median of the differences of 200 pairs of frames in three rounds, with the clock of the card at 1995 MHz.

## Limits

- **It brings back contrast and not what is lost.** In motion, 0.5 brings the detail from 43 to 54 %.
- **It sees no difference between detail and flicker.** Where something thinner than a pixel flickers, the flicker gets stronger with it.
- **Above 0.75, edges get rims**, and the picture has more contrast in its detail than the truth.
- With fast smoothing or none the picture is not soft, and sharpening makes the steps of its edges clearer.
