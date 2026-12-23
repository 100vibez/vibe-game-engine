# ADR-0173: A reflected camera for level water

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-23 |
| Serves | [REQ-RND-093](../requirements/rendering/REQ-RND-093.md), issue #1323 |

## Context

From 1.6 m above the shore the water reflects the lantern ribs and the arcade around a small moon. Looking down into a 6 m chasm, the arcade can be visible only in the water. A screen search has no source for that image. A box reflection probe represents one capture position ([ADR-0095](ADR-0095-reflection-probes.md)).

## Decision

`LevelWater` marks one opaque, horizontal mesh. Its world bounds give the height of the plane. The renderer uses the first active marked entity in entity order when several are supplied and warns once per world. Looking down at the water from above, the camera is reflected about its height. Reversed winding keeps front faces visible. The capture draws the HDR sky and the opaque and alpha-tested meshes inside this second frustum. It omits the water itself and wholly submerged or blended objects. A fragment clip handles objects crossing the waterline.

The reflected view shares the frame's lights, world-space sun cascades and lamp maps. It has a private camera buffer, half-width and half-height colour and depth attachments. It builds no light maps, temporal history or screen-space depth pyramid. Outside the reach of the main sun cascades the usual shader returns unshadowed sunlight. Transparent geometry, sprites, world text and recursive reflections are outside this first version.

The lookup runs on the water mesh against the main depth buffer. Capture depth estimates the travel distance for the ripple offset. A six-percent guard band leaves room at the picture edges. A lookup outside it leaves the existing water shading in place. The material provides the base colour and roughness. The water Fresnel factor starts at 0.0204 at normal incidence. Ripples use elapsed game time. Views without a game clock accumulate frame deltas across resizes. The lookup uses a read-only less-or-equal depth test with a bias of two depth units towards the eye to tolerate rounding between the geometry and water vertex programs. Ripples change the surface normal without moving the shore or the mesh silhouette.

The capture applies scene fog from the water-plane crossing to the reflected object or sky. The lookup mixes that light with the water material, samples the main camera's aerial-perspective volume at the water point and applies scene fog between water and eye. Each segment receives scene fog once. The capture has no separate aerial-perspective volume for the reflected leg.

## Cost and alternatives

At 2560 × 1440 on an RTX 2080 SUPER the trial's 1280 × 720 reflected view added 2.35–2.54 ms to the median completed frame over the two views, still and moving. A 640 × 360 view saved at most 0.28 ms and softened the lantern ribs. Against a full-size ordinary camera drawing separately inverted geometry, mean absolute error in the four still crops was 0.16–0.68 display levels out of 255 at half size and 0.61–2.40 at quarter. These comparisons share the same water shading and ripple model.

An empty pass in the trial's screen-space reflection graph still cost 1.77–1.79 ms above the mirror-off baseline in two runs. The production graph schedules the planar capture directly and requires no screen reflections or depth pyramid. It writes the image straight into the main HDR attachment, without a scene colour copy.

The CPU tests world-space bounds once per object for the reflected list and batches surviving instances by mesh and material. In the trial, with 640 extra visible instances of one stone, CPU list preparation grew from about 39 to 51 µs. Camera and light bindings took about 11 µs and recording the batched draw commands about 4 µs in either case. Distinct meshes and materials increase the number of draw commands. Vertex and shading costs also depend on visible triangles, covered samples and lights. The ordinary camera range preserves the far skyline. The measured list cost did not justify dropping small bright sources or cutting the distant buildings out of the picture.

### RTX production measurements

The sky and reflected objects share one colour/depth pass. The sky draws at far depth after the geometry. Colour and depth stay available for the water lookup. There are no capture-to-texture or HDR scene copies. Only visible water triangles run the lookup. The water piece indices are found again when the object table or the marked entity changes. On later frames the renderer checks those pieces against the camera frustum before opening a pass or allocating capture textures.

The table records the initial production head e530bc9c, before the water-surface haze and depth changes. It gives cumulative GPU microseconds from the graph profiler. Each column pools two 120-frame blocks in opposite order on the RTX at 1440p. Each control adds the operation in its row. The vertex control transforms the submitted mesh vertices and moves them outside the clip volume. The depth control restores rasterisation with clipping and a constant-colour fragment. Vertex processing alone was within run variation. Fast clears and vertex work can overlap other work. Elapsed whole-frame costs also include CPU recording, queue submission and waiting for GPU completion.

| Capture operations enabled | Shore | Shore + 640 stones |
|---|---:|---:|
| Empty node | 0.7 | 0.8 |
| Cleared attachments | 1.3 | 1.2 |
| Sky | 18.7 | 17.1 |
| Vertex control | 16.8 | 16.7 |
| Raster, depth and clipping | 22.5 | 26.1 |
| Forward shading and lights | 49.1 | 55.5 |
| Water lookup | 100.0 | 106.5 |

Recording the entire node took 73 and 84 µs of CPU time respectively. In the 1440p fixture the following completed-frame times are median / p95 milliseconds, paced at 60 Hz. Each night cell contains 360 frames in three blocks, each day cell 240 in two. The moving camera and lamp use the same path in each mode.

| View | Ordinary water | Half-size mirror |
|---|---:|---:|
| Shore, still | 2.96 / 3.52 | 3.49 / 4.06 |
| Shore, moving | 3.23 / 3.89 | 3.77 / 4.24 |
| Chasm, still | 3.44 / 3.81 | 3.77 / 4.31 |
| Chasm, moving | 3.65 / 4.00 | 4.13 / 4.64 |
| Daylight harbour, still, cascaded sun | 3.71 / 3.96 | 3.97 / 4.47 |

## Limits

One level and one capture per view. The water is opaque with a constant material base colour and scalar roughness. It does not show the bottom through the surface. Steep waves, intersecting mirrors and underwater views need other rendering techniques.
