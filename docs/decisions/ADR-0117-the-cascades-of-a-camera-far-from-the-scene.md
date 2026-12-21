# ADR-0117: A camera far from every object gets the sun's cascades of a camera near the scene, scaled with its distance

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#936) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-072, REQ-RND-006. Issue #872, found in #843; follows [ADR-0100](ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md) |

## Context

Checked on `develop` at 2c335c48:

- The cascades of the sun are squares in the light's space around a centre: the camera, or for an orthographic camera the place on its view axis where its view meets the scene (`cascade_center`, `csm/cascade.rs`; REQ-RND-006, criterion 5). Cascade *i* reaches `CsmConfig::reaches()[i]` from the centre: the practical split scheme of Zhang et al. (λ = 0.9) over the distances from 1 m to the shadow distance. The shadow distance is that of the quality tier or the light's `shadow_distance`, whichever is shorter (`render/state.rs`), and a light's default is 50 m. For 50 m the reaches are 3.72, 8.91, 20.7 and 50 m, a texel 3.6, 8.7, 20.2 and 48.8 mm. The Courtyard's sun has 40 m: 3.34, 7.74, 17.3 and 40 m.
- The shader takes the finest map whose square holds a place, and fades the last one out over the last tenth of its half width (`sun_reaches`, `sun_cascades.wgsl`). Beyond it, all of the sun arrives.
- A map is kept from frame to frame and drawn again when the camera has moved a tenth of its reach from its centre, or when its reach changed at all (`ShadowPass::update`, REQ-RND-018).
- `Bounds` of an object were a ball. The floor of a new scene (#823) is a slab of 2000 × 0.1 × 2000 m, whose ball has a radius of 1414 m and holds every camera of the editor.

**What happens.** Straight down from 60 m (issue #872), nothing lies within 50 m of the camera: the floor is 60 m away. The shadows that show are those of places inside the last square, which reaches down along the light. The box of 3 × 4 × 3 m at (10, 2, −10) lies 50.6 m from the camera across the light, on the border of the square, and its shadow fades from dark to none across it. From a slant, 60 m up and 72 m back, the editor's view (45 degrees high) shows floor up to 202 m away and almost no shadow at all. The demo's Courtyard seen from 30 m up and 35 m away has the back of the court lit as if it had no walls.

**A second defect, found while checking this.** With texels of 0.3 m or more, a flat floor in the sun shadows itself in faint rings, up to 6 of 255 darker. The depth that a surface is compared with is lowered by the slope of the surface over 0.75 texels (`SLOPE_BIAS`), but the comparison with a linear filter reads the four texels around a place, each up to one texel away on each axis; the texels further than 0.75 count with a weight of up to a quarter. With small texels the fixed bias of 1 cm hides it. It shows on `develop` too, wherever the maps are large: with the High tier (200 m) and a light that reaches as far, from the same slanted view.

## Research

Sources read:

- **Microsoft, "Cascaded Shadow Maps"** (Windows DirectX technical article, learn.microsoft.com, read 2026-12-15). The view frustum is split along its depth, "a static set of cascade intervals per scenario", because recalculating the splits every frame makes shadow edges shimmer. "A camera very near the ground ... has a different static set of cascade intervals than a camera in the sky", and "when most of the geometry is clumped into a small section (such as an overhead view or a flight simulator) of the view frustum, fewer cascades are necessary". Each cascade is fitted to its part of the frustum ("fit to cascade") or to the whole frustum from the near plane ("fit to scene"); a pixel takes the cascade of its depth interval or the finest map that holds it, and neighbouring cascades are mixed in a band.
- **Zhang, Sun and Nyman 2007**, "Parallel-Split Shadow Maps on Programmable GPUs", GPU Gems 3, chapter 10 (developer.nvidia.com, read 2026-12-15). The practical split scheme mixes the logarithmic and the even split of the range from the near to the far plane with a weight (0.5 in their implementation). As a first step the near and far planes of the camera are moved to bound the visible objects as tightly as possible, so that less of the frustum is empty and the maps have more resolution.
- **Lauritzen, Salvi and Lefohn**, "Sample Distribution Shadow Maps", SIGGRAPH 2010 course notes (Intel, read 2026-12-15; the paper is I3D 2011). Lloyd showed that a logarithmic split has the smallest largest error over a range, but that "it's very important to have tight bounds on the near plane in particular, or else the majority of partitions and resolution will be wasted in empty space near the camera"; the weight of the practical split stands in for the unknown near plane. SDSM finds the nearest and furthest depth of the picture with a reduction of the depth buffer, about 1 ms at 1080p on the GPUs of 2010, and splits that range: "near being tightened is actually the most important".
- **Valient 2008** ("Stable rendering of cascaded shadow maps", ShaderX6) and **Isidoro 2006** (receiver plane depth bias) are what the code already follows; they were *not* read again.
- None of the sources treats a camera of an editor far from the world it shows. All agree on the cause: a split whose start lies in empty space wastes the maps.

## Options considered

1. **Measure the shadow distance from where the view meets the scene**: move the range of the split out by the gap between the first cascade and the nearest object, as #814 did for orthographic views. From 60 m straight down the cascades reach from 57 to 106 m, which holds the picture (its corners are 79 m away). From the slanted view the floor goes on to 202 m: the shadows end across the upper half of the picture, through objects, as before. Rejected.
2. **The nearest and furthest depth of the picture** (SDSM): a reduction of the depth buffer, read back a frame late or used on the GPU to place the maps. The splits then follow the direction of the view, so every turn of the camera draws all maps again, against the kept maps of REQ-RND-018, and the cost of the reduction comes with every frame. Rejected for now.
3. **Fit each cascade to its part of the view frustum, clipped by the bounds of the scene** ("fit to cascade" with tight planes): the same dependence on the direction of the view as option 2, and the maps grow and shrink as the camera turns. Rejected.
4. **Scale the cascades with the distance to the nearest object** (chosen). The practical split is linear in its range: splitting `k` times the range gives `k` times each reach. A camera `d` from the box of every object, with `d` beyond the first reach `r₀`, gets the reaches of the settings times `k = d / r₀`. Its first cascade then reaches the nearest object, and every cascade is to the pixels of its part of the picture what it is for a camera `r₀` from the scene: the texel budget of a camera in the scene, at the distance where the scene begins (Lloyd's tight near plane, in the terms of SDSM). It does not depend on the direction of the view, so turning changes nothing and the maps stay kept.
5. **Fade the shadows out by the distance from the camera instead of by the square** (asked in the issue). It adds no shadows to a camera above the scene, takes the shadows of the corners of the square from a camera in it, and changes every picture. With option 4 the end of the shadows lies beyond what an overview shows. Rejected.

## Decision

Option 4, in `reach_scale` (`csm/cascade.rs`), used by `ShadowPass::run`:

- **Boxes.** `Bounds` holds, beside the ball, the box along the axes with the same middle, from the same points; a transform turns it as Arvo 1990 ("Transforming axis-aligned bounding boxes", Graphics Gems) does. `box_distance` is the distance from a point to it.
- **Perspective.** `d` is the smallest distance from the camera to the box of any object, shown or not, moving or still. The factor is `d / t`, where `t` is the first reach of the settings, or for a single cascade, which reaches as far as the settings say, half of that, so that it reaches past the nearest object. At most the far plane divided by the shadow distance, and at least 1: a camera within `t` of an object, or inside its box, has the cascades of the settings unchanged.
- **Orthographic.** Every pixel is equally large, and the picture can be wider than the shadow distance. The factor is the distance from the middle of the picture to its corners divided by the shadow distance, at least 1 and at most the far plane divided by it; the centre stays where REQ-RND-006, criterion 5, puts it.
- **Kept maps.** A map stays while the move of the camera from its centre plus the change of its reach is at most a tenth of the reach, as a move alone was. The reach that the settings give must still be the same, so that a change of the settings draws the maps at once. A camera that climbs or sinks above the scene draws each map again after a tenth of its reach.
- **The slope.** `SLOPE_BIAS` becomes 1 texel, the farthest a texel of the linear filter lies from the place on each axis.

## Consequences

- Seen straight down from 60 m above the floor of a new scene, every box has its whole shadow; the box at (10, 2, −10) has it at full strength, and from the slanted view all of the floor up to 202 m has the shadows of its boxes. With the default 50 m and the nearest object 54 m away the cascades reach 54, 130, 301 and 726 m. The Courtyard seen from 30 m up has the shadows of its walls over the whole court.
- A camera within the first reach of an object keeps the cascades of the settings: the same reaches and texels. That holds for every camera of a person standing in a scene (the first reach is 3.34 m for the Courtyard and 3.72 m for a new scene). The eye-height pictures of the Courtyard differ from those before at 0.03 % to 0.06 % of the pixels by more than 2 of 255, at most 18, against at most 8 between two runs of the same program: the edges of shadows moved by the slope bias.
- The new slope bias lowers the compared depth by one quarter of a texel of slope more than before: 0.8 mm in the finest cascade of a 50 m distance, 1.1 cm in its last one.
- A camera far from the scene draws more objects into its maps, as many as the view shows in the end. While it rises or sinks, each map is drawn again after a tenth of its reach; while it moves sideways, after a tenth of a reach that is `k` times larger than before, so far less often.
- The benchmark's fields of objects are seen from a camera 3 m to 12 m above objects 1 m high, so 2.5 m to 11.5 m from the nearest, and the rule applies there too: the cascades reach up to 3.1 times as far. Its counts (`tools/benchmark/counts.json`) change: 17 % more triangles per frame along the path of the field of 2,500 objects (581,000 to 681,000) and 11 % more for 10,000, with slightly fewer draw calls for 10,000, because the larger maps are drawn again less often. The reference pictures of the benchmark (`scripts/same_pictures.sh`) differ by at most 9 of 255 at single pixels along the edges of shadows and by at most 0.003 % on average; the picture without shadows is the same to the byte.
- Cost, measured on an Apple M5 at 2560 × 1440, whole frames by the clock, with two renderers of the same view drawing frame by frame in turn, one placing the cascades as before and one as here, at rest; the median of 600 frames each, three rounds. The scene is the floor of a new scene with a pillar, a wall, a box of 3 × 4 × 3 m, nine small boxes and six boxes up to 45 m out, under the sun and the sky, with the settings of the demo:

  | View (the editor's 45 degrees) | Before | This record | Difference |
  |---|---|---|---|
  | Straight down from 60 m | 10.78 to 11.52 ms | 10.91 to 11.68 ms | 0.13 to 0.16 ms |
  | From 60 m up and 72 m away, at a slant | 10.45 to 10.59 ms | 11.43 to 11.54 ms | 0.95 to 1.02 ms |
  | A camera on the ground, 1.7 m up | 10.99 to 11.37 ms | 10.99 to 11.39 ms | −0.03 to 0.03 ms |

  The views from above cost what the shadows cost wherever the maps cover a surface: before, most of the slanted view's floor was outside every map, and the shader read none. Placing the cascades is one distance to a box per object and frame on the CPU.
- Limits: a camera inside the box of a large object, for example a hilly terrain of one mesh, or beside a tall one, keeps the cascades of the settings, and a high view of the rest of the scene has the shadows it had. The far plane bounds the reach; the editor's is 1000 m. Moving objects count as objects: a character beside the camera keeps it in the scene.
