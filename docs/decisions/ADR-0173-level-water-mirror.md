# ADR-0173: A reflected camera for level water

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-23 |
| Serves | [REQ-RND-093](../requirements/rendering/REQ-RND-093.md), issue #1323 |

## Context

From 1.6 m above the shore the water reflects the lantern ribs and the arcade around a small moon. Looking down into a 6 m chasm, the arcade can be visible only in the water. A screen search has no source for that image. A box reflection probe represents one capture position ([ADR-0095](ADR-0095-reflection-probes.md)).

## Decision

`LevelWater` marks one opaque, horizontal mesh. Its world bounds give the height of the plane. The renderer uses the first active marked entity in entity order when several are supplied. Looking down at the water from above, the camera is reflected about its height. Reversed winding keeps front faces visible. The capture draws the HDR sky and the opaque and alpha-tested meshes inside this second frustum. It omits the water itself and wholly submerged or blended objects. A fragment clip handles objects crossing the waterline.

The reflected view shares the frame's lights, world-space sun cascades and lamp maps. It has a private camera buffer, half-width and half-height colour and depth attachments. It builds no light maps, temporal history or screen-space depth pyramid. Outside the reach of the main sun cascades the usual shader returns unshadowed sunlight. Transparent geometry, sprites, world text and recursive reflections are outside this first version.

The lookup runs on the water mesh against the main depth buffer. Capture depth estimates the travel distance for the ripple offset. A six-percent guard band leaves room at the picture edges. A lookup outside it leaves the existing water shading in place. The material provides the base colour and roughness. The water Fresnel factor starts at 0.0204 at normal incidence. Ripples change the surface normal without moving the shore or the mesh silhouette.

## Cost and alternatives

At 2560 × 1440 on an RTX 2080 SUPER the trial's 1280 × 720 reflected view added 2.35–2.54 ms to the median completed frame over the two views, still and moving. A 640 × 360 view saved at most 0.28 ms and softened the lantern ribs. Against a full-size ordinary camera drawing separately inverted geometry, mean absolute error in the four still crops was 0.16–0.68 display levels out of 255 at half size and 0.61–2.40 at quarter. These comparisons share the same water shading and ripple model.

An empty pass in the trial's screen-space reflection graph still cost 1.77–1.79 ms above the mirror-off baseline in two runs. The production graph schedules the planar capture directly and requires no screen reflections or depth pyramid. It writes the image straight into the main HDR attachment, without a scene colour copy.

The CPU tests world-space bounds once per object for the reflected list and batches surviving instances by mesh and material. In the trial, with 640 extra visible instances of one stone, CPU list preparation grew from about 39 to 51 µs. Camera and light bindings took about 11 µs and recording the batched draw commands about 4 µs in either case. Distinct meshes and materials increase the number of draw commands. Vertex and shading costs also depend on visible triangles, covered samples and lights. The ordinary camera range preserves the far skyline. The measured list cost did not justify dropping small bright sources or cutting the distant buildings out of the picture.

## Limits

One level and one capture per view. The water is opaque with a constant material base colour and scalar roughness. It does not show the bottom through the surface. Steep waves, intersecting mirrors and underwater views need other rendering techniques.
