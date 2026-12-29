# ADR-0225: Light through thin surfaces takes the place of the emission, and cutouts keep their coverage at import

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-28 |
| Serves | [REQ-RND-154](../requirements/rendering/REQ-RND-154.md), issues #1391 and #1668 |
| Rests on | [ADR-0154](ADR-0154-light-through-thin-glass.md), [ADR-0218](ADR-0218-looks-of-surfaces.md), [ADR-0223](ADR-0223-a-clear-coat-over-a-material.md) |

## Context

Leaves lack two things in the picture. Against a low sun their backs stay dark, where a real leaf glows in its own colour, and in the distance their tips drop out against the sky.

For the first, a surface needs one more value for each pixel: the share of the light that passes through it, by colour. There is no room for it. The row of an object has 17 vectors that are all in use. The deferred surface data has four pictures of 32 bytes a pixel together, which is what every device gives. The forward shader reads 16 textures, the limit of every device.

For the second, the smaller sizes of a cutout picture have to cover what the full size covers.

## Options considered

Where the share lives:

1. **In the place of the emission.** A thin surface sends out no light of its own. Its share is in the row where the emission is, with the strength of the emission at zero, in the texture slot of the emission, and in the picture of the deferred data that holds the glow, where a minus sign on the fourth number marks the pixel. Nothing grows.
2. **A fifth picture of deferred data and a longer row.** Every pixel of every frame pays four or eight bytes, and every shader that has the row changes, for a value that few surfaces have.
3. **Thin surfaces drawn by the forward shader after the deferred lighting.** No room is needed. A wood of leaves is then lit one object at a time, with all lamps for each, which is what deferred lighting is there to avoid, and the passes that read the deferred data (occlusion, reflections) do not see the leaves as lit.
4. **In the metalness or in the reflectance of the deferred data.** The reflections on the screen read both, so they would take a leaf for a metal.

How the light is spread on the near side: evenly, with the cosine of the light on the far side, as `KHR_materials_diffuse_transmission` describes it; or with a wrap that lets light from the side through, which looks softer and is not what a file means.

How a cutout keeps its coverage: scaled alpha in the smaller sizes at import; alpha to coverage, which needs surfaces drawn with several samples a pixel; or a sharper alpha in the shader, by the distance.

## Decision

- **The share takes the place of the emission** (option 1), in the row, the texture slot and the deferred data. Flag bit 7 of a row marks a thin surface, and bits 16 and 17 say whether the picture gives a colour, a factor in its alpha, or both.
- **The light is spread evenly**, with the cosine on the far side. The near side reflects less by the largest channel of the share.
- **The shadow of the sun is looked up once**, for the surface, and serves both sides. The contact shadows of the screen are not asked for the light that passes.
- **Three levels**, in `RenderConfig::light_through`: all light; the directional lights alone, which reads no texture and is written with the GPU of a phone in mind; none. With none, the lighting of a surface has no code for it; reading the row and its picture stays. The code is in the shader from the first thin material on, as that of the clear coat is (ADR-0223): a scene without one pays nothing.
- **Cutouts keep their coverage at import.** The alpha of each smaller size is scaled so that the share of its texels that the material draws is the nearest to that of the full size which the size can have: texels of one alpha go together, none drawn is one of the choices, and of two that are as near the larger is taken. The cutoff is that of the material over the alpha of its colour factor, which the shaders multiply in; an opaque texel that is drawn stays opaque. Beyond that, what is drawn is lifted clear of the cutoff: with the drawn texels just at the cutoff, a thin shape is lost where the filter of the texture mixes two sizes (measured: of a quarter covered by blades one texel wide, 13 to 17 of a hundred were left between two sizes, and 25 to 30 with the lift). The texture belongs to the picture and the cutoff: a picture that a blended material shows as well is made twice.

## Consequences

- A thin material cannot glow, and cannot be clear glass. The reader says so in the log.
- A clear coat can lie over a thin material: the light that passes is under the coat, as the colour of the material is.
- The frame is put together again when the first thin material is drawn, which takes the time of compiling the shader of surfaces once.
- For a share that is not white the near side keeps a little more light than the extension gives it: the largest channel is less than the factor.
- A pass that reads the glow of the deferred data must know the sign. Today the deferred lighting is the only one. The marked number is never zero: an occlusion of a thin surface below 1/128 is read as 1/128 by the deferred lighting.
- The far side of a thin surface gets the light of the sky of its side, or what the probes give the near side where they know the place. A leaf in a room with probes is right; a leaf under a crown that is lit by probes is too dark from below.
- The form of a model has version 5: a pack that was built before has to be built again.
- A picture that is cut by one material and blended by another takes its memory twice.
- No path has alpha to coverage. It belongs to a surface path with several samples a pixel, when there is one.

## Evidence

`crates/vibe-renderer/src/shaders/surface/through_*.wgsl`, `crates/vibe-renderer/src/pbr/through.rs`, `crates/vibe-assets/src/gpu_texture/coverage.rs`; the extension `KHR_materials_diffuse_transmission` of glTF; I. Castaño, *Computing Alpha Mipmaps*, 2010. The cost is in the pull request of #1391.
