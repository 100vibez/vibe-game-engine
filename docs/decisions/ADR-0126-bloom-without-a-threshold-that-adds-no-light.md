# ADR-0126: Bloom spreads a part of all light, without a threshold, and takes the light of the glow from the picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#990) was merged, which this record named as the maintainer's acceptance |
| Superseded in part | By [ADR-0177](ADR-0177-bloom-of-a-scene.md): the equal weights of five levels, `intensity`, and the average of Karis. No threshold and no added light stay |
| Date | 2026-12-15 |
| Serves | REQ-RND-076. Issue #969, found in #922 (pull request #968) |

## Context

Checked on `develop` at 999e14ab:

- **The bloom pass** (`bloom.rs`, `bloom.wgsl`) reads the picture at full size after temporal anti-aliasing. The first of 5 levels, at half size, takes the light above a threshold with a 13-tap filter and the average of Karis against fireflies; each further level halves the size again. Going back up, each level adds a 9-tap tent filter of the level below it (additive blending), so the first level holds the sum of all five blurs. The threshold is compared with the light after the automatic exposure (REQ-RND-023, criterion 5) and the camera's exposure, which the light already holds. `BloomSettings::default()`: threshold 1.0, knee 0 (a hard threshold), intensity 0.04, 5 levels.
- **The tone mapping** added `bloom · intensity` to the picture before the exposure factor and the curve.

**Measured.** The demo at 2560 × 1440, with the tone mapping shader of a copy of the sources (REQ-RND-074) writing the log of the light before the curve into the picture:

| | Light after the exposure | Pixels at 1.0 or more | Bloom on against off |
|---|---|---|---|
| Courtyard, player's start, EV100 13 | sky 0.30, sunlit front of the house 0.41, the brightest 1 % 0.45 | 0.04 % | 0.08 levels of 255 on average, 0.3 % of the pixels by more than 2 |
| Room, from (1.0, 2.5, −4.8) toward its lamps, EV100 7.2 | lamp shade 14, window 2.5 to 3.6 | 2.6 % | 0.9 levels on average, up to 203 around the ceiling lamp |

Two runs of the same program differ by 0.1 levels on average in the Courtyard and 0.6 in the Room. In daylight, bloom did nothing that can be seen: a scene exposed for daylight has nothing above 1.0 but small specular highlights.

## Research

- **Jimenez 2014**, SIGGRAPH course Advances in Real-Time Rendering in Games, the bloom of a shipped game, which this one follows: the same 13-tap downsampling with the average of Karis on the first level, and the 3 × 3 tent filter going up. With physically based light the range is high enough that no threshold is needed; the blurred bloom is mixed in with a small weight, 0.04.
- **The published implementation of that method** (learnopengl.com, "Phys. Based Bloom", 2022): no threshold ("we do not use a color threshold, but instead downsample and blur directly on the HDR color buffer"), 5 or 6 levels summed by additive blending, and `mix(hdr, bloom, 0.04)`. Because the levels are summed and not averaged, an even area becomes 1 + 0.04 · (levels − 1) as bright: 16 % with 5 levels.
- **A threshold with a soft knee** (the quadratic curve that this shader has): it makes only light above a level glow, which is a look and not what a lens does, and it depends on the exposure. Its formula assumes a knee no wider than the threshold; with a threshold of 0 and a knee of 0.9 it made light below 0.45 stronger.
- **Lens scatter**: a real lens spreads a small part of all light (veiling glare, a few percent); the glow of a lamp is that part, seen because the lamp is much brighter than what is around it.

## Options considered

1. **Lower the threshold** (to 0.3, say): the Courtyard's sky and walls would glow, the picture of a scene would depend on where its exposure puts the threshold, and the cut remains a hard line in the light. Rejected.
2. **The published method as it is**: no threshold, `mix(scene, sum of levels, 0.04)`. Every picture with bloom becomes 16 % brighter, which changes the exposure that a camera's EV100 gives (REQ-RND-047). Rejected.
3. **No threshold, and the published weight of each level, without adding light** (chosen): `mix(scene, average of the levels, 0.04 · levels)`. Around a bright light the glow is that of the published method; an even area stays as it is.
4. **No threshold, and 0.04 of the average**: also adds no light, but the glow is a fifth of the published one. Around the Room's ceiling lamp the glow was much weaker than before; the issue asks for a clear one. Rejected.

## Decision

- `BloomSettings::default().threshold` is 0. The shader lets all light through when the threshold is 0 or less, and limits the knee to the width of the threshold.
- `intensity` is the part of the light that each level spreads, 0.04 by default as published. The tone mapping mixes the average of the levels (the sum, divided by the number of levels) into the picture with the weight `intensity · levels`, at most 1: with 5 levels a fifth of the light of each pixel is spread around it, and four fifths stay sharp. The mix is in the light before the exposure, as before.
- With a debug view (depth, overdraw, the shadow maps), which replaces the picture after bloom, the glow of the scene is not mixed in.
- Nothing else changes: the levels, the filters, the average of Karis, the passes and their cost.

## Consequences

- The Courtyard shows a faint glow where the sky meets the roofs and around the sunlit walls: bloom on against off is now 1.5 levels of 255 on average, 18 % of the pixels by more than 2 and 3.5 % by more than 8. The Room's ceiling lamp has a clear glow, as wide as before and a little softer, and the window spreads its light onto the wall around it. Pictures in the pull request.
- An even area is the same with and without bloom. Fine detail loses up to a fifth of its contrast against its surroundings, and a small dark area in a bright one is lifted: in the editor's test of REQ-EDITOR-144, the shadow of a box of 4 × 4 m on a sunlit floor has 0.046 of light (the floor in the sun 0.33) seen from 150 m above, where seen from 15 m it has 0.022: from far away the shadow is small on the screen and the glow of the sun around it fills it. That test compares views of different sizes on the screen, so its part for distances now turns bloom off, as it turns off the air. A smaller `intensity` gives less of this veil and a weaker glow.
- Pictures with bloom change: those of the benchmark that have bloom (`scripts/same_pictures.sh`, see the pull request), and every project that has bloom on, among them the demo. The counts of the benchmark do not change: the same passes and resources.
- A game that set `intensity` for the old meaning gets a stronger glow per unit: the old intensity multiplied the sum above the threshold, the new one weighs each level of all the light.
