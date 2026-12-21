# ADR-0098: Highlights of normal maps are widened as large commercial renderers do: the spread goes into the roughness texture, and a material can let curvature widen on screen

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#840) was merged, which this record named as the maintainer's acceptance. Amended with the implementation (#759) |
| Date | 2026-12-15 |
| Serves | REQ-RND-057, REQ-RND-025. Issue #759. Supersedes ADR-0075 |

## Context

ADR-0075 kept the spread of a normal map as a third channel of the roughness texture, in BC7, for candidate 5 of the study. Measured before any code (#759):

- With BC7, the roughness of the 24 roughness textures of Sponza misses criterion 5 of REQ-RND-025 with the settings the engine uses: 37.4 dB at worst with `very_fast`, where 38 dB are needed.
- The setting `basic` meets it, with 44.6 dB on average and 40.0 dB at worst, but takes 40.6 s for the 24 textures on the GPU encoder of the engine (RTX 2080 Super). Criterion 8 allows 10 s more for the first start, of which 4.9 s are used.
- A texture of its own would need about 64 MB more than criterion 1 of REQ-RND-025 allows.

The maintainer decided to do what is the practice of the large commercial renderers, and not a way of the engine's own (#759, 2026-12-15).

## Research

What they do, from their documentation and their code:

- **Texture side.** One renderer adjusts the roughness texture as it is built, with the normal map named on it. It "measures the difference between the current pixel in the normal map [at the matching size] to the corresponding pixels in mip 0", and adds roughness to that size of the roughness texture. The result is the same in all directions. The normal map must be as large as the roughness texture or larger, with the same texture coordinates. Another renderer reads the length of the mean normal and turns it into a variance (`0.25 / kappa`, from the von Mises-Fisher distribution) that is added to the square of alpha. Both go back to the length of the mean normal (Toksvig 2005; NVIDIA, *Mipmapping Normal Maps*, 2006). No extra channel is kept: the roughness itself is wider.
- **Screen side, for curvature.** Two renderers widen the highlight from the change of the **geometric** normal between neighbouring pixels (Kaplanyan et al. 2016, Tokuyoshi and Kaplanyan 2019): `variance = σ² · (|∂n/∂x|² + |∂n/∂y|²)`, and `alpha² += min(2 · variance, threshold²)`. The normal of the normal map is not used for it. One of them has `σ² = 0.15` and `threshold = 0.2` as defaults, the other one advises `σ²` of at most 0.25. In all of them it is a choice of the material and off by default: an option of the material, a part that is added to the material, or a flag that is false unless it is set.
- **Temporal anti-aliasing** hides what is left.

In the study, the texture side is candidate 1, with the spread `2 (1 − r) / r` of Toksvig. The screen side was measured as candidates 2a and 2b, but with the normal of the normal map, not with the geometric normal. The test panels of the study are flat, so the screen side adds nothing there, and the panels show candidate 1. In the model: limits A, B and D are missed on 2, 1 and 2 panels, C on 13, and E on none. On smooth surfaces it has the haze that candidate 5 was chosen against, and its FLIP is worse than today's on 8 of the 20 panels.

## Options considered

1. **As the commercial renderers do**: the texture side and the screen side together.
2. **ADR-0075 with BC7 `basic`**: misses criterion 8 of REQ-RND-025.
3. **Candidate 5 with a texture of its own**: needs a higher limit of memory.

## Decision

Option 1.

- **The importer** builds the roughness texture of a material from its normal map too. From the second size on, the roughness of each texel becomes `(ρ⁴ + s)^(1/4)`: `ρ` is the roughness of that size as today, and `s` is the spread `2 (1 − r) / r` of the full-size directions of the normal map that the texel covers, written as the square of alpha. The full size of the roughness texture keeps its values, unless the normal map is larger. The format stays BC5, or `Rg8Unorm` without compression.
  - This holds when the normal map has the same texture coordinates and is at least as large. Otherwise the roughness texture is built as today, and the importer says why in the log.
  - A roughness texture that is used with two normal maps gets a texture for each.
  - A material with a normal map and without a roughness texture gets only the screen side, as in the commercial renderers.
  - The kept file of the roughness texture depends on the normal map too.
- **The shaders** (`gbuffer.wgsl`, `forward.wgsl`) add `min(2 · 0.15 · (|∂n/∂x|² + |∂n/∂y|²), 0.2²)` to the square of alpha where the material has `curvature_widens_highlights`, which is off by default. `n` is the geometric normal of the triangle, before the normal map. The roughness that is written to the G-buffer and used by all light, the sky and the reflections on the screen is the widened one. Nothing else in the G-buffer changes.

### Amendment with the implementation

The first version of this record had the screen side on for every material. Built that way, it fails a test of REQ-RND-021: on a smooth metal sphere, temporal anti-aliasing comes to 0.78 of the error without it, where 0.5 is the limit; with the screen side off it comes to 0.15. The widening depends on the size of the pixel, so a smooth curved surface gets blurrier than the picture with 16 samples. The research above had missed that the commercial renderers have it off by default, and the maintainer chose to do the same (#759, 2026-12-15).

## Consequences

- Seen from afar, a normal map no longer sparkles, and its brightness is close to the reference. In the model the brightest pixel goes from up to 56 times that of the reference to at most 2.35. That remaining 2.35 is at one texel per pixel, where nothing is added.
- Smooth surfaces with a normal map get a haze around their highlight from afar, and limit C of REQ-RND-057 is missed on more panels than with candidate 5.
- Curved surfaces of a material that turns the setting on sparkle less, with or without a normal map. Their highlight is a little wider where the curvature changes fast between pixels. Flat surfaces stay the same, bit for bit, and materials without the setting are drawn as before.
- No more memory, no change of format, and no more time at the first start than building the mipmaps of the normal map once more for its spread.
- The spread is exact only when the roughness factor of the material and `normal_scale` are 1. The commercial renderers have the same limit.
- The G-buffer and the reflections on the screen do not change.
