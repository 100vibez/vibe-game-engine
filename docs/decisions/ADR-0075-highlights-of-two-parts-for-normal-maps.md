# ADR-0075: The spread of a normal map widens the highlight in two parts; it is kept as the third channel of the roughness texture

| Field | Value |
|---|---|
| Status | Superseded by ADR-0098 on 2026-12-15. It was accepted with #806, and nothing of it was built: BC7 for the roughness texture missed criteria 5 and 8 of REQ-RND-025, see ADR-0098 |
| Date | 2026-12-15 |
| Serves | REQ-RND-057, REQ-RND-025. Issue #759, study `devlog/research/study-normal-spread.md` (pull requests #772, #785, #797) |

## Context

Checked on `develop` at 88f4228d:

- A normal map is kept with two channels, X and Y: BC5, or `Rg8Unorm` without compression. Z is calculated in the shader. The smaller sizes of the map are averages brought back to length 1 (`gpu_texture/mipmaps.rs`). How much the directions inside a texel differed is lost.
- A pixel far away reads a small size and gets one direction. The highlight is as narrow as that of one flat texel. On the panels of the study, a surface with roughness 0.1 is up to 1.67 times too bright, its brightest pixel up to 56 times that of the reference, and it flickers up to 5.3 times as much.
- The roughness texture is kept with two channels, roughness and metalness: BC5, or `Rg8Unorm`.
- The G-buffer keeps the roughness in red of `Rgba8Unorm`, and in green, blue and alpha the colour reflected at normal incidence (F0). F0 is `mix(0.04, base colour, metalness)`, and both are in the target of the base colour too. Readers: `deferred.wgsl` reads red, `ssr_raymarch.wgsl` red, and `ssr_resolve.wgsl` red and F0.
- The textures of the base scene of Sponza take 1,678 MB, and REQ-RND-025 allows 1.6 GiB, which is 1,718 MB. In that scene each of the 23 normal maps has a roughness texture of the same size (4096 × 4096), with the same texture coordinates. One normal map is used with two roughness textures.

The maintainer chose candidate 5 of the study as a first step, after its second round (#797): it misses limits A and C of the study, and the requirement keeps them as they are.

## Research

The study has the sources and the numbers. In short:

- **The spread** of the directions in a texel follows from the length *r* of their mean: `2 (1 − r) / r` is added to the square of alpha (Toksvig 2005, formula 1, for both directions).
- **One wider GGX** (candidate 1) puts too much light in its tail on smooth surfaces, where the material's alpha is much smaller than the spread: a haze around the highlight, 10 to 30 times too bright there.
- **The exact shape** is a sum of Beckmann distributions (d'Eon 2023: a GGX is a gamma superposition of Beckmann distributions, and a spread widens each of them). Too slow for a frame.
- **Two parts** (candidate 5): `k · GGX(a) + (1 − k) · Beckmann(a)`, with `a` the square of alpha with the spread, and `k` the material's square of alpha divided by `a`. The way spectroscopy draws a peak with a tail that is blurred (the pseudo-Voigt profile). Without a spread `k` is 1, and the highlight is that of today, bit for bit. On the 20 counted panels its mean FLIP is 0.23, against 0.22 for the exact shape and 0.36 today.

## Options considered

### 1. Where the spread is kept

1. **The third channel of the roughness texture.** Roughness, metalness and spread in BC7, which has the same size as BC5. No new texture and no more samples. The spread depends on the normal map, so the importer reads both images. A material with a normal map and no roughness texture gets one. BC7 has less exact channels than BC5 with two: criteria 5 and 6 of REQ-RND-025 decide.
2. **A texture of its own, BC4.** Exact and simple. The full size of the map has no spread, so only the sizes from the second on are needed. In Sponza about 64 MB more, about 1,742 MB: over the 1.6 GiB of REQ-RND-025. One more texture and one more sample in both passes.
3. **The third channel of the normal map.** BC7 in place of BC5. In the study of compression, BC7 was 3.2 to 4.9 degrees off in the four worst normal maps of Sponza, and criterion 4 of REQ-RND-025 allows 4.
4. **Nothing kept: the length of the mean, read in the shader.** Not possible while the map keeps X and Y only, and the smaller sizes are brought back to length 1.

### 2. How it is written in 8 bits

1. **The fourth root of the spread**, as the roughness is the fourth root of the square of alpha. A spread of 0.001 gets about 45 steps below it, and the error of one step is about 9%. Spreads above 1 are written as 1.
2. **The square root.** The same spread gets 8 steps, and one step is an error of 25%.
3. **The spread itself.** The smallest step is 0.004, more than the whole square of alpha of a surface with roughness 0.2.

### 3. What the G-buffer keeps

1. **Red: the roughness with the spread, green: the roughness of the material.** Every reader of red (the light of the sky, the reflections on the screen) gets the wider roughness. Only the light of the lamps needs green, for `k`. F0 is calculated from the base colour and the metalness, where it is needed.
2. **Red as today, the spread in green.** The reflections on the screen and the light of the sky keep the narrow roughness. They then flicker where the lamps no longer do.

### 4. What the spread widens

1. **The light of the lamps with two parts, the light of the sky and the reflections on the screen with the wider roughness.** The sky is filtered by roughness into sizes of a cube map. That filter is a GGX, so it gets one number and no tail.
2. **The lamps only.** That is all the study measured.

## Decision

Option 1 for each.

- **The importer** writes the spread of each size of the normal map into the third channel of the roughness texture of the same material, from the second size on. The full size has none. The spread of a texel is that of the full directions it covers (`levels` of `tools/reference/src/highlights/candidates.rs`), with the normal map at scale 1. The roughness texture becomes `MetallicRoughnessSpread`: BC7, or `Rgba8Unorm` without compression.
  - A roughness texture that is used with two normal maps gets a copy for each.
  - A material with a normal map and no roughness texture gets one. Roughness and metalness are 1 in it, so the factors of the material decide, as today.
  - When the two textures differ in size or texture coordinates, no spread is written, and the material looks as today. The importer says so in the log.
  - The cache of a roughness texture depends on its normal map too: a change of either makes it again.
- **The shader** adds the spread, times the square of `normal_scale`, to the square of alpha. For small slopes that is the spread of the scaled map.
- **The G-buffer** keeps the roughness with the spread in red and that of the material in green. `ssr_resolve.wgsl` calculates F0 from the target of the base colour.
- **The light of the lamps** is `k · GGX(a) + (1 − k) · Beckmann(a)`, with the visibility term of Smith for `a`. Without a spread it is the code of today.

### Before the code is merged

The plan of the study holds for the implementation, measured on the engine itself and not on the model:

- REQ-RND-025, criteria 1, 5 and 6, with BC7 for the roughness texture. **If one is missed, the work stops** and the maintainer decides. The limits stay.
- The limits A to I of the study, as REQ-RND-057 lists them. A and C were missed by the model, and are reported as they come out.
- Whether 8 bits are enough for the smoothest surface of the study: the same panels, with the spread as 8 bits and as a float.

## Consequences

- Seen from afar, a normal map no longer sparkles, and its highlight keeps its brightness. In the model, the brightest pixel is at most 1.08 of the reference where a smaller size is read, in place of up to 56 times.
- Close by, where the full size is read, nothing changes. A material without a normal map also stays the same, bit for bit.
- Limits A and C stay missed. One number for the spread cannot meet C: the exact shape misses it on the same 9 panels. A smooth surface with steep bumps also loses true glints, down to 0.28 of the reference's brightest pixel.
- Memory: no more in Sponza. A material with a normal map and without a roughness texture gets a roughness texture, of the size of the normal map. Without compression, the roughness texture takes four bytes per pixel in place of two.
- Import: the roughness textures of normal-mapped materials are compressed again. Making their spread reads the full normal map once.
- Each pixel: one `exp` more for each lamp in the light of the lamps, and one more sample of the base colour in `ssr_resolve.wgsl`.
