# ADR-0133: A reflection on the screen reads the scene as wide as the cone of the surface's lobe

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#1044) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-16 |
| Serves | REQ-RND-079. Issue #1030, found in the third user review |

## Context

Checked on `develop` at ec409a17:

- The reflections on the screen (`ssr_raymarch.wgsl`) trace one ray for each traced pixel, along the mirror direction of the pixel's normal, for surfaces up to roughness 0.5 at the medium tier (one ray for four pixels) and 0.6 at the high tier.
- The resolve (`ssr_resolve.wgsl`) read the scene where the ray hit: one sample below roughness 0.1, and nine samples within `roughness × 2` pixels above it. A copy of the scene was made for it, with one size.
- The Room's floor has roughness 0.45 to 0.49 and a normal map. Under each wall lamp it showed white sparkles (44 pixels in the area under the lamps at frame 300), in the game and in the demo alone. With the reflections off there were none; without bloom 57, and without the temporal smoothing 251. The direct light of the lamps on the floor was not the cause.

## Options considered

1. **Clamp the light that a ray brings back.** Simple and cheap. It takes light away from every bright reflection, also those that are right, and the threshold depends on the exposure.
2. **Weigh the rays that a pixel mixes by `1 / (1 + brightness)`** (Karis 2014), as the temporal smoothing and the bloom do. It takes a lone bright ray down among dark ones; but at the medium tier a pixel at the place of a ray takes that ray alone, and at the high tier every pixel does, so the sparkles stay.
3. **Read the scene as wide as the cone of the lobe at the hit** (cone-traced reflections: Uludag, *Hi-Z Screen-Space Cone-Traced Reflections*, GPU Pro 5, 2014; Stachowiak, *Stochastic Screen-Space Reflections*, SIGGRAPH 2015, filters the colour by the same footprint). The copy of the scene gets its smaller sizes; the resolve reads the size whose pixels are as wide as the cone. A small bright light near the hit is spread over every pixel whose ray lands within the cone of it, as a rough surface spreads it; a mirror reads the full size as before.
4. **Rays sampled from the lobe, reused between neighbours and over time** (Stachowiak 2015). The way of the highest quality, and a rewrite of the tracing, the resolve and their temporal filter.

## Decision

Option 3.

- **The copy** of the scene that the resolve reads has its smaller sizes, down to a few pixels on its short side (9 sizes at 1440 rows). Each is made from the one before with the 13 samples of Jimenez 2014, as the bloom does: a box of 2 × 2 draws a bright light in the largest sizes as a square.
- **The width of the cone**: GGX has the half vector within `atan(alpha)` of the normal for half of its light, so the reflected direction is within twice that angle. On the screen the cone is `2 · L · tan(2 · atan(alpha))` pixels wide, with `L` the length of the ray on the screen in pixels. The resolve reads the size `log2` of that width, between two sizes, from the first to the last.
- The nine samples of the resolve for rough surfaces are gone: the size does their work.

## Consequences

- No sparkles under the Room's lamps (39 to 51 in each of frames 300 to 304 before, none after, in the same area, and none that flicker); the mean of the lower third of the picture rises by about 2 %, the light of the sparkles that the picture clipped to white, spread.
- A rough surface shows a small bright light as a glow, as a shipped renderer does, and a lamp's glow on the Room's floor stays where it was.
- Option 1 and option 2 are not needed for this; option 4 stays the way to go further, with the copy's sizes kept.
- The smaller sizes cost eight draws of a full-screen triangle into a third of the pixels of the picture together, each with 13 samples; the resolve reads one sample in place of one to nine. Measured in the pull request.
- The length of the ray on the screen is not its length in the world: a ray that runs along the view is wider on the screen than it should be, and one across it narrower. Cone-traced reflections take that approximation.
- Rays that hit nothing still bring back nothing: the glow of a light with nothing around it on the screen is no wider than the light.
