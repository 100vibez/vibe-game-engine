# ADR-0179: The lens of the camera is a pass before the smoothing, with exact discs for lamps

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-24 |
| Serves | [REQ-RND-099](../requirements/rendering/REQ-RND-099.md), issue #1343 |
| Supersedes | Nothing |

## Context

- The engine had no depth of field.
- The time limits were set before the first run: at 2560 × 1440 on an RTX 2080 SUPER, 0.35 ms for a street at f/2.8, 0.6 ms for a picture that is blurred everywhere, and nothing without a lens.
- The truth in all comparisons is the mean of 256 sharp pictures from points across the lens.

## Options considered

**How to blur.**

| Way | Why (not) |
|---|---|
| Gather in rings at half size, in two layers (chosen) | One pass for all shapes of blur. Known from [Jimenez 2014](../rendering/record-sources-e-l.md#jimenez2014) |
| Separable discs ([Garcia 2017](https://history.siggraph.org/wp-content/uploads/2022/09/2017-Talks-Garcia_Circular-Separable-Convolution-Depth-of-Field.pdf)) | The talk gives the side before the focus only its low quality filter |
| Summed tables (Hillesland and Skelton 2017) | 3 to 5 ms at 1080p on an RX 480 |
| Rays for hidden edges (Tan and others 2020) | They need the ray work of the engine first; a later step |

**How to make the discs of lamps.** The first prototype gathered them too, and filled the gaps between the samples from the pixels beside. As shown on the screen, its discs were 17 to 24 % too large, with a double ring. Now a pixel far brighter than its surroundings leaves the gather and is drawn as an exact disc. Heights in pixels of 1440, for four lamps:

| Truth | Filled gaps | Exact discs |
|---|---|---|
| 56 | 67 | 57 |
| 33 | 41 | 35 |
| 31 | 37 | 32 |
| 30 | 35 | 31 |

**Before or after the smoothing.** After it, the lamps have already lost light: four small ones kept 69, 42, 20 and 5 % of it, and their discs would be that much too dim. Before it, the smoothing also takes the mean of the samples of two frames. We feared trails. For a body that crosses, a walk and a turn, each picture was compared with the same place after a second at rest. The mean difference is smaller with the lens in each case, for example 0.64 to 0.76 steps of 255 against 1.7 to 2.1 for the walk.

## Decision

`CameraLens` is a component on the entity of the camera, beside `CameraExposure`. A project needs no switch.

1. **Numbers of a photographer.** `focus_distance` in metres and `aperture` as an f-number. The film is 24 mm high, and the focal length follows from the view. The aperture does not change the brightness.
2. **Focus on an entity.** `focus_on` takes its distance along the view. A change of it takes `pull_seconds`, evenly in 1 / distance, because blur grows with that.
3. **Limit.** A blur is at most 4 % of the height of the picture wide. A game may change that in code, up to 8 %.
4. **The pass `lens`** runs after the texts and before the smoothing, in compute:
   - Tiles of 16 pixels get their largest and smallest blur, then that of the tiles around them. Two lists name the tiles with work, so sharp parts cost almost nothing.
   - The picture is halved into what is behind the focus and what is before it.
   - Each layer is gathered in rings, 24 samples in a frame, or 48 without temporal smoothing. What is before the focus gets its own opacity and grows over what is behind.
   - Each half pixel with light far above its tile becomes one disc, drawn with instances and added.
   - Blur under about 2 pixels is made at full size.
5. **At most 32,768 discs.** From half of that number on, the discs hand their light to the gather bit by bit, and beyond it the gather has all of it. The number of the frame before decides.
6. **Text in the world writes its distance** when there is a lens. A text in front of everything gets the distance of the focus.
7. **Left out** in debug views, whose colours are values to be read, and in the free view of the editor.

## Consequences

**Time** of the pass at 2560 × 1440 (RTX 2080 SUPER, GPU timestamps, median of 60 readings, development build). The limits came first. The one for a picture that is blurred everywhere was missed; 0.65 was then accepted, because the lens is off by default and is meant for close-ups:

| | Limit | First result | Final result |
|---|---|---|---|
| Street, 60 degrees, f/2.8 | 0.35 ms | 0.56 ms | 0.35 ms |
| Blurred everywhere, 40 degrees, f/1.4 | 0.6 ms, missed | 0.89 ms | 0.65 ms, accepted |
| Lamps in the dark, f/1.4 | none | 0.70 ms, without the last copy | 0.49 ms |
| No lens | 0 ms | 0 ms | no pass |

- At 1920 × 1080 the first two take 0.22 and 0.41 ms.
- About 16,000 very large discs, which is the worst case for them, take 1.05 ms in all.
- The Apple M5 is not measured.
- **Memory:** 60 MB of pictures at 2560 × 1440, half of it for the finished picture. The allocator of the GPU gave back 64 MB when the lens was removed.
- **Discs** at 1080 and 1440 lines are 22.3 and 30.2 pixels wide where the formula gives 22.6 and 30.2. Five kinds of deliberate damage to the shaders each fail at least one test.
- **Lamps are steadier.** In a slow pan the light of a row of lamps varies by 0.21 %, and by 0.43 % without a lens.

## Limits

- **A wide view blurs almost nothing**, as with a real lens. At 60 degrees and f/2.8, focused at 5 m, far lamps get 2 pixels wide at 1440.
- **Glass and sprites have no distance**, so they are blurred as much as what is behind them. Sprites get a blur of their own in a second step of #1343.
- Mirrors and water are blurred by the distance of their surface, not of what they show.
- **Exact discs exist only behind the focus.** What is before it is gathered, so a thin bright thing near the camera, such as a lit post, shows faint bands, and its bright top edge comes out streaky. The truth is smooth there.
- **What a near thing hides is not known.** It is filled in with the light that is typical around it. Lamps do not count for that: at first they did, and a dark post beside a lamp got a brown half disc as large as the blur of the post.
- **The disc of a lamp that a near thing covers in part is drawn whole.** The truth cuts it along the edge of the thing. Beside a post, with the focus at 1.5, 1.8 and 3 m, its light in all is within 3 % of the truth, and only its shape is wrong. In another place of the prototype it had 1.28 times its light.
- **A disc that the edge of the picture cuts** is dimmer when its lamp is close to the edge: 0.85 of its light at the border. A lamp outside has no disc.
- **The picture at rest is a little less still.** At a close-up, 99 % of the pixels change by less than 1.7 steps of 255 from frame to frame, and by less than 1.0 without a lens. It comes from turning the samples between two frames. Fixed samples give 1.1, but then a bright sign shows several times. In the whole picture fewer pixels change by more than 4 steps than without a lens. This was accepted after looking at films. These numbers, and those of the two limits above, come from the prototype; the pictures of both are equally close to the truth.
- **When the bright pixels pass the most discs**, a disc can get about 5 % darker in the middle, over several frames.
- Not in this: shaped or squeezed discs, errors of a lens, motion blur, finding the focus from the middle of the picture.
- **Read:** the slides and notes on depth of field of Jimenez 2014, [AMD's description](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/depth-of-field/) of its depth of field 1.1 (the formula and a limit in parts of the height), Garcia 2017, Hillesland and Skelton 2017, Tan and others 2020, and the parts on the circle of confusion in "Physically Based Rendering", 4th edition. **Not read:** Abadie 2018, Kawase 2015, Potmesil and Chakravarty 1982, which could not be opened.
