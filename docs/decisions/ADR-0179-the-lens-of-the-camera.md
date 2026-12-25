# ADR-0179: The lens of the camera is a pass before the smoothing, with exact discs for lamps

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1352 on 2026-12-25 |
| Date | 2026-12-24 |
| Serves | [REQ-RND-099](../requirements/rendering/REQ-RND-099.md), [REQ-RND-100](../requirements/rendering/REQ-RND-100.md), issue #1343 |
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

**Sprites.** They are transparent and write no depth. The lens cannot know how far they are.

| Way | Why (not) |
|---|---|
| Draw each sprite blurred, after the lens (chosen) | Each has its own distance, and a small one needs a single read of its picture |
| Give them a depth for the lens | A pixel has one distance, but shows a flake and the wall behind it |
| A layer of their own through the lens | It costs the whole pass once more, and flakes at different distances still share a pixel |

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
5. **At most 32,768 discs.** From half of that number on, fewer and fewer bright pixels become discs, and beyond it the gather has the light of all of them ([below](#fewer-discs-and-not-dimmer-ones-1388)). The number of the frame before decides.
6. **Text in the world writes its distance** when there is a lens. A text in front of everything writes the nearest depth, which the lens leaves sharp.
7. **Left out** in debug views, whose colours are values to be read, and in the free view of the editor.

8. **Sprites are drawn after the lens**, each with the blur of its own distance:
   - The quad grows by the blur. A pixel gets the mean of the sprite over the disc. A sprite smaller than its blur is read in 1 to 9 places, a larger one in 8 to 24 places of the disc.
   - A blur may be three times as wide as that of other things, 12 % of the height. A sprite is drawn and not gathered, so a wide blur has no gaps.
   - The motion for the smoothing is a second draw. A sprite whose blur leaves it less than a fifth of cover is a veil: it has no motion, and what is behind it keeps its own. The vertex shader tells that from the sizes, so veils cost no pixels there.
   - The shader of a frame without a lens is as it was.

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

**Sprites** (the pass `sprites`, same card and method). The limit was 0.1 ms for 420 flakes at 2560 × 1440:

| 420 flakes, focus 1.8 m, f/1.4 | Without a lens | First prototype | Final result |
|---|---|---|---|
| Plain colour | 0.035 ms | 0.335 ms | 0.08 ms |
| With a picture | 0.068 ms | not measured | 0.098 ms |

- At 1920 × 1080 they take 0.056 and 0.068 ms.
- They keep their light within 0.3 %. In falling snow at most 1.8 % of the light is where no flake is, and 3.9 % is missing.
- **When a sprite is a veil** was first told pixel by pixel. Then a moving sprite of thin lines, a little out of focus, had 21 % of its light in the wrong place. Told from the size of the sprite, it has 3 %.

## A near thing cuts the discs behind it (#1346)

At first a disc was drawn whole, also behind a near post. Each place of a disc is the lamp as one point of the lens sees it, so a near thing hides some places and not others.

- **How.** A pixel of a disc reads what is near at its own place, moved by its place in the disc times the blur of the near thing. That blur is the largest around the tile. A second look with the blur found there gave nothing that could be measured, so it is not in. Tiles with nothing near skip all of it.
- **No double dimming.** The near layer is laid over the disc afterwards, by how much it covers. The disc is divided by that first, because a lamp is either hidden or not.
- **What a lamp leaves in the gather is not cut,** so now it leaves only the darkest light of its tile, not the limit above which it is a disc. The mean of the tile was tried, but beside a post the lamp itself fills most of the tile, and a brown ghost stayed.
- **Light counted twice.** In a half pixel that a near thing covers in part, a share of the lamp stayed in the gather although the disc had it. That was a fault before this change too.

Difference to the truth, as the mean of a crop around the lamp, in steps of 255. Focus at 1.5, 1.8 and 3 m, f/1.4:

| | 1.5 m | 1.8 m | 3 m |
|---|---|---|---|
| Whole disc | 5.53 | 4.43 | 2.41 |
| Cut disc | 1.72 | 1.32 | 1.14 |
| Light in all, of the truth | 0.997 | 0.972 | 1.016 |

- **Small discs were too bright.** The pixels of a disc of one or two half pixels do not have the area of its circle, so lamps side by side got up to 1.18 times as bright as they are, with or without a near thing. Below a radius of 4 the pixels are now counted. 1.034 is left, from discs that are not centred on a pixel.
- **The brightest light.** The division by the cover can write a disc up to 16 times as bright as its lamp, and discs add up, so the target can go past 65504. The card used here stops there; another may give infinite light. `combine` therefore bounds what it reads. With infinite light put in on purpose, every pixel stayed a number; without the bound, 2,500 to 4,800 of 518,400 did not.
- **Motion.** In a walk past a pole at 1 mm for each frame, the cut moves. The change between frames, at the worst thousandth of the pixels, is 145 steps with whole discs, 237 with cut ones and 415 in the truth, which has no smoothing.
- **Time.** At 2560 × 1440, old and new measured in turn three times: a street 0.352 to 0.354 ms before and 0.354 after, all blurred 0.666 to 0.668 and 0.665 to 0.672, lamps 0.499 to 0.502 and 0.503. Counting the pixels of small discs came after that and adds 0.012 ms to lamps with small discs (0.524 to 0.536), and nothing that shows elsewhere. The limits were 0.35 and 0.65 ms, and the small excess was accepted.
- **Other pictures.** A garden by day without lamps has the same bytes. Around lamps the picture changes a little also where nothing is near, because more of their light goes to the disc.

## Fewer discs, and not dimmer ones (#1388)

At first every disc got less light while the number of bright pixels neared the limit. A test found 4.6 % less light just before the limit than after it, on an Apple M5 and on the software driver of CI, and not on an RTX 2080 SUPER.

**The cause is the sum in 16-bit floats.** Where many discs overlap, the target already has a light of 17, and there the steps of such a float are 0.016. A disc with 15 % of its light adds 0.029, which is 1.87 steps. A GPU that cuts the rest off adds one step and loses light. One that rounds adds two and gains some. The M5 cuts: of a light that is added 200 times, apart from the lens, 96 % is there, and with 32-bit floats all of it. The software driver loses the same light as the M5 in the table below, and the RTX gains some, so they most likely cut and round. That was not measured apart from the lens.

**Now each bright pixel has a fixed turn**, from its place in the picture. When only a part of the pixels can become discs, those with the lowest turns do, with all of their light, and the gather has the others. One in twenty is between the two, so that no disc appears at once.

Light that is kept, of rows of lamps in the dark. About 0.25 % of it is cut by the edge of the picture:

| Rows | Part that is discs | RTX, before | M5, before | Software driver, before | M5, now |
|---|---|---|---|---|---|
| 9 | nearly all | 0.991 | 0.975 | 0.975 | 0.974 |
| 12 | 64 % | 0.998 | 0.962 | 0.961 | 0.975 |
| 15 | 15 % | 1.013 | 0.952 | 0.951 | 0.987 |
| 18 | none | 0.995 | 0.995 | 0.995 | 0.995 |

- **In motion** it is no less steady. With 14,400 small lamps in a slow turn, under temporal smoothing, a part of 24 pixels changes by 38 % of the mean light from frame to frame, and by 40 % before.
- **A single bright lamp** that moves by a quarter of a pixel in each frame crosses pixels with other turns, so it changes between disc and gather while only a part of the pixels becomes discs. Largest change of its light from one frame to the next, under temporal smoothing on the M5, with 11, 13 and 15 rows: a lamp of 6 pixels 6, 7 and 10 % (10, 9 and 9 % before), a lamp of 2 pixels 32, 30 and 18 % (26, 18 and 17 % before). The small one is no less steady than where every pixel has its disc: 31 %.
- **Time:** whole frames at 2560 × 1440 on the M5, medians of three runs each. With 12 rows, where discs overlap most, they take 3.07 to 3.17 ms, and 3.63 to 3.71 ms before. With 2 and with 15 rows nothing can be told apart (3.12 to 3.33 and 3.13 to 3.21 ms, 3.04 to 3.14 and 3.03 to 3.17 ms).
- **Not chosen:** a target of 32-bit floats. It loses nothing, but takes twice the memory, and not every device can add into one.

**Other passes that add light into 16-bit floats.** The same can happen wherever a GPU adds many small parts to something bright and cuts the rest off:

- **Sprites, texts in the world and transparent things** are laid over each other, and each covers a part of what is behind it. The loss does not grow with every layer, because the covered part takes the older loss with it. Measured on the M5 with a light of 1.7 over a tenth of it: 100 layers that cover 2 % each have 98.7 % of the true light, and 200 layers of 1 % have 97.2 %. With 50 layers it is about 99 %.
- **Bloom** adds one level to the next, so there are only a few sums.
- **Reflections** are laid over the picture once.
- **Lit air** is added up in the shader, in 32-bit floats, and not by blending. There is no other pass for particles.

None of them loses light that shows, so nothing else changes.

## Limits

- **A wide view blurs almost nothing**, as with a real lens. At 60 degrees and f/2.8, focused at 5 m, far lamps get 2 pixels wide at 1440.
- **Glass has no distance**, so it is blurred as much as what is behind it.
- **Blurred sprites that touch show a seam.** Each is soft at its own edge, so a quarter of what is behind shows where two of them meet. This also holds for the tiles of a layer out of focus.
- **A sprite is cut sharply by a solid thing before it**, also where that thing is soft.
- **With a lens, a sprite covers a text behind it.** Without one, texts are drawn over all sprites.
- Mirrors and water are blurred by the distance of their surface, not of what they show.
- **Exact discs exist only behind the focus.** What is before it is gathered, so a thin bright thing near the camera, such as a lit post, shows faint bands, and its bright top edge comes out streaky. The truth is smooth there.
- **What a near thing hides is not known.** It is filled in with the light that is typical around it. Lamps do not count for that: at first they did, and a dark post beside a lamp got a brown half disc as large as the blur of the post.
- **A lamp that the sharp picture does not show has no disc.** When a thin pole or a wire stands exactly before a lamp, the lens is wider than the thing and should still see the lamp. The engine has only the sharp picture, so the whole disc goes out: 0.05 of light where the truth has 8.9. In a slow walk past a pole of 4 mm it is under half for about 5 frames, a blink. Standing still, it stays dark (#1348). A lamp that is hidden in part is dimmer by that part.
- **Where two near things at different distances stand before one lamp,** the cut takes the blur of the nearer one for both. In a scene made for it, the mean difference to the truth is 0.555 of 255, against 0.546 with whole discs.
- **A disc that the edge of the picture cuts** is dimmer when its lamp is close to the edge: 0.85 of its light at the border. A lamp outside has no disc.
- **The picture at rest is a little less still.** At a close-up, 99 % of the pixels change by less than 1.7 steps of 255 from frame to frame, and by less than 1.0 without a lens. It comes from turning the samples between two frames. Fixed samples give 1.1, but then a bright sign shows several times. In the whole picture fewer pixels change by more than 4 steps than without a lens. This was accepted after looking at films. These numbers, and those of the two limits above, come from the prototype; the pictures of both are equally close to the truth.
- **When the bright pixels pass the most discs**, a disc can get up to 2.6 % darker in the middle, over several frames, on a GPU that cuts sums off. Until #1388 it was about 5 %.
- Not in this: shaped or squeezed discs, errors of a lens, motion blur, finding the focus from the middle of the picture.
- **Read:** the slides and notes on depth of field of Jimenez 2014, [AMD's description](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/depth-of-field/) of its depth of field 1.1 (the formula and a limit in parts of the height), Garcia 2017, Hillesland and Skelton 2017, Tan and others 2020, and the parts on the circle of confusion in "Physically Based Rendering", 4th edition. **Not read:** Abadie 2018, Kawase 2015, Potmesil and Chakravarty 1982, which could not be opened.
