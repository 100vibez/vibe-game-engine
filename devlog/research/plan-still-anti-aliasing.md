# Plan: is temporal anti-aliasing at rest close enough to 16 samples?

Issue #482. Written 2026-12-13.

**Status: proposed.** Merging the pull request that adds this file is the maintainer's acceptance.
Nothing is measured before that.

## The question

REQ-RND-021, criterion 1:

> A still picture is closer to one with 16 samples for each pixel than half the difference without
> anti-aliasing.

Written as a number: the error of temporal anti-aliasing (TAA), divided by the error without
anti-aliasing, is less than 0.5. Both errors are against the same picture with 16 samples.

It is the only criterion that keeps the requirement from `Verified`.

## What is known

The study of #290 found TAA further from the reference than no anti-aliasing, and named the
reference as the likely cause: it averaged after tone mapping, and TAA averages light before it.
Since #305, `vibe-reference still` averages the reference in light. Its first results:

| Scene | TAA | No anti-aliasing | TAA / none |
|---|---|---|---|
| `sun-plastic` | 0.0052 | 0.0118 | 0.44 |
| `point-light` | 0.0029 | 0.0058 | 0.50 |
| `occlusion-objects` | 0.0018 | 0.0029 | 0.62 |

So the study was right about the cause, and the criterion is still not met everywhere. The numbers
are from before later changes of the renderer, and only three scenes were measured.

What may be left is a choice and not a fault. TAA weighs a sample by its distance from the middle of
the pixel and also uses samples of the pixels around it, so its picture is a little softer than a
plain average of one pixel. The softness was chosen in #303 (`SAMPLE_FALLOFF` 3.0), because it
flickers less in motion. A sharper value helps this criterion and hurts motion.

## What is measured

Nothing is tuned during the measurement: one commit of `develop`, with the settings as they are.

| | |
|---|---|
| Compared | TAA after 64 frames, and one frame without anti-aliasing |
| Against | The same view drawn 4×4 larger without anti-aliasing, the light of each block of 16 averaged, before tone mapping |
| Error | Mean HDR-FLIP over the whole picture, as `vibe-reference still` prints it |
| Scenes | Every scene of `vibe-reference` without textures and with visible edges: `sun-metal`, `sun-plastic`, `point-light`, `occlusion-corner`, `occlusion-thin`, `occlusion-objects` |
| Left out | The two `furnace` scenes, where nothing can be seen by design, and the Sponza scenes, because a larger picture reads finer levels of the textures |
| Size | That of each scene: 640×160 or 640×360 |
| Machine | RTX 2080 Super, Vulkan. Both sides run on it, so the ratio is compared and no times are |
| Repeats | Two runs. They have to give the same numbers, or the plan stops and the reason is looked for |

**Second step, only if a ratio is 0.5 or more.** The reference is averaged once more from the same
large picture, with the weights that TAA uses (`temporal.wgsl`), instead of a plain average. This
shows how much of the error is the chosen softness. It needs a small addition to the `still`
command.

## What follows from each result

This is fixed before the numbers are known.

| Result | What is done |
|---|---|
| Every ratio is below 0.5 | Criterion 1 is met. It gets a test on these scenes, and REQ-RND-021 becomes `Verified` |
| A ratio is 0.5 or more, and below 0.5 against the reference with the weights of TAA | The rest is the softness chosen in #303. The maintainer decides between two ways: keep the softness and say in criterion 1 that the 16 samples are weighted as TAA weighs them, or keep the criterion and make TAA sharper, with the flicker that #303 measured |
| A ratio is 0.5 or more against both references | There is a fault in TAA, or an effect that the plan does not know. It gets an issue, and the requirement stays `Implemented` |

From the first results, the second row or the third is more likely than the first.

## What it does not answer

- Motion: criteria 3 and 4 have their own tests.
- Textures: no reference for them is agreed (see "There is no mip bias for jittered textures" in the
  [study](study-anti-aliasing.md)).
- How it compares with other engines.

## Cost

Some minutes of the GPU for the first step, and about half a day of work if the second is needed.
The results are added to this file.
