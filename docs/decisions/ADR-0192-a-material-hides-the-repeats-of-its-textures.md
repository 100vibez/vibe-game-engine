# ADR-0192: A material hides the repeats of its textures

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1527 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-085](../requirements/rendering/REQ-RND-085.md), issue #765 |
| Supersedes | Nothing |

## Context

- On a long wall the same stain comes back every metre. A larger scale makes the grain larger too.
- The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-texture-repeats.md) compared two ways on a prototype. The maintainer accepted candidate A on 22 December 2026: a grid of triangles with an offset for each corner, and weights to the power 8.
- The [review of the state of the art](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/review-texture-repeats-and-decals.md) kept it, and asked for one comparison: weights that also depend on what the textures show.

## Decision

**The setting.** `Material::hide_repeats`, off by default, "Hide Repeats" in the Inspector.

**How a texture is read with it:**

- A grid of triangles lies over the texture coordinates, 2√3 of them along one repeat. Each corner has its own offset into the textures, a hash of its place in whole numbers.
- A pixel mixes the copies of the three corners around it. The weight of each is its share in the triangle to the power 8. Then 1/64 is taken off each weight, and what is left is brought back to a sum of 1. A corner with less than that is not read. Its weight reaches 0 where its copy ends, so no line shows there.
- All five textures use the same offsets and weights, computed once for a pixel.
- Smaller versions are chosen from the coordinates before the offsets, so nothing jumps at an edge of the grid.
- Normals are mixed as slopes.

**Materials without it do not pay.** Reading the textures is a shader file of its own in two versions, `material_reads.wgsl` and `material_reads_varied.wgsl`. Materials with the option have their own pipelines in the G-buffer pass, the forward pass and the capture of reflection probes. These are made when the first such object is drawn, so a project that never uses the option makes none.

**Where it has no effect.** The CPU decides for each object: the material is opaque, has no `alpha_cutoff`, and all of its textures are loaded, repeat, are filtered and have smaller versions. Otherwise the object is drawn with the ordinary pipeline.

**What changes for users of `vibe-renderer`:** the field `Material::hide_repeats`, the field `DrawObject::hides_repeats`, the type `objects::Drawing` (which sides are drawn, and whether the repeats are hidden), the entry `SurfaceEntry::ForwardHidingRepeats`, and `PbrPipeline::variant`, which takes a `Drawing` in place of a `bool`.

## Weights by content: measured, and left out

The brighter copy is put in front where copies meet, in three strengths. The measure and its bar were fixed before the run:

- **EDGE** is the mean step of brightness between neighbouring pixels where copies meet (the largest weight is under 0.75, on 12 % of the surface), divided by the same where one copy stands alone (over 0.99). At 1, nothing is lost where copies meet.
- **The bar:** at least 0.05 more on three of four textures, with the mean brightness within 0.02.

On a flat wall, one pixel for each texel, over six places:

| Texture | Off (control) | Plain weights | Content, strength 2 | 4 | 8 |
|---|---|---|---|---|---|
| Rock | 0.99 | 0.76 | 0.95 | 1.06 | 1.11 |
| Grass | 1.05 | 0.85 | 0.95 | 1.05 | 1.21 |
| Plaster | 1.01 | 0.76 | 0.73 | 0.70 | 0.68 |
| Concrete | 1.00 | 0.77 | 0.76 | 0.76 | 0.79 |

They gain on two textures of four, and lose on plaster, which the option is mostly for. So the plain weights stay, and there is no second setting. This is not the comparison that the review asked for, which was how visible the edges of the grid are in motion. The content weights were not tried in motion. With the plain weights no edge was seen there ([below](#in-motion)).

With the plain weights the mean brightness moves by at most 0.002. In this view 0.89 to 0.93 of the contrast is left. That is less than in a game: with the option off every pixel lies exactly on a texel here, and copies with an offset lie between texels, which softens them.

## Highlights on a lit wall

Mixed normals are flatter where copies meet, so a highlight could differ there. Measured on a grey wall with the normal map of rock, plaster and concrete, at a roughness of 0.9 and 0.3, in grazing and in steep light, at a scale at which no pixel lies on a texel:

| | Result |
|---|---|
| Mean light, on against off | -0.5 to +0.2 % |
| Light where copies meet, against one copy alone | 0.990 to 1.010, and 0.995 to 1.017 with the option off |
| Contrast that is left, whole wall | 0.94 to 1.00 |
| Contrast that is left, one copy alone | 0.97 to 1.02 |
| Contrast that is left where copies meet | 0.61 to 0.87 |

So no highlight gets brighter or darker as a whole. What is lost is fine relief where copies meet.

## In motion

`vibe-benchmark stability` walked over each surface for 240 frames at 1920 × 1080, with the option off and on. The numbers are steps of 255 between two frames, with the motion of the camera taken out:

| Walk | Pixels, off | on | Worst hundredth of the parts, off | on | Jumps, off | on |
|---|---|---|---|---|---|---|
| Rock floor, 1.4 m/s | 1.580 | 1.535 | 0.098 | 0.148 | 0 | 0 |
| Plaster wall, 1.4 m/s | 0.425 | 0.415 | 0.144 | 0.145 | 1 | 1 |
| Concrete road, 14 m/s | 0.349 | 0.345 | 0.848 | 0.840 | 0 | 0 |
| Wet floor, 1.4 m/s | 0.682 | 0.713 | 0.142 | 0.236 | 0 | 0 |
| Tiled floor, 1.4 m/s | 0.903 | 0.905 | 0.078 | 0.178 | 0 | 0 |
| Tiled wall, 1.4 m/s | 0.837 | 0.812 | 0.163 | 0.153 | 2 | 1 |

- No edge of the grid jumps. The jumps are the same single parts of the picture with the option off.
- On the three floors the worst parts, far away near the horizon, change a little more. It stays under a quarter of one step.
- The tiles are there to show what the option is not for: their joints do not meet any more, and the band of dirt on the wall breaks into patches.

The content weights above, these walks and the times below were measured before the last change of the weights, when a corner under 1/64 was left out and nothing was taken off the others. The same corners are read since then. The plain weights and the lit wall were measured again after it.

## Cost

**Reads.** With the option, a pixel reads each texture once on 61 % of the surface, twice on 34 % and three times on 5 %. That is 1.44 reads for each texture and 7.2 for five, in place of 5, and never more than 15. The grid and the three offsets are computed once. It is the same in the G-buffer pass and in the forward pass. No binding, texture or byte is added.

**Time on an Apple M5.** Whole frames by the clock, because the times of passes overlap there. One plane with five textures fills the picture, which is the worst case. Medians of 12 pairs of 40 frames, in turns:

| More with the option | Deferred, compressed | Deferred, uncompressed | Forward, compressed | Forward, uncompressed |
|---|---|---|---|---|
| 1920 × 1080 | 0.63 ms | 0.67 ms | 0.44 ms | 0.56 ms |
| 2560 × 1440 | 1.15 ms | 1.21 ms | 0.79 ms | 0.97 ms |
| 3840 × 2160 | 2.87 ms | 2.95 ms | 1.92 ms | 2.01 ms |

**Time on an RTX 2080 SUPER.** The same scene. GPU time of the pass that draws the surface, which is what REQ-RND-085 limits, from two runs of the program:

| More with the option | Deferred, compressed | Deferred, uncompressed | Forward, compressed | Forward, uncompressed | Limit |
|---|---|---|---|---|---|
| 1920 × 1080 | 0.33, 0.36 ms | 0.42, 0.47 ms | 0.34, 0.40 ms | 0.37, 0.33 ms | 0.5 ms |
| 2560 × 1440 | 0.56, 0.57 ms | 0.57, 0.46 ms | 0.50, 0.60 ms | 0.37, 0.40 ms | none |
| 3840 × 2160 | 0.67, 0.68 ms | 0.93, 0.93 ms | 0.65, 0.60 ms | 0.75, 0.75 ms | 2.0 ms |

- Whole frames take 0.00 to 0.18 ms more at 1080, 0.23 to 0.56 at 1440 and 0.60 to 0.88 at 2160.
- The card changes its speed with the load, and these runs had it at a high level: the ordinary plane at 1080 took 0.22 to 0.30 ms, and up to 0.40 ms in a program with a lighter load. The limits are for the full clock under steady load.

**The clock, the lower level and the limit of 1 %** (RTX 2080 SUPER, 27 December). The scene of the tables above was not kept (#1528), so this one was built anew: a floor with five textures of 512 pixels that fills the picture, seen from 1.7 m above it. The numbers do not compare one by one with the table above. The median of the differences of 200 pairs of frames, taken in turn, three rounds, at 923a68ee:

| More with the option | Deferred, compressed | Deferred, uncompressed | Forward, compressed | Forward, uncompressed | Clock of the card | Limit |
|---|---|---|---|---|---|---|
| 1920 × 1080 | 0.25 ms | 0.25 ms | 0.20 ms | 0.21 to 0.22 ms | 1980 to 1995 MHz | 0.5 ms |
| 2560 × 1440 | 0.36 ms | 0.36 ms | 0.31 ms | 0.32 ms | 1965 to 1980 MHz | none |
| 3840 × 2160 | 0.51 to 0.52 ms | 0.58 to 0.60 ms | 0.47 ms | 0.47 ms | 1890 to 1965 MHz | 2.0 ms |

- **Both limits hold at the full clock.** Frames that follow one another without a pause keep the card at 1890 to 1995 MHz.
- **At the lower level a pass takes up to five times as long.** With a pause of 14 ms before each pair of frames, the card falls to 405 to 705 MHz at 1080 and to 915 to 1245 MHz at 2160. The option then adds 0.65 to 0.92 ms at 1080, 0.93 to 1.09 ms at 1440 and 0.84 to 1.00 ms at 2160, and the floor without it takes 0.54 to 0.55 ms in the G-buffer at 1080, where it takes 0.18 to 0.22 ms at the full clock. The limit of 0.5 ms is not for this level: the card slows down because the frame leaves it time.
- **A material without the option costs nothing that can be measured.** The pass that draws the floor, with the shader before the option (1e3679df) and with the shipped one (cc20da5c), six rounds each in turns: between 1.7 % less and 0.9 % more over the twelve cases, and at most 0.9 % more at 1080 (0.227 against 0.225 ms, deferred and uncompressed) and 0.1 % more at 2160. Two rounds of one shader differ by as much. The limit of 1 % holds.

## Limits

- **Fine detail is softer where copies meet:** about a quarter of the sharpness is gone there (EDGE above).
- **Lines break.** Bricks, tiles, planks and long veins do not meet across copies. The option is off by default for that reason.
- **Each object has a grid of its own.** Two objects whose textures ran on from one to the other show a cut at the joint, and equal objects show the same pattern.
- Models with the materials of their file do not have the setting.
- The view "Unlit" of the editor, the light that bounces and rays show the textures with their repeats.
- When a developer changes a shader while the program runs, a pipeline for this option that is made afterwards has the shader of the program, not the changed one.
