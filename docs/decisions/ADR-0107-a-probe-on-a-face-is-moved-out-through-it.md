# ADR-0107: A probe that lies on a face sees it, and is moved out through it along its normal

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#881) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-069, REQ-RND-020. Issue #843, found in #838 (pull request #842) |

## Context

Checked on `develop` at 20ce8925:

- Every new scene of the editor has a floor slab of 2000 × 0.1 × 2000 m, albedo 0.3, top at height 0 (#823, `crates/vibe-editor/src/scene/starter.rs`). It is too large for one grid, so it gets a grid 2.5 m apart that follows the view ([ADR-0100](ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md)). Probes lie at whole multiples of the spacing, so one layer lies at height 0: in the top face of the floor.
- `trace` (`probe_trace.wgsl`) took a triangle only at a distance greater than 0. A ray that hits the back of a face stores its distance as negative.
- `update_state` (`probe_update.wgsl`) counts a probe inside when more than a quarter of its rays end on a back, and moves it through the closest back that it sees, 0.1 of the spacing further, at most 0.45 of the spacing from its place; a probe closer than 0.2 of the spacing to a front is moved by 0.2 of the spacing towards the direction in which its ray went furthest. As in Majercik et al. 2021, figure 7.
- `light_from_probes` (`probes.wgsl`) weights all eight probes of the cell (ADR-0097).

On that floor, under the sun and the sky, the light of the probes gave three things (issue #843, pictures of the scene of #838 with a pillar, a wall, a blue box and nine small boxes):

1. soft blotches on the open floor, from the ground and from above;
2. a dark, wavy band about a hand high along the foot of every box, whose wave followed the grid;
3. seen straight down from 60 m, a light grey gradient in place of the dark shadow of the blue box, and a soft round brightening around the tall pillar.

### What each came from

Measured one change at a time on an Apple M5, with the settings of the demo, 1280 × 720, 400 frames. The foot is the shaded side of the pillar seen from the ground: its light 3 cm above the floor as a part of its light 0.5 m above it. The floor is the open floor of the same picture, its 8-bit luminance against a smooth surface fitted to it.

| Change | Foot at 3 cm | Floor, standard deviation |
|---|---|---|
| None | 0.59 | 1.38 steps |
| Light of the sky alone (no probes) | 0.77 | 0.18 steps |
| Probes never moved: those in the floor are then not used | 0.79 | 0.70 steps |
| Floor 1 mm higher: the layer lies 1 mm inside the slab | 0.78 | 0.66 steps |
| Floor 1 mm lower: the layer lies 1 mm above it | 0.77 | 0.70 steps |
| Probes below the plane of a surface not counted | 0.78 | 0.70 steps |
| Self-shadow offset 0.3 of the spacing in place of 0.225 (floor 0.3 m above a layer) | 0.64 (0.66 without) | |

So 1 and 2 come only from a probe that lies exactly on the face. The ray of a probe on the top face does not find that face, at distance 0. Half of its rays end on the bottom of the slab from inside, 0.1 m below; it counts as inside and is moved out through the bottom, under the floor. There the next step moves it 0.5 m away from the slab, in whatever direction the random turn of the rays gave the ray that went furthest. A floor 1 mm higher or lower, or no moving at all, is clean. Under the floor, these probes see the dark underside and the sky below the horizon. Where the floor or the foot of a box sees them at a slant, the depths that one texel of the probe holds spread over metres, far more than the slab of 0.1 m and the offset of the point, and the Chebyshev test lets part of their light through. The grid of these probes gives the wave its period.

3 is not the probes:

- The gradient is the end of the shadows of the sun. The sun of a new scene has the default `shadow_distance` of 50 m, and the last cascade covers a square that reaches 50 m to each side of the camera, seen from the sun. From 60 m above, the blue box lies across the border of that square, where the cascade fades out over the last tenth of its width (`sun_reaches`, `sun_cascades.wgsl`). The light of the sky alone and the scene without contact shadows show the same gradient; the last cascade alone shows the whole shadow. Issue #872 takes this up.
- The brightening is light that bounces from the sunlit sides of the pillar, albedo 0.6. On the floor 0.5, 1, 2, 3 and 4 m from its sunlit side it adds 14, 13, 8, 5 and 3 % to the light of the open floor. The light from a vertical rectangle of 4 × 6 m at those distances, from the sun at the angle of that side, adds about 17, 13, 7, 4 and 3 %. It was there before this change and stays.

## Research

Sources read:

- **Majercik, Marrs, Spjut, McGuire 2021**, "Scaling Probe-Based Real-Time Dynamic Global Illumination for Production", JCGT 10(2), read in the arXiv version 2009.10796: section 5 and figure 7, relocation. A probe that sees more than 25 % backfaces is assumed inside; it is moved "through the closest backface it can see, then further adjusts probes away from close front-faces"; if it cannot move through the backface, it does not move; at most 5 iterations. Section 4.1: one parameter for the self-shadow offset, 0.3 of the smallest distance between probes by default, along 0.2 of the normal and 0.8 towards the camera. Section 6: probes that stay inside are switched off. Nothing is said about a probe that lies on a face, or about a slab thinner than the spacing.
- **The documentation of the DDGI volumes of the RTXGI SDK** (`docs/DDGIVolume.md`): relocation moves a probe at most 45 % of a cell; classification switches off a probe whose share of backfaces passes a threshold, and one without geometry in its cell. Walls should not be planes without thickness, should be single-sided, and should have a thickness "proportional to the probe density"; "if walls are too thin relative to the volume's probe density, you will observe light leaking". Ground planes are not discussed.
- **Ray tracing on GPUs**: a ray finds what lies between its smallest and its largest distance, both included (Haines and Akenine-Möller, "Ray Tracing Terminology", Ray Tracing Gems, 2019, chapter 2: t ∈ [tmin, tmax]; the Vulkan ray tracing guide, for any-hit shaders, "the ray interval defined by [tmin, tmax]"). DDGI's rays start at the probe with a smallest distance of 0, so on such hardware a probe on a face finds that face.
- **A ground plane with nothing under it**: the practice above. A single-sided plane shows its back to every probe below it, so they count as inside and are moved up or switched off; a closed slab shows its front, so probes under it stay in use, and the remedy named is thickness. No source read places probes against the ground of a whole scene in another way.

## Options considered

1. **The rays find a face at distance 0, and a probe on a face is moved out along its normal** (chosen). A probe on the top face sees its back in every direction upwards, at distance 0, and its front in every direction downwards: it counts as inside, and the closest back is the face it lies on. Every direction of the upper half is then "the closest", so the step goes along their middle, the normal of the face: the limit of "through the closest backface" for a probe ever closer to the face.
2. **Probe layers half a cell off the round heights.** The new floor would lie between layers, 1.25 m from each. Measured with the floor 1.25 m above a layer: foot 0.75 of the light at 0.5 m, against 0.77 with the sky alone. A floor at 1.25 m brings the same case back, and ADR-0097 rejected it for the same reason.
3. **Switch off a probe that lies on a face.** As clean on this floor (0.79), but every layer at the height of a floor loses its probes, and the light near the floor comes from probes 2.5 m up. Option 1 keeps them 0.25 m to 0.75 m above the floor.
4. **Count no probe that lies behind the plane of a surface.** As clean on this floor (0.78), but it replaces the smooth backface weight of DDGI by a step, so the light of a curved surface would jump where its normal turns past a probe (not measured). With the floor 0.3 m or 0.7 m above a layer it changes nothing (foot 0.66 and 0.70): it does not touch the cause.
5. **A larger self-shadow offset**, the 0.3 of Majercik et al. 2021: with the floor 0.3 m above a layer, the foot gets 0.64 in place of 0.66. Not the cause, and it moves the shade of indirect light away from what casts it.
6. **Finer depths of the probes** (16 × 16 texels, as in DDGI): fewer depths per texel would let less through at a slant, but the probes would still be under the floor. Not measured; four times the memory of the depths for each doubling.
7. **A thicker floor**: hides it, and the issue excludes it.

## Decision

Option 1:

- `trace` takes a triangle at a distance of 0 or more. A back found at distance 0 is stored as −10⁻⁶ (`TOUCHING`, `probe_common.wgsl`), so that it keeps its sign.
- `update_state` adds up the directions of the rays that end on a back no further than `TOUCHING`. When the probe is inside and that sum is longer than 1, it moves along the sum, normalized, by 0.1 of the spacing; otherwise through the closest back as before. The rest of the relocation, the classification and the weights are unchanged.
- The rays from a point that a ray hit start 0.002 of the spacing from the surface, and those towards the sun and lamps from there: they do not start on a face, and do not change.

## Consequences

- The floor of a new scene is as even as with the light of the sky alone, from the ground and from above, and the foot of a box has the contact shade of the ambient occlusion and no band (REQ-RND-069). In the scene of #838: foot 0.79 at 3 cm, floor 0.78 steps (0.59 and 1.38 before).
- Against the path tracer (`vibe-reference`, Blender Cycles 5.2.1, four bounces), the same floor with the pillar under an even sky and a sun, seen from the ground: brightness 98.0 % of the reference (89.4 % before), mean difference 2.1 % (10.6 %), FLIP 0.0007 (0.0187). Before, the difference showed the blotches of the floor, up to a tenth too dark; now only the foot of the pillar differs. The scene was used for this measurement and is not part of the reference set.
- Probes of a layer that lies in any face are now above it, 0.25 m to 0.75 m, in place of below it, at it, or switched off. That changes the light near floors at round heights in other scenes too:
  - The reference pictures of `scripts/same_pictures.sh`: the scenes without probes are equal to the byte; those with probes differ by 0.4 to 0.7 of an 8-bit step on average, with the same mean, and by up to 54 of 255 at single pixels. The floor of the scene of features is a plane at height 0, on which probes lay; their rays down missed it and saw the sky below the horizon. The sides of the objects on it now get the light that the floor gives back, and are brighter by up to about a tenth; elsewhere the pictures differ by single steps where the light of the probes crosses from one step to the next.
  - The demo's room (#827): on average 3.8 steps brighter. The floor slab is 1 m thick with its top at 0; its probes were switched off and are now in the room above the floor. The dark band along the foot of the corner by the window is gone, and the sky that leaked into the bottom of the dark doorway is smaller. The courtyard changes by 0.7 of a step on average.
- Cost: none that can be measured while the probes rest, since only the measuring of probes changed. On an Apple M5 at 2560 × 1440, whole frames by the clock, two renderers of the floor of #838 drawing frame by frame in turn, one with the shaders before and one with these, the median of 600 frames each, four rounds: −0.06 to −0.01 ms from the ground, −0.00 to +0.04 ms straight down from 60 m (one round, in which other work on the machine doubled every frame, +0.19 ms). While probes are measured, `update_state` adds one comparison and one addition for each ray.
- Limits: a slab much thinner than the spacing with open space below it, whose top lies between two layers, still lets some of the dark below through at the foot of walls. With its top 0.3, 0.7, 1.0 and 1.25 m above a layer, the foot of the pillar gets 0.86, 0.91, 0.94 and 0.96 of the part of light that it gets with the sky alone (`docs/rendering/ibl.md`, "Walls need a thickness").
