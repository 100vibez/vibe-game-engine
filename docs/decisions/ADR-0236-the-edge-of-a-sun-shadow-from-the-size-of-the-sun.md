# ADR-0236: The edge of a sun shadow comes from the size of the sun

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-30 |
| Serves | [REQ-RND-173](../requirements/rendering/REQ-RND-173.md), issue #1332 |
| Rests on | [ADR-0117](ADR-0117-the-cascades-of-a-camera-far-from-the-scene.md) |

## Context

The shadow maps of the sun are read with a square of 3 × 3 or 5 × 5 comparisons, one texel apart, with equal weights. The edge has the same width at every distance of the caster, and the steps of the map show in it. More maps make the steps finer and leave them there.

## Options considered

1. **A search for what casts the shadow, then a filter as wide as the sun makes it** [Fernando 2005](../rendering/record-sources-e-l.md#fernando2005). Two sets of reads for each pixel in the sun's maps, no new texture and no new pass.
2. **A wider square of comparisons.** Cheap and without steps, but it takes the sharp edge from a thing that touches the ground, and its width is tuned by eye.
3. **Maps that can be blurred ahead** [Peters 2015](../rendering/record-sources-m-z.md#peters2015). The price does not grow with the width. The map takes more memory, light leaks through close layers such as leaves, and the kept maps (REQ-RND-018) would have to be blurred again after every change.
4. **Rays to the sun.** Right at every distance, but only with hardware for rays, and leaves need their cut-out in the ray.

## Decision

- **Option 1**, in the shader function that the slot `sun_shadows` already has.
- **The width has no setting.** The radius of the sun over its distance is a constant, 0.00465.
- **The search looks as far to the side as the sun could reach from the start of the map, first at the place itself.** A read counts when what it finds can hide a part of the sun from this place: `d` metres ahead, at most `d` × 0.00465 to the side, or within the narrowest edge. It counts by one over the area of that disc, so a thing near the ground keeps its sharp edge under a tree.
- **Where no read counts, the things found beside give the width**, and the filter then takes a thing only from the distance at which it hides the sun that far to the side. The first form took the narrowest edge there. With 12 reads over the widest edge the disc of a thing 10 m away was often missed, and the light in the edge jumped by up to 0.44 of the sun (by calculation; the test of criterion 1 failed with it). To count everything that is found, as the usual form does, cures that and softens the shadow of what touches the ground.
- **Both sets of reads lie on a spiral. With smoothing over time it is turned by another angle in each pixel and each frame, and without it, it is the same for every pixel.** The first form had the same spiral everywhere. On a wet road under trees a gap between leaves is one texel of the map, and its light, many times brighter than white in the mirror of the road, stood there twelve times side by side, as scales. Turned, the frames make one soft spot of them. Without smoothing over time the turn would be grain, so the scales stay there.
- **The narrowest edge is 1.5 texels to each side**, so that an edge of a coarse map has no steps of its texels.
- **`CsmConfig::edge_taps` says how many reads the filter has; the search has half as many.** 0 keeps the square. Stored settings without the field read as 0.
- **Without smoothing over time there are twice as many.** A read that misses the caster then misses it in every frame, and a straight edge gets a line beside it: with the single number, a step of 0.333 of the sun on Medium and 0.125 on High. Ten other forms of the search and the filter with the same number of reads were compared by calculation. The one with the smallest step, a filter over the widest edge wherever nothing was found, lost half of the shadow of a thin wire when it was tried in the shader.
- **No setting gives more than 64 reads**, also after the doubling, so that a file cannot stop a computer.
- **A map that has a next one ends earlier where edges are wide**, by the widest edge that is asked of it and by no more than a quarter of half its width. At its border it knew nothing of what lies beyond, and the light there jumped by 0.08 of the sun when the map was drawn again around another place.

| Level | `edge_taps` | Reads for each map, with smoothing over time | Without it |
|---|---|---|---|
| Low | 0 | 9, as before | 9 |
| Medium | 12 | 6 + 12 | 12 + 24 |
| High | 24 | 12 + 24 | 24 + 48 |
| Ultra | 32 | 16 + 32 | 32 + 64 |

## Consequences

- Every picture of Medium and above with a shadow of the sun changes at the edges of the shadows.
- A place in the band between two maps reads both.
- The price, on an RTX 2080 SUPER at 1920 by 1080, release build, at two places of a drive through a wood with smoothing over time, without and with the soft edge. Medium had two maps of 1,024 texels there and High four of 1,536, which is what that drive sets; the 2,048 of the levels of the engine were not measured. The pass that reads the maps, on the card, one reading each: Medium 0.56 to 0.78 ms and 0.54 to 0.74 ms, High 0.57 to 1.28 ms and 0.56 to 1.18 ms. Whole frames, the middle of three runs of 300: Medium 7.12 to 7.23 ms and 6.59 to 6.57 ms, High 7.07 to 7.27 ms and 6.60 to 6.77 ms. Runs of one setting differ by up to 1.5 ms. Medium keeps its 12 reads.
