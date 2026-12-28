# ADR-0224: What the rays of a reflection brought back is a picture with smaller sizes, read as wide as the cone

| Field | Value |
|---|---|
| Status | Proposed. Accepted when the pull request that adds this record is merged |
| Date | 2026-12-28 |
| Serves | REQ-RND-153. Issue #1318, with the design in its comment of 2026-12-28 |

## Context

Checked on `develop` at e0aafb0b:

- The search (`ssr_raymarch.wgsl`) sends one ray for each traced pixel, along the mirror direction of that pixel's normal: one ray for four pixels at the low and the medium level, one for each pixel above. Its answer is where the ray hit and a confidence, which falls towards the edge of the screen, with the length of the ray and towards the limit of roughness. A ray that was sent and hit nothing has confidence 0.
- The resolve (`ssr_resolve.wgsl`) read the light of a hit from the copy of the scene, as wide as the cone of the lobe (ADR-0133), and mixed the answers of the four rays nearest to the pixel.
- So the border between a reflection from the screen and the reflection of the sky or a probe was one or two pixels wide at every roughness. The cone at the same place is `2 · L · tan(2 · atan(roughness²))` pixels wide for a ray of `L` pixels on the screen: 0.09 `L` at roughness 0.15, 0.36 `L` at 0.30, 0.77 `L` at 0.43. ADR-0133 named this as left open: "Rays that hit nothing still bring back nothing".
- On a flat surface the border is a sharp outline in a blurred image. On a curved or bumpy one neighbouring pixels aim apart, some hit and some miss, and the borders are islands with hard edges (issue #1318).

## Options considered

1. **Many samples of the answer in the resolve.** A handful over tens of pixels draws faint copies of the border, not a blur. A trial of this kind with a history measured 6 to 10 ms at 1440 rows (issue #1318, 23 December).
2. **Rays spread over the lobe, reused between neighbours and over frames** (Stachowiak, *Stochastic Screen-Space Reflections*, SIGGRAPH 2015; option 4 of ADR-0133). The trial of 23 December was of this family and missed its picture gates in motion.
3. **Filter what the rays brought back before it is read**, as ADR-0133 filters the scene (the same family: Uludag, *Hi-Z Screen-Space Cone-Traced Reflections*, GPU Pro 5, 2014, filters the visibility with the colour). The maintainer chose this in issue #1318.

## Decision

Option 3, as the design in issue #1318 describes it. Where the design left a choice, it is named.

- **The search** is unchanged.
- **A picture of what the rays brought back** (`ssr_gather.wgsl`, `ssr/gathered.rs`), one pixel for each ray: the light at the hit times the confidence of the ray, and the confidence, in four half floats; and the length of the ray on the screen times the confidence, and 1 where a ray was sent, in two half floats. The sky and surfaces over the limit of roughness send no ray and write nothing.
- **Smaller sizes** of that picture, down to a few pixels. Each pixel of a size is the mean of the four pixels of the size before that it covers (`ssr_gathered_mips.wgsl`). *Choice:* the design proposed the 13 samples that the copy of the scene uses. Those reach into the pixels around, and a pixel of the depth pyramid, which has the nearest depth of exactly its own four, then no longer says what a pixel of this picture holds. With the mean of four, the two pyramids have the same pixels. This reasoning was not put to a clean measurement: the form with 13 samples was run only on a scene that also showed two other effects.
- **The first size is as large as the rays or larger**: each side is rounded up to a multiple of the width of a pixel of the last size (64 by 40 more rays for 960 by 540). Sizes that round down, as those of a picture do, leave rows at the lower edge of the screen that the smaller sizes do not cover, which is where the road in front of a car is; on a picture of 270 rows the lowest 46 showed a flat band. Where the picture is larger than the rays it holds nothing, like a place that sent no ray.
- **The resolve** reads the mean length of the rays of the whole picture, of the rays within 32 of the pixel, and then of those at the size that this length gives, each mixed with the one before where few rays hit; it takes the width of the cone from that and from the pixel's own roughness. A pixel that no ray near it hit anything for can still be inside the border of a reflection whose rays are long: stopping at the first look drew a step at the edge of what it saw. It reads light and confidence at the size whose pixels are as wide as the border should be, between two sizes and between the four nearest pixels of each. The mean is divided by the part that sent a ray: the sky and a matte kerb beside a wet road are no part of the road's reflection.
- **Not across surfaces.** Each pixel of a size that the resolve mixes is weighed by whether the nearest thing in it lies in the plane of the resolved pixel: the nearest depth of the depth pyramid at the same size, set at the middle of that pixel, has to lie within 1.5 to 3 times half the pixel's width of the plane. A pixel that covers the surface alone is at most once that far away. The plane is that of the shape, from how the place changes to the next pixels of the screen, not that of a normal map. *Choice:* where pixels of a size are left out, the part of the answer that they leave open is asked of the next smaller size, down to the second, and only what is still open then is taken from the four nearest rays as before. Falling back to the nearest rays at once put a ring of the old sharp borders around every body, as wide as the largest pixels that touch it: on the floor of criterion 3 it changed the floor 4 pixels beside the body by 12 %.
- **Two blurs.** The light at a hit is spread by the copy of the scene, and the picture by its sizes. *Choice:* each takes the cone's width divided by √2, so that the squares of the two widths add up to the square of the cone's (`ssr_cone.wgsl`). A mirror reads both at their first size.
- **Sharp where the cone is narrow.** Where the border is narrower than one ray's pixel, the pixel takes the four nearest rays as before, with the light of each read as wide as the whole cone: a mirror is as sharp as it was.
- **A second layer.** The resolve has one function that answers "the reflection from the screen for a layer of this roughness on this pixel" (`reflection_of`). A clear coat asks it a second time with the coat's roughness. The search has one place where the roughness that decides whether a ray is sent is read; with a coat that has to be the lower of the two.
- **Levels.** Medium, high and ultra have the picture. *Low does not*: no picture, no pass, and the old read of the four nearest rays. For a sharp border to be nearly right there, the low level sends rays from surfaces up to roughness 0.15 (0.3 before), where the cone is under a tenth of the ray's length; a rougher surface keeps the reflection of its probe or of the sky. `SsrSettings::cone_borders` is the choice, on by default, and settings written before it read with it on.

## Consequences

- The mirror image of a straight edge on a floor of roughness 0.4 has no step of more than 5 % of the whole between two pixels (26 % before, medium level), and goes from 10 % to 90 % over about the width of the cone. A floor of roughness 0.05 is unchanged. Figures and pictures of the example scenes are in the pull request.
- The low level changes its pictures: surfaces between roughness 0.15 and 0.3 lose the reflection from the screen there.
- The cost is one draw of a triangle over the picture of the rays and one for each smaller size, each with four reads of two pictures, and in the resolve two reads for the size and 24 for a pixel that no body is near. Memory: six half floats for each ray, a third more for the smaller sizes, and up to a quarter more for the rounding up (7 % at 960 by 540 rays wide, 19 % high). Measured in the pull request.
- The mean over the rays of neighbours is the mean over the lobe only on a flat surface, and with the lengths on the screen that ADR-0133 already takes for lengths in the world. Beside the foot of a body that stands on a rough floor, the neighbours' rays are short and the pixel's own is long: the blurred image of the body reaches wider than the lobe would take it.
- At the edges of the screen a pixel of a large size is repeated outwards, as in every picture with smaller sizes: the reflection is flat over the last half of such a pixel.
- The depth pyramid of a picture whose size is not a power of two has rows and columns at its far edges that its smaller sizes do not cover. There the resolve asks the last pixel of the size, which is the surface a little farther up; where that is too far from the plane, the next smaller size answers.
- What is not on the screen is still not reflected, and each pixel still has one ray. Option 2 stays the way to go further.
- Issue #1315 (rays that hit nothing walk all their steps) and issue #1461 (a material cannot be left out of the search) are untouched.
