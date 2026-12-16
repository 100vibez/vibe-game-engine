# REQ-RND-079: A reflection on the screen brings back the light of the cone of the surface's lobe

| Field | Value |
|---|---|
| ID | REQ-RND-079 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1030, found in the third user review; `docs/decisions/ADR-0133-reflections-read-as-wide-as-their-cone.md` |
| Crates | `vibe-renderer` |

## Requirement

The resolve of the reflections on the screen SHALL read the light that a ray hit from a copy of the scene filtered as wide as the cone of the surface's lobe at the hit, so that a rough surface spreads a small bright light into a glow instead of mirroring it in the few pixels whose normals aim at it, and a smooth surface stays as sharp as before.

## Rationale

White sparkles stood on the Room's floorboards under both wall lamps, in the game and in the demo alone (third user review). The floor's roughness is about 0.47, under the 0.5 above which the reflections on the screen are not traced. Each pixel traced one ray along the mirror direction of its normal and read the scene where it hit, blurred by at most a pixel. Where the bumps of the floor aimed a ray at a lamp's glass, of thousands of times the light of the wall around it, that pixel got the lamp: a few pixels, changing with the jitter of each frame, which the temporal smoothing could not take away. With the reflections off there were none (44 in the area under the lamps against 0). A surface of that roughness mirrors a lamp as a broad glow.

## Acceptance criteria

1. A metal floor of roughness 0.45 under a small light of 400 times the light of the scene, in front of a dark wall, at 480 × 270 with the reflections of the medium tier: in the 120 × 70 pixels around the light's mirror image, no pixel brighter than 0.1 is brighter than twice the median of the 7 × 7 pixels around it. (Before: 35.)
2. The same floor still reflects the light: the mean of those pixels is more than 0.002 above that of the same picture with reflections of the sky only.
3. A floor of roughness 0.05 keeps the reflection sharp: the brightest pixel of that area is more than four times its mean.
4. The demo's Room seen from its start, frames 300 to 304 at 2560 × 1440: no sparkle in the floor under the wall lamps (pixels more than twice the median of their 7 × 7, above 0.25 linear; 39 to 51 in each frame before), none of them flickering from one frame to the next, and the mean of the lower third of the picture within 3 % of the one before. The mean rises by about 2 %: the light of the sparkles, which the picture clipped to white, is spread instead.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_079_a_rough_floor_spreads_a_small_bright_light` in `crates/vibe-engine/tests/render_features/reflection_cones.rs` |
| 3 | `req_rnd_079_a_mirror_stays_sharp` |
| 4 | Pictures of the demo before and after in the pull request; sparkle counts with the script given there |

## Notes

The width of the cone holds half of the lobe's light: the half vector of GGX lies within `atan(alpha)` of the normal for half of it, so the reflected direction lies within twice that. Its width on the screen is taken from the length of the ray on the screen, as cone-traced reflections do (Uludag 2014).
