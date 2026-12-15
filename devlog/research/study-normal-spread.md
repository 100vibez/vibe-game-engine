# Study: The spread of a normal map's directions

| Field | Value |
|---|---|
| State | Compared in two rounds. Candidate 5 was chosen (ADR-0075), but could not be stored within REQ-RND-025. The maintainer then chose the way of the large commercial renderers, which is candidate 1 with curvature on screen: ADR-0098, REQ-RND-057. Built and measured on the engine (#759), see the last section |
| Started | 2026-12-14, issue #759 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |

## Question

A bumpy and smooth surface looks rough from far away, because each of its bumps reflects the sun to another place. How does the engine keep that look when the bumps are smaller than a pixel?

## Today

- `crates/vibe-assets/src/gpu_texture/mipmaps.rs` adds four directions for each texel of a smaller size, and makes the sum length 1. How far the four were apart is lost.
- `gbuffer.wgsl` and `surface/forward.wgsl` take the roughness from the material and its texture. Neither knows about the directions that were lost, or about how the normal changes from one pixel to the next.

### The fault in numbers

`cargo run --release -p vibe-reference -- highlights` draws a black panel with a normal map, which faces the camera under a sun. All light in the picture is the highlight.

| | |
|---|---|
| Bumps | 64 waves of 5 to 32 texels, in all directions. "Slope" is the root of the mean square of their slope |
| Distance | The texels of the map along each side of a pixel, 0.25 (close by) to 16 |
| Compared | One sample for each pixel, without anti-aliasing |
| Against | 32×32 to 128×128 samples for each pixel, which read the full normal map. Their light is averaged before tone mapping |
| Frames | Four, in which the camera moves by one pixel. The numbers are their mean |
| Flicker | How much a pixel changes over the four frames (standard deviation), as a part of the mean light. The reference has some too, because the bumps move through the pixels |
| Machine | RTX 2080 Super, driver 615.78.08, Vulkan, on `9df1747c`. Two runs gave the same numbers |

| Roughness | Slope | Texels | Brightness | Brightest | Difference | FLIP | Flicker | Flicker of the reference |
|---|---|---|---|---|---|---|---|---|
| 0.1 | 0.05 | 0.25 | 1.00 | 1.04 | 0.036 | 0.0091 | 0.210 | 0.198 |
| 0.1 | 0.05 | 1 | 0.99 | 1.31 | 0.348 | 0.0526 | 0.479 | 0.317 |
| 0.1 | 0.05 | 2 | 1.02 | 1.64 | 0.732 | 0.1257 | 0.685 | 0.414 |
| 0.1 | 0.05 | 4 | 0.89 | 3.02 | 1.040 | 0.2429 | 0.760 | 0.454 |
| 0.1 | 0.05 | 8 | 0.98 | 6.54 | 1.270 | 0.3732 | 0.758 | 0.434 |
| 0.1 | 0.05 | 16 | 0.98 | 9.83 | 1.365 | 0.4537 | 0.533 | 0.312 |
| 0.1 | 0.2 | 0.25 | 0.96 | 1.41 | 0.272 | 0.0335 | 0.406 | 0.301 |
| 0.1 | 0.2 | 1 | 1.00 | 2.35 | 0.951 | 0.2225 | 1.104 | 0.515 |
| 0.1 | 0.2 | 2 | 1.16 | 5.35 | 1.568 | 0.4551 | 1.535 | 0.578 |
| 0.1 | 0.2 | 4 | 1.26 | 12.78 | 1.893 | 0.6574 | 1.779 | 0.579 |
| 0.1 | 0.2 | 8 | 1.67 | 23.72 | 2.355 | 0.8208 | 2.323 | 0.487 |
| 0.1 | 0.2 | 16 | 1.57 | 56.03 | 2.269 | 0.9017 | 1.821 | 0.347 |
| 0.2 | 0.1 | 0.25 | 1.00 | 1.01 | 0.010 | 0.0122 | 0.066 | 0.064 |
| 0.2 | 0.1 | 1 | 0.99 | 1.07 | 0.121 | 0.0753 | 0.251 | 0.202 |
| 0.2 | 0.1 | 2 | 1.01 | 1.25 | 0.345 | 0.1661 | 0.409 | 0.303 |
| 0.2 | 0.1 | 4 | 1.05 | 1.45 | 0.675 | 0.3148 | 0.493 | 0.343 |
| 0.2 | 0.1 | 8 | 1.13 | 2.19 | 0.895 | 0.4643 | 0.517 | 0.317 |
| 0.2 | 0.1 | 16 | 1.15 | 3.82 | 0.973 | 0.5862 | 0.310 | 0.226 |
| 0.3 | 0.2 | 0.25 | 1.00 | 1.02 | 0.008 | 0.0138 | 0.056 | 0.055 |
| 0.3 | 0.2 | 1 | 1.00 | 1.04 | 0.102 | 0.0899 | 0.224 | 0.187 |
| 0.3 | 0.2 | 2 | 1.07 | 1.14 | 0.293 | 0.1603 | 0.378 | 0.269 |
| 0.3 | 0.2 | 4 | 1.24 | 1.23 | 0.643 | 0.2632 | 0.501 | 0.299 |
| 0.3 | 0.2 | 8 | 1.49 | 1.91 | 0.943 | 0.3475 | 0.583 | 0.261 |
| 0.3 | 0.2 | 16 | 1.66 | 3.22 | 1.125 | 0.4138 | 0.382 | 0.177 |
| 0.5 | 0.2 | 0.25 | 1.00 | 1.00 | 0.002 | 0.0043 | 0.018 | 0.018 |
| 0.5 | 0.2 | 1 | 1.00 | 1.01 | 0.024 | 0.0302 | 0.073 | 0.067 |
| 0.5 | 0.2 | 2 | 1.04 | 1.03 | 0.077 | 0.0577 | 0.123 | 0.108 |
| 0.5 | 0.2 | 4 | 1.15 | 1.04 | 0.202 | 0.1021 | 0.155 | 0.130 |
| 0.5 | 0.2 | 8 | 1.28 | 1.15 | 0.324 | 0.1366 | 0.165 | 0.118 |
| 0.5 | 0.2 | 16 | 1.37 | 1.36 | 0.405 | 0.1355 | 0.095 | 0.079 |

"Brightness" and "Brightest" are parts of the reference, and 1.00 is right.

- **Sparks.** With a roughness of 0.1 and 16 texels in a pixel, the brightest pixel is 10 times too bright with low bumps and 56 times with steep ones.
- **Too much light.** With a slope of 0.2, the whole picture is up to 67% too bright. The sun is close to the mirror direction of the flat panel here. Away from it, the same fault should make a surface too dark; that was not measured.
- **Flicker.** Up to 5.2 times that of the reference.
- **It starts early.** At one texel for each pixel, where the full normal map is read, the smooth and steep panel already has twice the flicker. So the sizes of the texture are not the only cause.
- Rough surfaces (0.5) are affected little, and surfaces close by almost not at all.

The noise of the reference, measured as the difference between two halves of its samples, is at most 5% of the light for the panel with roughness 0.1 and slope 0.2, and at most 0.1% for all others. A first version with 16×16 samples had up to 16% there and was discarded.

## 1. Sources

| Source | Read |
|---|---|
| Toksvig: [*Mipmapping Normal Maps*](https://developer.download.nvidia.com/whitepapers/2006/Mipmapping_Normal_Maps.pdf), Journal of Graphics Tools 10(3), 2005 | All of the draft of 2004 that NVIDIA hosts. The printed version was not read |
| Kaplanyan, Hill, Patney, Lefohn: [*Filtering Distributions of Normals for Shading Antialiasing*](https://research.nvidia.com/sites/default/files/pubs/2016-06_Filtering-Distributions-of/NDFFiltering.pdf), High-Performance Graphics 2016 | The parts on deferred shading, on normal maps and on limitations |
| Tokuyoshi, Kaplanyan: [*Improved Geometric Specular Antialiasing*](http://www.jp.square-enix.com/tech/library/pdf/ImprovedGeometricSpecularAA.pdf), I3D 2019 | The method for deferred rendering and its times |
| The same authors: [*Stable Geometric Specular Antialiasing with Projected-Space NDF Filtering*](https://www.jcgt.org/published/0010/02/02/paper-lowres.pdf), Journal of Computer Graphics Techniques 10(2), 2021 | The method for deferred rendering, its results and limitations. The appendices were not read |

### What they establish

**Toksvig** uses the length `r` of the averaged normal, before it is made 1, as the measure of the spread: `s² = (1 - r) / r`. The spread is added to the width of the highlight. He warns that smooth surfaces need an exact length: with 8 bits for each part, the error can be larger than the effect. His formula is for Blinn-Phong.

**Kaplanyan and others** take the spread from how the normal changes between neighbouring pixels, and add it to `alpha²`. With deferred shading the direction of the light is not known when the roughness is written, so they use the normal in place of the half vector. They call the method "orthogonal to normal map filtering methods", and their pictures with both are closer to the reference than with one.

**Tokuyoshi and Kaplanyan** make it a few lines that need no tangents:

```
alpha² + min(2 σ² (|dn/dx|² + |dn/dy|²), 0.18)     sum, "conservative"
alpha² + min(  σ² (|dn/dx|² + |dn/dy|²), 0.18)     mean, "less conservative"
```

- `σ²` is 0.25 in the papers of 2016 and 2019, and `1 / 2π` (0.159) in that of 2021. The limit 0.18 is the same in all.
- The sum removes all sparks, and makes highlights too wide. The mean has the smaller error in all three of their scenes (2021, figure 15) and lets a little more flicker through.
- About 0.1 ms for a picture of 7680×4320 on an RTX 2080.
- Limits that they name: edges of objects are not helped, and GGX highlights can become too blurred, because the sum of two widths is exact for another distribution (Beckmann).

None of the authors measures a normal map whose smaller sizes were made length 1, which is our case.

## 2. Candidates

`alpha` is the square of the roughness, as in `shared.wgsl`.

| | Candidate | What is added to `alpha²` |
|---|---|---|
| 0 | Today | Nothing |
| 1 | **At the sizes of the texture** (Toksvig) | `2 (1 - r) / r`. `r` is the length of the mean of all full-size directions in the texel, carried from size to size as floats. The factor 2 is ours: Toksvig's `s²` is for one direction, and `alpha²` is the mean square of the slope over both |
| 2a | **In the shader, sum** (2021) | The first formula, with `σ² = 1 / 2π` |
| 2b | **In the shader, mean** (2021) | The second, with the same `σ²` |
| 3a, 3b | 1 together with 2a or 2b | Both |

1 cannot see what happens between two texels, and 2 cannot see what a smaller size has already averaged away.

All fit the base level of `wgpu`. The formulas are written anew from the papers, so there is no license to take over.

## 3. Plan

Accepted with the merge of #772, before the candidates were measured. The text is as it was accepted.

### How

A small model on the CPU draws the same panels, with the light model of `surface/shared.wgsl` and each candidate, and is compared with the same reference. The renderer stays as it is. The model counts only if its candidate 0 is the engine: on every panel, a mean difference between the two of at most 2% of the light. Otherwise the plan stops and the reason is looked for.

Roughness 0.5 is drawn and shown, but **does not count**. By mistake, an earlier draft of the model ran once before this plan was written, and its numbers for that surface were seen. The other surfaces were not seen, and the numbers were not kept. The limits below come from the table of today's engine.

### Limits

For the four other surfaces, at 1 to 16 texels if nothing else is said:

| | What | Limit | Today, worst |
|---|---|---|---|
| A | Brightness | 0.90 to 1.10 of the reference | 1.67 |
| B | Brightest pixel | At most 1.5 of the reference | 56 |
| C | FLIP | At most half of today's at 4, 8 and 16 texels, and at most 0.01 above today's at 1 and 2 | 0.90 |
| D | Flicker | At most 1.25 of the reference's | 5.2 |
| E | Close by, at 0.25 texels | FLIP of at most 0.01 against today's picture | - |

With the implementation, and so not part of this comparison:

| | What | Limit |
|---|---|---|
| F | Time of the frame, base scene of Sponza at 1920×1080 on an RTX 2080 Super | At most 0.1 ms longer |
| G | A surface without a normal map and without curvature | The same picture, bit for bit |
| H | Deferred and forward | The same roughness, within one step of 8 bits |
| I | Quality of compressed textures, and their memory | REQ-RND-025 stays met |

### What follows from each result

Fixed before the numbers are known. The first row that fits holds.

| Result | What is done |
|---|---|
| 2a or 2b meets A to E | It is built alone: nothing has to be stored. If both do, 2b, because it changes surfaces less |
| Only 1 meets them | 1 is built. Where its number is stored is chosen next, see below |
| Only 3a or 3b meets them | Both are built, 2 first |
| None meets all | The limits stay. The study shows what each misses, and the maintainer decides whether one is built as a step or another candidate is looked for |

The choice becomes a decision record, and the limits a requirement with the next free number.

### If candidate 1 is needed: where its number is stored

| Place | For | Against |
|---|---|---|
| The metallic-roughness texture | No new texture | The importer sees one image at a time, and the result would depend on two. Materials without that texture need one. Inexact when `roughness` or `normal_scale` is not 1 |
| A third channel of the normal map | Stays with its image | BC5 has two channels. BC7 has the same size with less exact directions, which criterion 4 of REQ-RND-025 limits |
| A texture of its own (BC4) | Exact and simple | Half the memory of a normal map more, and one more texture in both passes. Forward reads 14 of 16 |

Eight bits may be too few for smooth surfaces, as Toksvig warns. That is measured with the choice of the place.

## What it does not answer

- **A surface seen at a flat angle,** where 16 samples along the angle are read. The model does not do that. The panel of the tool is turned for it when there is an implementation to measure.
- Screen-space reflections and the light of the sky. Both read the same roughness, and are not in the panel.
- Edges of objects, and temporal anti-aliasing on top.

## Cost

The comparison is about half a day of work and some minutes of the GPU. Its results are added to this file.

## Results

Measured on 2026-12-15 on an RTX 2080 Super, driver 615.78.08, with `cargo run --release -p vibe-reference -- highlights candidates`, which prints every number and the limits that are missed. Two runs gave the same numbers.

### Which limits are missed

On how many of the 20 panels that count (A to D) and of the 4 close by (E):

| Candidate | A, brightness | B, brightest | C, FLIP | D, flicker | E, close by |
|---|---|---|---|---|---|
| 0, today | 10 | 13 | - | 18 | - |
| 1, sizes | 2 | 1 | 13 | 2 | 0 |
| 2a, shader, sum | 6 | 8 | 20 | 6 | 4 |
| 2b, shader, mean | 6 | 10 | 20 | 7 | 4 |
| 3a, 1 and 2a | 8 | 0 | 18 | 0 | 4 |
| 3b, 1 and 2b | 4 | 0 | 18 | 0 | 4 |

**The last row of the plan applies: none meets all.** The limits stay.

### What can be said for certain

![The ways side by side](pictures/normal-spread-ways.png)

*From left to right: the reference, the engine, then candidates 0, 1, 2a, 2b, 3a, 3b. From top to bottom: roughness 0.1 with slope 0.05, 0.2 with 0.1 and 0.3 with 0.2, all at 8 texels, and the last again at 16.*

- **The shader alone is not enough.** At 16 texels the brightest pixel is still 3 to 17 times too bright, because the smaller sizes of the map have no spread left that a shader could see. Close by, where today's picture is right, it makes smooth surfaces dull (FLIP of 0.17 to 0.61 for roughness 0.1).
- **The shader does not help candidate 1 either.** Together they remove the last sparks and flicker, and lose light and the look close by.
- **Candidate 1 repairs the most.** The mean difference is half of today's, the brightest pixel falls from 56 times to at most 2.4, and nothing changes close by. For roughness 0.3 it is close to the reference.
- **It puts haze around the highlights of smooth surfaces.** See the first row of the picture. The reference is dark away from the highlight, and candidate 1 is grey. FLIP is worse than today's on 8 of the 20 panels. This is the limit that Tokuyoshi and Kaplanyan name: a wider GGX has wide tails, and the true sum of many narrow highlights has not.

Candidates 0 and 1, panel by panel. Roughness 0.5 does not count:

| Roughness | Slope | Texels | Brightness 0 / 1 | Brightest 0 / 1 | Difference 0 / 1 | FLIP 0 / 1 | Flicker 0 / 1 |
|---|---|---|---|---|---|---|---|
| 0.1 | 0.05 | 1 | 0.99 / 0.99 | 1.31 / 1.31 | 0.349 / 0.349 | 0.05 / 0.05 | 1.52 / 1.52 |
| 0.1 | 0.05 | 2 | 1.02 / 0.97 | 1.64 / 0.87 | 0.734 / 0.485 | 0.13 / 0.58 | 1.66 / 1.06 |
| 0.1 | 0.05 | 4 | 0.90 / 0.94 | 3.02 / 0.85 | 1.041 / 0.725 | 0.24 / 0.77 | 1.68 / 0.78 |
| 0.1 | 0.05 | 8 | 0.98 / 0.96 | 6.55 / 0.75 | 1.270 / 0.711 | 0.37 / 0.82 | 1.75 / 0.62 |
| 0.1 | 0.05 | 16 | 0.98 / 0.93 | 9.86 / 0.65 | 1.366 / 0.592 | 0.45 / 0.80 | 1.71 / 0.41 |
| 0.1 | 0.2 | 1 | 1.00 / 1.00 | 2.35 / 2.35 | 0.954 / 0.954 | 0.22 / 0.22 | 2.15 / 2.15 |
| 0.1 | 0.2 | 2 | 1.16 / 1.00 | 5.35 / 0.70 | 1.569 / 0.847 | 0.46 / 0.75 | 2.66 / 0.97 |
| 0.1 | 0.2 | 4 | 1.26 / 0.95 | 12.85 / 0.50 | 1.891 / 0.941 | 0.66 / 0.67 | 3.07 / 0.63 |
| 0.1 | 0.2 | 8 | 1.67 / 0.92 | 23.85 / 0.27 | 2.355 / 0.791 | 0.82 / 0.49 | 4.78 / 0.48 |
| 0.1 | 0.2 | 16 | 1.58 / 0.84 | 55.99 / 0.32 | 2.271 / 0.536 | 0.90 / 0.32 | 5.26 / 0.28 |
| 0.2 | 0.1 | 1 | 0.99 / 0.99 | 1.07 / 1.07 | 0.121 / 0.121 | 0.08 / 0.08 | 1.24 / 1.24 |
| 0.2 | 0.1 | 2 | 1.01 / 0.98 | 1.25 / 1.07 | 0.345 / 0.255 | 0.17 / 0.22 | 1.35 / 1.10 |
| 0.2 | 0.1 | 4 | 1.05 / 0.96 | 1.45 / 1.00 | 0.675 / 0.433 | 0.31 / 0.33 | 1.44 / 0.87 |
| 0.2 | 0.1 | 8 | 1.13 / 0.94 | 2.19 / 0.81 | 0.896 / 0.442 | 0.46 / 0.36 | 1.64 / 0.70 |
| 0.2 | 0.1 | 16 | 1.15 / 0.90 | 3.82 / 0.92 | 0.973 / 0.352 | 0.59 / 0.33 | 1.38 / 0.47 |
| 0.3 | 0.2 | 1 | 1.00 / 1.00 | 1.04 / 1.04 | 0.103 / 0.103 | 0.09 / 0.09 | 1.20 / 1.20 |
| 0.3 | 0.2 | 2 | 1.07 / 1.01 | 1.14 / 1.02 | 0.294 / 0.208 | 0.16 / 0.16 | 1.40 / 1.12 |
| 0.3 | 0.2 | 4 | 1.24 / 1.02 | 1.23 / 0.93 | 0.643 / 0.366 | 0.26 / 0.22 | 1.68 / 0.94 |
| 0.3 | 0.2 | 8 | 1.49 / 1.00 | 1.91 / 0.89 | 0.943 / 0.356 | 0.35 / 0.21 | 2.24 / 0.80 |
| 0.3 | 0.2 | 16 | 1.66 / 0.94 | 3.22 / 0.94 | 1.125 / 0.268 | 0.41 / 0.16 | 2.16 / 0.53 |
| 0.5 | 0.2 | 1 | 0.99 / 0.99 | 1.00 / 1.00 | 0.024 / 0.024 | 0.03 / 0.03 | 1.10 / 1.10 |
| 0.5 | 0.2 | 2 | 1.04 / 1.01 | 1.02 / 0.99 | 0.076 / 0.059 | 0.06 / 0.05 | 1.14 / 1.05 |
| 0.5 | 0.2 | 4 | 1.14 / 1.04 | 1.04 / 0.98 | 0.200 / 0.129 | 0.10 / 0.08 | 1.19 / 0.96 |
| 0.5 | 0.2 | 8 | 1.28 / 1.05 | 1.15 / 0.97 | 0.321 / 0.142 | 0.14 / 0.08 | 1.40 / 0.93 |
| 0.5 | 0.2 | 16 | 1.36 / 1.03 | 1.36 / 1.02 | 0.401 / 0.121 | 0.13 / 0.06 | 1.20 / 0.70 |

### The check of the model

The limit was a mean difference of 2% between candidate 0 and the engine, on every panel. 28 of 30 panels meet it, most with less than 0.6%. **Two miss it:** roughness 0.1 with slope 0.2 reaches 2.4% at 4 texels and 2.2% at 8.

The reason was looked for, as the plan says. On this surface, moving the camera by 1/256 of a texel changes the engine's own picture by 6% to 9%, and smaller moves change nothing. That is one step of the texture unit of the GPU, so the model is closer than one step. The conclusion does not hang on it: without that surface, no candidate meets all limits either.

Corrections of the model on the way. The numbers of the earlier runs were seen, and no limit was changed:

- A first run was up to 8.6% away. The G-buffer stores the roughness with 8 bits, and this GPU rounds a half down: 0.1 is drawn exactly as 25/255. The model rounded up.
- The place between two texels has 8 bits on the GPU, and had more in the model.
- Candidate 1 added a tiny spread to texels of the full map, from the last bits of a float. It was enough to round the stored roughness up. One texel has one direction, so it now adds exactly nothing. Before that, candidate 1 missed E on three panels.

### For the implementation

- The steps of the stored roughness are coarse for smooth surfaces: from 25 to 26 of 255, `alpha²` grows by 17%.
- Whatever is chosen needs the spread from the sizes of the texture, so the question of its place (section 3) has to be answered in any case.

### To decide

| | Way on | For | Against |
|---|---|---|---|
| 1 | **Look for one more candidate with the same limits** (proposed) | Candidate 1 shows what is left: the tails. A highlight of two parts, or a smaller spread for smooth surfaces, can be tried in the same model within a day. The G-buffer has room for one roughness, which a candidate has to respect. The stored spread is the same, so nothing is lost | Sparks stay until then |
| 2 | Build candidate 1 as a step | Most sparks and half of the error are gone | Smooth surfaces get haze, and limit C stays missed and open |
| 3 | Build candidate 1 for rough surfaces only, for example from 0.3 | No haze where it was seen | Smooth surfaces, which sparkle most, stay as they are. The border would be a new choice without a source |

## Second round: the haze

#785 was merged without another wish, so the first way is taken. The limits A to E, the panels and the reference are those of section 3. This part was written and pushed before the two candidates were drawn.

### Why there is haze

The width of a highlight is the sum of the two widths, but its shape is not that of a wider GGX. Far from the middle, a GGX falls slowly (its tail), and the directions of the bumps have no such tail. The tail of the sum is that of the narrow GGX of the material, and a wider GGX has a wider tail as well.

| Source | Read |
|---|---|
| d'Eon: [*Student-T and Beyond*](https://research.nvidia.com/labs/rtr/student-beyond/publications/student-t.pdf), SIGGRAPH 2023 Talks | All of the two pages |
| Thompson, Cox, Hastings: the pseudo-Voigt profile, 1987 | **Not read.** Only as [Beyer and others](https://arxiv.org/pdf/2106.08388) describe it |

d'Eon writes a GGX as a sum of Beckmann distributions of all widths: the one with `alpha² / t` has the weight `e^-t`. A Beckmann is a Gaussian in slopes, and two Gaussians become one whose width is the sum. So the true shape is known:

```
D(slope) = integral over t of  e^-t  Beckmann(slope, alpha² / t + spread)
```

For `alpha² = 0.01` and a spread of 0.02 it was checked against a direct convolution in slopes, and is the same within 0.1%. Calculated for `alpha² = 0.0001` and a spread of 0.0025, which is the surface with roughness 0.1 and slope 0.05:

| Square of the slope, in widths | One wider GGX, part of the true value | Two parts (candidate 5) |
|---|---|---|
| 0 | 1.08 | 1.08 |
| 1 | 0.70 | 1.01 |
| 3 | 1.08 | 0.87 |
| 10 | **10.8** | 0.47 |
| 30 | **28.5** | 1.10 |

### Candidates

`a = alpha² + spread`, with the spread of candidate 1.

| | Candidate | Shape |
|---|---|---|
| 4 | **The integral** | As above, summed numerically. Too slow for a game. It shows the best that one number for the spread can reach |
| 5 | **Two parts** | `k GGX(a) + (1 - k) Beckmann(a)`, with `k = alpha² / a` |

5 is our own, built as spectroscopy does it for a peak with a tail that is blurred by one without (the pseudo-Voigt profile): a sum of both shapes with the same width. `k` is not fitted: it is the number for which the far tail is the true one, `alpha² / (pi slope⁴)`. Without a spread `k` is 1, and the surface is drawn as today, bit for bit.

Both use `a` for the part of the facets that is hidden.

**What 5 needs in the engine:** a second number in the G-buffer. `Rgba8Unorm` of roughness and reflectance has room, because the reflectance follows from the base colour and the metalness, which are stored too. It also costs one more `exp` for each light. The model stores both numbers with 8 bits.

### What follows from each result

| Result | What is done |
|---|---|
| 5 meets A to E | 5 is proposed, with the place of the spread as the next question |
| 4 meets them and 5 does not | A closer fit to 4 is looked for |
| Neither does | One number for the spread cannot meet these limits. The study says which are missed by 4, and the maintainer decides whether the better of 1 and 5 is built as a step |

### Results of the second round

Measured on 2026-12-15 as the first round, twice with the same numbers. Candidates 0 to 3b gave the numbers of the first round again. Panels that miss a limit, of 20 (A to D) and of 4 (E):

| Candidate | A, brightness | B, brightest | C, FLIP | D, flicker | E, close by | Mean FLIP | Mean difference |
|---|---|---|---|---|---|---|---|
| 0, today | 10 | 13 | - | 18 | - | 0.36 | 1.00 |
| 1, one wider GGX | 2 | 1 | 13 | 2 | 0 | 0.38 | 0.49 |
| 4, the integral | 2 | 1 | 9 | 2 | 0 | 0.22 | 0.47 |
| 5, two parts | 5 | 1 | 9 | 2 | 0 | 0.23 | 0.49 |

**The last row of the plan applies: neither meets all limits.** The limits stay.

![The second round side by side](pictures/normal-spread-second-round.png)

*From left to right: the reference, the engine, then candidates 1, 4 and 5. The rows are those of the first picture.*

- **The haze is gone.** Candidate 1 is worse than today on 8 panels in FLIP. 4 is on none, and 5 on one, by 0.003.
- **5 is nearly as good as the exact shape.** So a closer fit has little left to win.
- **Limit C cannot be reached with one number for the spread.** The exact shape misses it on the same 9 panels, all at 4 to 16 texels. One number takes the directions of a texel for an even cloud. With few bumps in a pixel the true ones are a few separate directions, and the reference has a grain that no smooth highlight has.
- **5 gives up to 18% too much light** on 5 panels, where 4 gives up to 13%. Today it is up to 67%.
- **True glints are lost too.** On the surface with roughness 0.1 and slope 0.2, the brightest pixel falls to 0.28 of the reference at 8 texels. 1 and 4 do the same. No limit asks for this.
- **B and D are missed at one texel for each pixel only,** where the full map is read and nothing is added. That is the part that the sizes of a texture cannot repair.

At 1 texel, 4 and 5 are the same as today. At 2 and more:

| Roughness | Slope | Texels | Brightness 1 / 4 / 5 | Brightest 1 / 4 / 5 | FLIP 0 / 1 / 4 / 5 | Flicker 1 / 4 / 5 | 5 misses |
|---|---|---|---|---|---|---|---|
| 0.1 | 0.05 | 2 | 0.97 / 0.97 / 0.97 | 0.87 / 0.80 / 0.90 | 0.13 / 0.58 / 0.10 / 0.13 | 1.06 / 1.09 / 1.18 | - |
| 0.1 | 0.05 | 4 | 0.94 / 0.98 / 0.97 | 0.85 / 0.75 / 0.89 | 0.24 / 0.77 / 0.17 / 0.22 | 0.78 / 0.86 / 0.92 | C |
| 0.1 | 0.05 | 8 | 0.96 / 1.02 / 1.02 | 0.75 / 0.68 / 0.78 | 0.37 / 0.82 / 0.23 / 0.27 | 0.62 / 0.70 / 0.74 | C |
| 0.1 | 0.05 | 16 | 0.93 / 1.01 / 1.01 | 0.65 / 0.61 / 0.68 | 0.45 / 0.80 / 0.24 / 0.26 | 0.41 / 0.49 / 0.51 | C |
| 0.1 | 0.2 | 2 | 1.00 / 1.07 / 1.07 | 0.70 / 0.66 / 0.76 | 0.46 / 0.75 / 0.37 / 0.35 | 0.97 / 1.14 / 1.18 | - |
| 0.1 | 0.2 | 4 | 0.95 / 1.11 / 1.12 | 0.50 / 0.54 / 0.58 | 0.66 / 0.67 / 0.53 / 0.52 | 0.63 / 0.78 / 0.80 | AC |
| 0.1 | 0.2 | 8 | 0.92 / 1.13 / 1.14 | 0.27 / 0.27 / 0.28 | 0.82 / 0.49 / 0.48 / 0.48 | 0.48 / 0.57 / 0.58 | AC |
| 0.1 | 0.2 | 16 | 0.84 / 1.05 / 1.06 | 0.32 / 0.32 / 0.33 | 0.90 / 0.32 / 0.32 / 0.33 | 0.28 / 0.32 / 0.33 | - |
| 0.2 | 0.1 | 2 | 0.98 / 1.00 / 1.01 | 1.07 / 0.99 / 1.08 | 0.17 / 0.22 / 0.13 / 0.16 | 1.10 / 1.09 / 1.17 | - |
| 0.2 | 0.1 | 4 | 0.96 / 1.02 / 1.04 | 1.00 / 0.87 / 1.01 | 0.31 / 0.33 / 0.21 / 0.25 | 0.87 / 0.89 / 0.99 | C |
| 0.2 | 0.1 | 8 | 0.94 / 1.03 / 1.07 | 0.81 / 0.67 / 0.82 | 0.46 / 0.36 / 0.25 / 0.27 | 0.70 / 0.73 / 0.83 | C |
| 0.2 | 0.1 | 16 | 0.90 / 1.01 / 1.05 | 0.92 / 0.78 / 0.94 | 0.59 / 0.33 / 0.21 / 0.22 | 0.47 / 0.49 / 0.56 | - |
| 0.3 | 0.2 | 2 | 1.01 / 1.03 / 1.06 | 1.02 / 0.97 / 1.02 | 0.16 / 0.16 / 0.14 / 0.15 | 1.12 / 1.09 / 1.19 | - |
| 0.3 | 0.2 | 4 | 1.02 / 1.09 / 1.15 | 0.93 / 0.83 / 0.93 | 0.26 / 0.22 / 0.22 / 0.22 | 0.94 / 0.90 / 1.04 | AC |
| 0.3 | 0.2 | 8 | 1.00 / 1.09 / 1.18 | 0.89 / 0.74 / 0.90 | 0.35 / 0.21 / 0.22 / 0.23 | 0.80 / 0.73 / 0.89 | AC |
| 0.3 | 0.2 | 16 | 0.94 / 1.03 / 1.13 | 0.94 / 0.77 / 0.94 | 0.41 / 0.16 / 0.13 / 0.16 | 0.53 / 0.47 / 0.57 | A |
| 0.5 | 0.2 | 2 | 1.01 / 1.01 / 1.03 | 0.99 / 0.96 / 0.99 | 0.06 / 0.05 / 0.06 / 0.06 | 1.05 / 1.00 / 1.06 | - |
| 0.5 | 0.2 | 4 | 1.04 / 1.03 / 1.08 | 0.98 / 0.95 / 0.98 | 0.10 / 0.08 / 0.09 / 0.10 | 0.96 / 0.85 / 0.96 | C |
| 0.5 | 0.2 | 8 | 1.05 / 1.03 / 1.12 | 0.97 / 0.89 / 0.97 | 0.14 / 0.08 / 0.08 / 0.11 | 0.93 / 0.74 / 0.90 | AC |
| 0.5 | 0.2 | 16 | 1.03 / 0.99 / 1.10 | 1.02 / 0.89 / 1.03 | 0.13 / 0.06 / 0.04 / 0.08 | 0.70 / 0.53 / 0.65 | AC |

### To decide

| | Way on | For | Against |
|---|---|---|---|
| 1 | **Build candidate 5 as a step** (proposed) | Where a smaller size is read, the brightest pixel is at most 1.08 of the reference, and not up to 56 times. The error is halved, there is no haze, and nothing changes close by | Limits A and C stay missed and open. It needs a second number in the G-buffer, and the spread stored with the texture. The frame time is not measured yet (limit F) |
| 2 | Build candidate 1 as a step | One number in the G-buffer, as today | The haze |
| 3 | Build nothing now | No work | Sparks stay |

If 5 is built, a decision record and a requirement come first. The requirement takes the limits as they are, and names A and C as missed.

## On the engine

ADR-0098 was built (#759). `vibe-reference -- highlights limits` draws each panel with the engine twice: as before, with the roughness of the material, and with a roughness texture of the same value, which the importer makes rougher in its smaller sizes with the spread of the normal map. The panels are flat, so the curvature on screen adds nothing. Measured on 2026-12-15 on the RTX 2080 Super. Roughness 0.5 is shown and does not count, as in section 3.

| Roughness | Slope | Texels | Brightness | Brightest | FLIP | Flicker / reference | FLIP today | Misses |
|---|---|---|---|---|---|---|---|---|
| 0.1 | 0.05 | 0.25 | 1.00 | 1.04 | 0.0091 | 1.06 | 0.0091 | - |
| 0.1 | 0.05 | 1 | 0.99 | 1.31 | 0.0526 | 1.51 | 0.0526 | D |
| 0.1 | 0.05 | 2 | 0.97 | 0.90 | 0.5505 | 1.10 | 0.1257 | C |
| 0.1 | 0.05 | 4 | 0.94 | 0.94 | 0.7482 | 0.82 | 0.2429 | C |
| 0.1 | 0.05 | 8 | 0.97 | 0.81 | 0.8109 | 0.65 | 0.3732 | C |
| 0.1 | 0.05 | 16 | 0.94 | 0.71 | 0.7976 | 0.43 | 0.4537 | C |
| 0.1 | 0.2 | 0.25 | 0.96 | 1.41 | 0.0335 | 1.35 | 0.0335 | - |
| 0.1 | 0.2 | 1 | 1.00 | 2.35 | 0.2225 | 2.14 | 0.2225 | BD |
| 0.1 | 0.2 | 2 | 1.01 | 0.80 | 0.7299 | 1.04 | 0.4551 | C |
| 0.1 | 0.2 | 4 | 0.98 | 0.57 | 0.6568 | 0.68 | 0.6574 | C |
| 0.1 | 0.2 | 8 | 0.96 | 0.29 | 0.4857 | 0.52 | 0.8208 | C |
| 0.1 | 0.2 | 16 | 0.88 | 0.35 | 0.3193 | 0.30 | 0.9017 | A |
| 0.2 | 0.1 | 0.25 | 1.00 | 1.01 | 0.0122 | 1.02 | 0.0122 | - |
| 0.2 | 0.1 | 1 | 0.99 | 1.07 | 0.0753 | 1.24 | 0.0753 | - |
| 0.2 | 0.1 | 2 | 0.98 | 1.07 | 0.2143 | 1.11 | 0.1661 | C |
| 0.2 | 0.1 | 4 | 0.97 | 1.00 | 0.3290 | 0.88 | 0.3148 | C |
| 0.2 | 0.1 | 8 | 0.94 | 0.82 | 0.3540 | 0.71 | 0.4643 | C |
| 0.2 | 0.1 | 16 | 0.90 | 0.93 | 0.3279 | 0.47 | 0.5862 | AC |
| 0.3 | 0.2 | 0.25 | 1.00 | 1.02 | 0.0138 | 1.03 | 0.0138 | - |
| 0.3 | 0.2 | 1 | 1.00 | 1.04 | 0.0899 | 1.20 | 0.0899 | - |
| 0.3 | 0.2 | 2 | 1.01 | 1.03 | 0.1563 | 1.14 | 0.1603 | - |
| 0.3 | 0.2 | 4 | 1.03 | 0.94 | 0.2193 | 0.96 | 0.2632 | C |
| 0.3 | 0.2 | 8 | 1.02 | 0.92 | 0.2131 | 0.83 | 0.3475 | C |
| 0.3 | 0.2 | 16 | 0.96 | 0.97 | 0.1655 | 0.54 | 0.4138 | - |
| 0.5 | 0.2 | 0.25 | 1.00 | 1.00 | 0.0043 | 1.01 | 0.0043 | - |
| 0.5 | 0.2 | 1 | 1.00 | 1.01 | 0.0302 | 1.10 | 0.0302 | - |
| 0.5 | 0.2 | 2 | 1.02 | 1.00 | 0.0525 | 1.06 | 0.0577 | - |
| 0.5 | 0.2 | 4 | 1.05 | 1.00 | 0.0805 | 0.97 | 0.1021 | C |
| 0.5 | 0.2 | 8 | 1.07 | 0.98 | 0.0832 | 0.94 | 0.1366 | C |
| 0.5 | 0.2 | 16 | 1.04 | 1.04 | 0.0604 | 0.70 | 0.1355 | - |

**The engine misses what the model said: A on 2 panels, B on 1, C on 13, D on 2, E on none.** These are the counts of candidate 1 in the model.

- The brightest pixel at 2 texels and more is at most 1.07 of the reference; before, it was up to 56 times. B and D are missed at 1 texel only, where the full map is read and nothing changes.
- FLIP is worse than before on 7 of the 20 panels, all of them smooth: the haze described in "Why there is haze". The model said 8; on roughness 0.1 and slope 0.2 at 4 texels the engine is 0.0006 below.
- A is missed by roughness 0.1 and 0.2 at 16 texels, with 0.88 and 0.90 of the light.
- Close by, at 0.25 texels, nothing changes (FLIP against before 0.0000).
