# ADR-0180: Film grain from a small tile, and the vignette of a lens

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1352 on 2026-12-25 |
| Date | 2026-12-24 |
| Serves | [REQ-RND-101](../requirements/rendering/REQ-RND-101.md), issue #1351 |
| Supersedes | Nothing |

## Context

- The picture had no film grain and no vignette.
- The budget was set before the work: 0.03 ms for both at 2560 × 1440 on an RTX 2080 SUPER, nothing when they are off, and 0.3 MB.
- Three passes can be the last one of a frame: tone mapping, fast smoothing, and the copy after a feature of the game.

## Options considered

**Where the numbers of the grain come from.**

- *Random numbers for each pixel in the shader* have no size: a grain is one pixel, so it is finer on a larger display. Softening them in the shader takes many samples.
- *A simulation of the crystals of a film* was not tried. We read only the summary of a recent one ([Zhang and others 2023](https://history.siggraph.org/?p=132288)).
- *A small tile of softened random numbers, read in blocks from random places* is how a video format stores grain ([Norkin and Birkbeck 2018](https://norkin.org/research/film_grain/)). Chosen.

**How the tile fits the height of the picture.** A tile that is stretched with a filter has more grain where a pixel falls on a texel and less between two, which shows as a grid. We make the tile for the height and read one texel for each pixel.

**Who makes the tile.** On the processor in one piece it takes 0.7 ms at usual sizes and 2 ms at the largest, in a release build. That is too much for one frame of a game. A thread would do, but a browser build has none. A compute shader would do too, and needs one more pipeline. In four steps, one for each frame, no step takes longer than 0.42 ms at usual sizes. Chosen.

**Where the grain is added.** Before the tone curve the curve would change it, and fast smoothing would soften it. It is added by the last pass, whichever that is.

## Decision

`SceneFilm` is a setting that an entity carries, as `FogSettings` is: `grain`, `grain_size` and `vignette`. The project needs no switch.

**The tile** has 256 × 256 texels with three independent values, 0.25 MB. The values are random numbers softened by a bell whose spread is half a grain. A grain of size 1 is one line of a picture with 1080 lines.

**Reading it.** The picture is cut into blocks of 128 pixels. Each reads the tile from a random place, by chance mirrored. In its first pixels a block goes over from its neighbours, with weights whose squares add up to 1, so that the spread stays the same. The pattern changes 24 times a second, as the pictures of a film do.

**Strength.** The grain is added to the root of the light, which is close to what the display stores. It is strongest in the middle, `v · (1 − v)`, and falls faster near black. **This curve is our choice, by eye. It is not measured from a film.** Red, green and blue share most of the grain, so it is nearly grey.

**The vignette** is the natural one of a simple lens: the light falls with the fourth power of the cosine of the angle ([Vignetting](https://en.wikipedia.org/wiki/Vignetting)). It works on the light, after the exposure and before the grading, so it turns no hue. A wide view has a stronger one.

**Off.** Each part is a piece of shader that is left out. Without them the shader is the old one.

## What follows from it

| Case | What happens |
|---|---|
| Render scale below 1 | The grain belongs to the pixels of the display, and stays as fine |
| The view of the editor | The size of a grain follows the height of the view, not of the whole window |
| A paused game | The pattern depends on the time of the picture alone, and stands when that stands. The engine has no pause for it: behind a menu the grain goes on, as the waves of water do |
| A still view of the editor | It is drawn once and then rests, and so does the pattern |
| The height changes | The old tile stays until the new one is done, four frames after the last change |
| Debug views | They have neither, because their colours are values to be read |
| Menus and texts on the screen | They are drawn later, and have neither |
| `Smoothing::FixedView` | Both cover the whole display, with the border around the picture |

## Consequences

**Time** of the last passes at 2560 × 1440 (RTX 2080 SUPER, GPU timestamps, median of 60 frames, a garden in the sun):

| | Without fast smoothing | With it |
|---|---|---|
| Before this change | 0.066 ms | 0.159 ms |
| Off | 0.066 ms | 0.159 ms |
| Vignette 0.3 | 0.067 ms | |
| Grain 0.25 | 0.086 ms | |
| Both | 0.088 ms (+0.022) | 0.183 ms (+0.024) |
| Both, grain size 2 | 0.092 ms (+0.026) | 0.189 ms (+0.030) |

- Off, a garden and a dark wall have the same bytes as before.
- Reading the grain before everything else in the shader costs a third of reading it where it is used. We measured this and do not know why.
- The first use, or the first change between on and off, makes a pipeline and the whole tile in one frame.

**The four steps of a tile**, in a release build on the processor of the same computer:

| Width of a grain | Longest step |
|---|---|
| 1 pixel (size 1 at 1080 lines) | 0.21 ms |
| 2.7 pixels (size 2 at 1440 lines) | 0.30 ms |
| 4 pixels | 0.42 ms |
| 8 pixels (size 4 at 2160 lines) | 0.77 ms |

These are the usual times of several runs. When the processor ran at a lower speed, all steps took about a third longer, and the longest one 1.04 ms.

## Limits

- **A vignette without grain makes rings on a plain dark sky.** The display has only 255 steps, and the slow fall of the light shows them. A little grain hides them. Since [ADR-0188](ADR-0188-noise-before-the-rounding.md) the picture gets noise before it is rounded, and the rings are gone without grain too.
- **Full strength is far more than a game needs.** Good values begin at about 0.1.
- The grain brightens the light of dark greys by up to 4 % at full strength and by less than 1 % at 0.25. The mean of what the display shows stays.
- Grains wider than 8 pixels, on displays with more than 2160 lines, take longer than 1 ms in two of the four steps.
- Video that is sent over a network loses fine grain, or needs more data.
- The Apple M5 is not measured.
- **Not read:** Newson and others (2017) on the simulation of grain, and the full text of Zhang and others (2023). Norkin and Birkbeck (2018) was read in part.
- Not in this: dust, scratches, a vignette of another shape or colour, and grain measured from a film.

## Amendment of 2026-12-26 (issue #1452): the grain is added before the one rounding

The grain belongs to the pass that writes the display, as before. With fast smoothing, or with a feature of a game after tone mapping, that pass used to read a picture that tone mapping had already rounded to 8 bits, so the grain was added to whole steps and rounded again without noise. Now the picture between the two passes is light in floats, and the last pass adds the grain, then the noise of [ADR-0188](ADR-0188-noise-before-the-rounding.md), and rounds once. The amendment of that record has the rule, the measurements, the cost and the options that were not taken.

- A grained picture without edges is the same with fast smoothing and without ([REQ-RND-101](../requirements/rendering/REQ-RND-101.md), criterion 10).
- The grain is always added to the root of the light. The second way, for a pass that read encoded values on a target that does not encode on write, is gone with that case.
- The times of the table above with fast smoothing are from before this amendment; ADR-0188 has the new ones.
