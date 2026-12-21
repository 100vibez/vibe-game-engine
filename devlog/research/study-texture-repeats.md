# Study: Hiding the repeats of a texture

| Field | Value |
|---|---|
| State | Measured on the RTX 2080 SUPER. Limits for [REQ-RND-085](../../docs/requirements/rendering/REQ-RND-085.md) are proposed below and wait for the maintainer (G2). The requirement stays Proposed |
| Started | 2026-12-21, issue #765, authorized by the maintainer on 21 December 2026 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |

## Question

A texture that repeats over a large floor or wall shows the same stain every repeat. REQ-RND-085
asks for a material option that hides the repeats. Before it can be accepted, its criterion 7 needs
limits for time, memory, bindings and auxiliary lookups, and criterion 4 needs to be checked
against a real candidate. What do the candidates cost, what do they reach, and which limits follow?

## Today

Read on `develop` at `e0bd1c82`.

- `gbuffer.wgsl` reads the five maps with `textureSampleBias` and the bias in
  `camera.camera_position.w`. `surface/forward.wgsl` reads the same five maps, each behind a test
  of whether the material has it.
- `ModelUniformPbr` is 272 bytes. `pbr/uniforms.rs` writes `texture_mapping = [across, down, mode, 0.0]`,
  so the fourth component is free.
- Imported textures are stored as BC7 (colours), BC5 (normals and metallic-roughness) or BC4
  (occlusion). Without compression they are RGBA8 sRGB, RG8 or R8 (`gpu_texture/ktx2_file.rs`).

## 1. Sources

| Source | Read |
|---|---|
| Heitz, Neyret: *High-Performance By-Example Noise using a Histogram-Preserving Blending Operator*, High-Performance Graphics 2018 | The abstract and project page only. The full text was not available to this session |
| Deliot, Heitz: *Procedural Stochastic Textures by Tiling and Blending*, GPU Zen 2, 2019 | The abstract only. It names a lookup-table prefiltering step for coarser mip levels, and use with block-compressed formats "with modifications" |
| Mikkelsen: *Practical Real-Time Hex-Tiling*, Journal of Computer Graphics Techniques 11(3), 2022 | Not read: the page could not be fetched |

ADR-0005 asks for sources that are read, with the conditions of their numbers. That step is
**not done**: the published times and limitations of the three papers are not in this study. The
candidates below follow the description in #765; every number in this study is our own
measurement. Reading the three papers is the first item under [To decide](#to-decide).

## 2. Candidates

Both put a grid of triangles over the surface, as #765 proposes (2√3 cells across one repeat is
a choice of the prototype; #765 names no scale),
give each corner an offset from a hash of its grid position, and read every map at the three
offsets around the pixel. All five maps share the offsets and weights. Reads use
`textureSampleGrad` with the derivatives of the coordinates before the offset, multiplied by
`exp2(bias)`. Normals are mixed as slopes (`xy / z`) and normalised.

- **A: sharpened mix.** The three barycentric weights are raised to an exponent γ and normalised.
  γ = 1 is a plain mix; a larger γ narrows the zones where copies overlap. 15 ordinary reads for
  five maps, no other resource. Measured with γ = 1, 3 and 8, and with a variant that drops
  contributions below 1/64 and renormalises ("skip"), so that most pixels read one or two copies.
- **B: distribution-preserving mix** (Heitz and Neyret 2018). At preparation, each channel of each
  map except the normal map is rank-transformed to a Gaussian (mean 0.5, deviation 1/6) and stored
  as a second texture. The shader mixes the three Gaussian reads with the variance-preserving
  weights `w / |w|` and turns the result back through an inverse table, one row per mip level
  (256 entries, RGBA16F). The row is chosen from the derivatives the way an anisotropic sampler
  chooses its level. 15 ordinary reads, plus 9 table lookups (one per colour channel used).

## 3. Set-up

A standalone program on `wgpu` 31.0.1, Vulkan, NVIDIA driver 615.78.08, RTX 2080 SUPER. It is a
prototype on the branch `scratch/765-texture-repeat-prototype` and is not merged.

- **Surface.** One full-screen triangle; the fragment shader intersects the view ray with a plane.
  *Perspective*: camera 1.7 m high, 40° down, 60° vertical field, 2 m per repeat; the plane fills
  the picture up to 10° below the horizon. *Ortho 1 texel/px*: face-on, one texel per pixel.
- **Maps.** Rock051 and Wood051 (ambientCG, CC0, in `assets/textures/`): colour, roughness with
  metalness, normal, colour again as emission, occlusion. 1024², RGBA8, uncompressed, full mip
  chain, one sampler with linear filtering and anisotropy 16, as `create_material_sampler`.
- **Shading.** One directional light with a GGX highlight, ambient times occlusion, plus emission.
  The same for every candidate.
- **Time.** Rgba16Float target. Each frame draws all modes in one command buffer in rotated order,
  with a timestamp at the start and end of each pass. 40 frames warm-up, 400 measured. The table
  gives the median and the median of the per-frame difference from *off plain*. p10 and p90 lay
  within 5% of the median, except for the plain modes face-on at 1080p, whose p10 drops to 0.08 ms.
- **Quality.** Rgba32Float, 1024 × 1024, face-on. The fixture of REQ-RND-085's verification: a
  64 × 64 repeat with a 24 × 24 square of linear 0.8 on 0.2, as emission only, 64 pixels per
  repeat. Rock and wood base colour at 256 pixels per repeat. Statistics as in criterion 4, plus
  the first Wasserstein distance (W1) between the value distributions of the candidate and *off*.
- **Boundaries.** An emission map whose every mip level is one flat colour, so that any change of
  level shows as a change of colour: *off* against A at 64 and 8 pixels per repeat, face-on and in
  perspective, with bias 0 and −1.

What the set-up does **not** cover: the engine's own passes and overdraw (forward and deferred do
the same work per pixel on one plane), block-compressed textures, the M5, motion and temporal
accumulation, and the time to prepare B's textures.

## 4. Results

### Quality, square fixture (64 px per repeat)

| Candidate | Dx | Dy | Largest mean shift | Smallest deviation ratio | W1 |
|---|---|---|---|---|---|
| off | 0.0000 | 0.0000 | — | 1.000 | — |
| A γ=1 | 0.1302 | 0.1274 | 0.0007 | **0.698** | 0.0571 |
| A γ=3 | 0.1413 | 0.1363 | 0.0002 | 0.852 | 0.0285 |
| A γ=3 skip | 0.1415 | 0.1364 | 0.0002 | 0.855 | 0.0281 |
| A γ=8 | 0.1442 | 0.1404 | 0.0000 | 0.932 | 0.0136 |
| A γ=8 skip | 0.1443 | 0.1405 | 0.0000 | 0.933 | 0.0133 |
| B | 0.1365 | 0.1354 | 0.0064 | 0.964 | 0.0064 |

*Off* reads back exactly 0.2 and 0.8, so the fixture measures what it should. Every candidate
passes the "at least 0.05 on" and "mean within 0.02" parts of criterion 4. Only the plain mix
(γ = 1) fails "deviation at least 80%".

![Square fixture: off, A γ=3, B, A γ=8 skip](pictures/texture-repeats-square.png)

The picture shows what the numbers do not: A with γ = 3 blurs the squares where copies overlap; B
keeps the contrast but cuts the squares into fragments; A with γ = 8 keeps them sharp, and the
straight edges of the triangle grid become visible on this hard pattern.

### Quality, rock and wood base colour (256 px per repeat)

| Candidate | Rock D | Rock deviation ratio | Rock W1 | Wood D | Wood deviation ratio | Wood W1 |
|---|---|---|---|---|---|---|
| A γ=1 | 0.048 | 0.651 | 0.0211 | 0.0058 | 0.602 | 0.0045 |
| A γ=3 | 0.059 | 0.796 | 0.0126 | 0.0070 | 0.736 | 0.0030 |
| A γ=8 | 0.065 | 0.871 | 0.0080 | 0.0077 | 0.806 | 0.0023 |
| B | 0.070 | 0.930 | 0.0037 | 0.0083 | 0.855 | 0.0016 |

D is the mean of Dx and Dy (they differ by less than 0.0005). The darker textures have a smaller
spread, so the absolute numbers of criterion 4 apply to the square fixture only.

![Rock in perspective: off (top left), A γ=3, B, A γ=8 skip](pictures/texture-repeats-rock.jpg)

With *off* the diagonal rows of the same stains are visible towards the horizon. None of the
three candidates shows them.

### Boundaries

In all six cases (face-on at 64 and 8 pixels per repeat, perspective, bias 0 and −1) A gives the
same picture as *off* to the last bit: largest difference 0, no pixel above 1/255. Reading with
`textureSampleGrad` and the derivatives before the offset chooses the same level as the hardware
does for `textureSampleBias`. Criterion 6's tolerance of 1/255 can stay. Only A γ=3 was run in
this experiment. The level depends on the derivatives alone, which γ and skipping do not change,
but A γ=8 with skipping was not measured here.

### Time

Added time over *off plain* in milliseconds; *off plain* in the first row is absolute.

| Mode | 1080p perspective | 1080p ortho | 4K perspective | 4K ortho |
|---|---|---|---|---|
| off plain (absolute) | 0.274 | 0.118 | 0.511 | 0.238 |
| off, same shader as the option | −0.000 | +0.002 | **+0.018** | −0.004 |
| A γ=3 | +0.769 | +0.165 | +3.13 | +1.18 |
| A γ=3 skip | +0.533 | +0.104 | +2.31 | +0.71 |
| A γ=8 skip | +0.274 | +0.050 | +1.39 | +0.44 |
| B | +0.908 | +0.273 | +3.69 | +1.44 |
| diagnostic: off with `textureSampleGrad` | +0.104 | +0.002 | +0.348 | +0.038 |
| diagnostic: A γ=3 with all offsets zero | +0.585 | +0.055 | +1.78 | +0.45 |

Two runs gave the same medians within 0.01 ms at 1080p and 0.12 ms at 4K. At 4K the p10 to p90
range of A γ=3 is 3.54 to 3.73 ms.

- The cost is in the reads, not in the arithmetic. In perspective, explicit derivatives alone add
  0.10 ms at 1080p, three reads at one place 0.58 ms, and the scattered offsets another 0.18 ms.
  Anisotropic filtering at grazing angles makes every read expensive; face-on the same mode costs
  a fifth as much.
- Skipping small contributions pays. Over a triangle, the share of pixels that read one, two and
  three copies is 20%, 49% and 31% with γ = 3, and 61%, 34% and 5% with γ = 8 (computed from the
  weights). With γ = 8 the cost falls to about a third of A γ=3.
- Leaving the option in the shader costs ordinary materials 3.3% at 4K in perspective (0.511 to
  0.528 ms, p90 0.512 against 0.530). A material that does not opt in should use a shader
  without the option.
- B costs 0.1 to 0.6 ms more than A γ=3, for the nine table lookups.

### Memory and bindings

| | A | B |
|---|---|---|
| Extra textures bound | 0 by design (the prototype binds all 13 textures and both samplers in every mode, so it does not show this) | 8 (4 Gaussian maps, 4 tables), against a limit of 16 sampled textures per stage, plus a clamping sampler for the tables unless an existing one is reused |
| Extra lookups per pixel | 0, counted in the shader | 9 |
| Extra resident bytes, five 1K maps | 0 by design | 22.4 MB for the Gaussian copies (+80% over 28.0 MB) and 88 KiB of tables |
| Extra packed bytes | 0 | The Gaussian copies, unless every material using the texture opts in |
| Preparation | None | A rank transform per map at import, and its interplay with BC7, BC5 (metallic-roughness) and BC4 (not measured) |

## 5. Proposed limits

For criterion 7 of REQ-RND-085, on the RTX 2080 SUPER, with the perspective plane and the five
Rock051 1K maps of section 3 as the fixture until the engine's own test replaces it. Both time
limits are **pass times**: the GPU time between the timestamps at the start and end of the pass
that draws the surface, as the median of the differences paired within each frame (40 frames of
warm-up, 400 measured, modes in rotated order). Frame time is not judged.

1. **Ordinary materials:** the pass time of a material that does not opt in, in the shipped
   shader, is at most 1% above that of a shader built without the option, at 1920 × 1080 and
   3840 × 2160.
2. **Opted-in surface:** turning the option on adds at most **0.5 ms** of pass time at
   1920 × 1080 and **2.0 ms** at 3840 × 2160, against the same material with the option off in a
   shader built without it, for a surface covering the picture. 0.5 ms is 3% of a 60 Hz frame; the 4K figure scales it by
   the pixel count.
3. **Resources:** no auxiliary lookups, no extra binding, no extra resident or packed bytes.
4. **Reads:** the ceiling of 15 ordinary reads stays; it is reached in the worst path only.
5. **M5:** not measured. Its limits stay open until a run on the Mac.

For criterion 4 the numbers stand as written; the measurements show that they separate a plain
mix (fails at 70%) from a sharpened one (85% and more). Criterion 6 stays at 1/255.

Against these limits: **A with γ = 8 and skipping** meets the measured limit 2 (0.27 ms,
1.39 ms) and the numbers of criterion 4 (93%). Limits 3 and 4 hold for it by count in the shader,
not by measurement: the prototype binds every resource in every mode. Limit 1 is **not met by the
prototype**: with the option in the shared shader, ordinary materials pay 3.3% at 4K. Whether A
meets limits 1 and 3 is shown only by the engine, with a separate pipeline for ordinary materials
and one for A. A γ=3 misses limit 2 (0.77 ms, 3.13 ms), and so does its skipping variant (0.53 ms, 2.31 ms).
**B** misses limits 2 and 3. Its better contrast (96% against 93% on the fixture) does not
outweigh the time, the extra texture memory (+80% plus the tables) and the preparation, and it breaks the shapes of
structured textures.

## What it does not answer

- The published numbers of the three sources (section 1).
- Whether γ = 8 shows the triangle grid on ordinary textures in motion. It is visible on the hard
  square fixture. A measure for visible grid edges is not proposed here; the moving sequence of
  criterion 6's verification is where it shows.
- The time with block-compressed maps, in the engine's passes, with temporal accumulation, and on
  the M5.

## To decide

1. Read the three sources and add their numbers and limitations to section 1 before the decision
   record (ADR-0005 step 1).
2. Accept, change or reject the limits of section 5 (maintainer, G2).
3. If accepted: candidate A, with γ and the skipping threshold fixed in the decision record, and a
   separate shader for materials without the option.

## Reproduce

In `scratch/texrep/` on the branch `scratch/765-texture-repeat-prototype` at commit
`19d09fe663dd1daac69d6d8b0f72a0413a13a9f0`: `cargo run --release -- quality ../../assets/textures out`
and `cargo run --release -- timing ../../assets/textures out`. Each run takes under a minute on
this machine and writes the tables to `out/quality.txt` and `out/timing.txt`.

The square figure is `out/square-off-a3-b-a8s.png` unchanged. The rock figure is made from
`out/rock-off-a3-b-a8s.png`, four 640 × 360 panels side by side (off, A γ=3, B, A γ=8 skip): the
top 640 × 220 of each panel, arranged two by two in that order, saved as JPEG at quality 90.
