# Plan: is temporal anti-aliasing at rest close enough to 16 samples?

Issue #482. Written 2026-12-13.

**Status: accepted** with the merge of #556, and measured on 2026-12-13. The [results](#results) are
at the end. The plan above them is as it was accepted.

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

## Results

Measured on 2026-12-13 at commit 2455b9b, on an RTX 2080 Super with driver 615.78.08. Both runs of
each step gave the same numbers.

HDR-FLIP of TAA and of no anti-aliasing, and the first divided by the second. The limit is 0.5.

| Scene | TAA | No anti-aliasing | Ratio, plain average | Ratio, weights of TAA |
|---|---|---|---|---|
| `sun-metal` | 0.007652 | 0.013155 | 0.58 | 0.20 |
| `sun-plastic` | 0.007433 | 0.011762 | 0.63 | 0.22 |
| `point-light` | 0.004614 | 0.005761 | 0.80 | 0.25 |
| `occlusion-corner` | 0.000841 | 0.000468 | 1.80 | 1.62 |
| `occlusion-thin` | 0.000064 | 0.000032 | 1.98 | 1.50 |
| `occlusion-objects` | 0.001812 | 0.002939 | 0.62 | 0.35 |

The first three columns of numbers are the first step, against the plain average. The last is the
second step. Its reference has both weights of `temporal.wgsl`: the distance from the middle of the
pixel, and less weight for very bright samples. With the distance alone, the ratios are 0.35, 0.39,
0.29, 1.59, 1.47 and 0.72.

### What follows

**No scene meets criterion 1 as it is written.** Two rows of the table of results apply.

**Four scenes: the choice of weights.** `sun-metal`, `sun-plastic`, `point-light` and
`occlusion-objects` are below 0.5 against the reference with the weights of TAA. The maintainer
decides between the two ways of the second row.

**Two scenes: a fault.** `occlusion-corner` and `occlusion-thin` are above 0.5 against every
reference. Their error is not at edges. It is an even darkening of flat surfaces by half a step of a
16-bit float: the last write of TAA cuts the value off and does not round it. With half a step added
as an experiment, the error of `occlusion-corner` falls from 0.000841 to 0.000223. It is issue #575.
Nobody can see it, and these two scenes show it only because they have hardly any edges in view. In
that respect the choice of `occlusion-thin` was wrong: its bars have the colour of the wall.

The same experiment in all scenes:

| Scene | Ratio, plain average | Ratio, weights of TAA |
|---|---|---|
| `sun-metal` | 0.55 | 0.17 |
| `sun-plastic` | 0.57 | 0.17 |
| `point-light` | 0.71 | 0.18 |
| `occlusion-corner` | 0.48 | 0.22 |
| `occlusion-thin` | 0.50 | 0.67 |
| `occlusion-objects` | 0.47 | 0.19 |

So with #575 repaired, the choice between the two ways is still needed.

**#575 is repaired since.** The shader now rounds to the closest 16-bit float itself. Measured again on
the same machine, all six scenes have the numbers of the experiment.

### The first results were those of other weights

The table under "What is known" has 0.44 for `sun-plastic` and 0.50 for `point-light`. With the
weight from before #303 (`SAMPLE_FALLOFF` 5.0), today's code gives the same numbers again: 0.44, 0.50
and 0.62. So #305 was measured without #303, although it was merged after it. TAA did not get worse
by accident since then. The difference is the price of #303 at rest: the error of `sun-plastic` went
from 0.0052 to 0.0074, and the flicker in motion fell by 9%.

Sharper weights alone are not enough for the second way: with 5.0, `point-light` is at 0.50 and
`occlusion-objects` at 0.62.

### Recommendation

Keep the softness, and say in criterion 1 that the 16 samples are weighted as TAA weighs them. The
softness was chosen for motion, where a game spends its time, and against that reference TAA is
three to five times as close as no anti-aliasing in the scenes with edges. With #575 repaired, what is
left is to give criterion 1 a test on the scenes with edges: all but `occlusion-thin`.

### Decision

The maintainer took the recommendation on 2026-12-13. Criterion 1 names the weights, has its test in
`tools/reference/src/still.rs`, and REQ-RND-021 is `Verified`.
