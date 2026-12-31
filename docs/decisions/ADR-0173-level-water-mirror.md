# ADR-0173: A reflected camera for level water

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1326 on 2026-12-23 |
| Date | 2026-12-23 |
| Serves | [REQ-RND-093](../requirements/rendering/REQ-RND-093.md), issue #1323 |

## Context

From 1.6 m above the shore the water reflects the lantern ribs and the arcade around a small moon. Looking down into a 6 m chasm, the arcade can be visible only in the water. A screen search has no source for that image. A box reflection probe represents one capture position ([ADR-0095](ADR-0095-reflection-probes.md)).

## Decision

`LevelWater` marks one opaque, horizontal mesh. Its world bounds give the height of the plane. The renderer uses the first active marked entity in entity order when several are supplied and warns once per world. Looking down at the water from above, the camera is reflected about its height. Reversed winding keeps front faces visible. The capture draws the HDR sky and the opaque and alpha-tested meshes inside this second frustum. It omits the water itself and wholly submerged or blended objects. A fragment clip handles objects crossing the waterline.

The reflected view shares the frame's lights, world-space sun cascades and lamp maps. It has a private camera buffer, half-width and half-height colour and depth attachments. It builds no light maps, temporal history or screen-space depth pyramid. Outside the reach of the main sun cascades the usual shader returns unshadowed sunlight. Transparent geometry, sprites, world text and recursive reflections are outside this first version.

The lookup runs on the water mesh against the main depth buffer. Capture depth estimates the travel distance for the ripple offset. A six-percent guard band leaves room at the picture edges. A lookup outside it gives the water the light of an ordinary surface. The material provides the base colour and roughness. The lookup is an entry of the shader of lit surfaces and calls its functions for the sun, lamps, sky, bounced light, occlusion and air, so the base colour is lit as every other matt surface (issue #1374), in the look that the material names. Where rays find the shadow of a wide lamp for the solid surfaces, the water reads the same result: it is one of those surfaces in the depth that the rays start from. Until then the base colour was added as if it were light, and neither shadow nor exposure changed it. The glare of the sun and of lamps on the water comes from the mirrored picture alone. The water Fresnel factor starts at 0.0204 at normal incidence. Ripples use elapsed game time. In a view without a game clock the ripples stand. The lookup uses a read-only less-or-equal depth test with a bias of two depth units towards the eye to tolerate rounding between the geometry and water vertex programs. Ripples change the surface normal without moving the shore or the mesh silhouette.

The mirrored picture takes nothing that the frame has found for the pixels of the main camera: contact shadows, occlusion, the air, and the shadows of wide lamps from rays. Its pixels show other places. Its lamps have the shadows of the maps, so the shadow of a wide lamp has a harder edge on a mirrored thing than on the thing itself.

The capture applies scene fog from the water-plane crossing to the reflected object or sky. The lookup mixes that light with the water material, samples the main camera's aerial-perspective volume at the water point and applies scene fog between water and eye. Each segment receives scene fog once.

### What is drawn into it (issue #1728)

The capture used to draw everything in the frustum of the whole picture, also for a pond far off, and for one behind a hill.

- **The frustum is cut to the rectangle around the water in the picture.** What lies in the plane of the water is at the same place in the mirrored view and in the view of the camera, so the corners of the water's bounds give the rectangle. It is wider on each side by as far as the steepest ripple and the blur of the material's roughness can move a lookup, and by a pixel and a half of the mirrored picture for its filter and the shift of temporal smoothing. An orthographic view is not cut: a ripple turns a parallel ray by an angle, so the lookup moves by more the farther the mirrored thing is, and nothing bounds that. A very wide lens is not cut either. The ray in the corner of the picture, with its guard band, and twice the tilt of the steepest ripple come near a right angle together there, and from 1.5 radians on the whole mirrored view is kept. At 16:9 that begins at a vertical angle of 150° with ripples of 2, at 156° with 1 and at 163° with none. The price is that the mirror draws more than it has to at such a lens: at 164° a block is drawn that still water cannot show even with its filter, and at 162° it is left out. The picture of the mirror keeps its size and its projection, and no pixel of it changes that the water reads. The list of what the camera sees holds the cut view (`CameraLists::mirrored`), for every pass that draws into the mirror.
- **Hidden water has no mirrored view.** In the pass that draws the water, a box over it is drawn against the depth of the solid surfaces, without writing anything, and the pass asks the graphics card whether a pixel of it was seen (an occlusion query). The box is 3 m larger than the water to each side and upwards. The answer is read four frames later, as that of the probes is. A window holds back fewer frames than that, so there the processor does not wait for it. Without an answer the water counts as seen. An answer counts only while the camera is within 3 m and 15 degrees of where it was asked. If it goes farther than that in one frame, all answers are dropped, also when the next frame comes back. An answer that is later than four frames, as it can be in a browser, counts as none.
- **It is the box that has to be hidden, and not the water alone.** A wall that just covers the sheet leaves the box in the view, and the mirrored view is drawn for water that nobody sees. That is the price of having it ready when the camera moves on.

The price is a delay. Water that comes into view all at once mirrors the sky and the probes for at most four frames. That happens where the thing that hid it vanishes, as a door or a destroyed wall does. It happens round a corner close to the camera, where one step uncovers much of a pond far off, and with a turn that brings open water into the picture beside hidden water. The 3 m are enough where the thing is nearer to the water than to the camera, as a hill at the shore is. A test of the bounds on the processor would have no delay, but it would need a depth to test against, which it has not. Asking and drawing in the same frame would need indirect draws for every mesh of the mirror, and would still prepare them all.

Measured on 30 December 2026 on an Apple M5 at 1920 × 1080, release build: a pond before 2,000 spheres of 1,000 triangles each, the shadows of the sun at `High`. Whole frames in milliseconds, medians of six rounds in turns, 300 frames each without pauses:

| | Before | Now | The sheet as ordinary ground |
|---|---|---|---|
| Hidden behind a wall | 3.12 | **2.53** | 2.48 |
| Far off, a small part of the picture | 3.14 | **2.83** | 2.50 |
| Near, a large part of the picture | 3.11 | 3.12 | |

A first version asked the question in a pass of its own. That made water in full view 0.06 ms dearer.

### How fine it is (issue #1711)

The mirrored picture has half the height of the frame, and ripples and roughness break it up. It took the levels of detail of the camera and every thing down to parts of a pixel.

- **Coarser models.** Each thing is one level coarser than the camera shows it (`Viewer::Coarser`), or two with `CoarseMirroredView`. It follows the choice of the camera and does not measure sizes itself. So it needs no state against flicker, and a thing changes in the mirror when it changes in the camera.
- **No small things.** What fills fewer than 2 pixels of the mirrored picture from side to side is not drawn, or 4 with `CoarseMirroredView`. The size is that of the ball around each part of a model, where it stands in the picture: at the side it is wider than in the middle. What sends out light is drawn at any size: a lamp far off is a bright point in the water at night.

What a viewer can miss: a thing leaves the mirror from one frame to the next, without a change-over. Many small things side by side, such as reeds or a wood far off, leave it too, though together they were a surface. With 540 rows and a camera that sees 60 degrees, a tree of 10 m is left out from about 2,200 m on, and from 1,100 m with the coarse view. A thing whose coarser level has another outline or colour shows that in the mirror.

Measured on 30 December 2026 on an Apple M5: 2,000 trees of three levels (spheres of 4,096, 1,024 and 256 triangles) at 94 to 270 m and 2,000 stones of 24 cm behind a wide pond, the shadows of the sun at `High`, 1920 × 1080, release build. Milliseconds, medians of six rounds in turns, 300 frames each without pauses:

| What the water mirrors | Whole frame | The mirror alone | Triangles in the mirror |
|---|---|---|---|
| The sky and the probes | 2.86 | | |
| `MirroredView` before | 4.19 | 1.33 | 3.19 million |
| `MirroredView` now | **3.49** | **0.63** | 0.77 million |
| `CoarseMirroredView` | 3.35 | 0.50 | 0.51 million |

Models without levels of detail gain nothing from the first rule.

`CoarseMirroredView` is for the level `High`. No level has it yet: `WaterReflection::of` gives `High` the sky and the probes until the view with the ground in it costs about 1 ms there.

## Cost and alternatives

At 2560 × 1440 on an RTX 2080 SUPER the trial's 1280 × 720 reflected view added 2.35–2.54 ms to the median completed frame over the two views, still and moving. A 640 × 360 view saved at most 0.28 ms and softened the lantern ribs. Against a full-size ordinary camera drawing separately inverted geometry, mean absolute error in the four still crops was 0.16–0.68 display levels out of 255 at half size and 0.61–2.40 at quarter. These comparisons share the same water shading and ripple model.

An empty pass in the trial's screen-space reflection graph still cost 1.77–1.79 ms above the mirror-off baseline in two runs. The production graph schedules the planar capture directly and requires no screen reflections or depth pyramid. It writes the image straight into the main HDR attachment, without a scene colour copy.

The CPU tests world-space bounds once per object for the reflected list and batches surviving instances by mesh and material. In the trial, with 640 extra visible instances of one stone, CPU list preparation grew from about 39 to 51 µs. Camera and light bindings took about 11 µs and recording the batched draw commands about 4 µs in either case. Distinct meshes and materials increase the number of draw commands. Vertex and shading costs also depend on visible triangles, covered samples and lights. The ordinary camera range preserves the far skyline (since issue #1728 inside the rectangle of the water). The measured list cost did not justify dropping small bright sources or cutting the distant buildings out of the picture.

### RTX production measurements

The sky and reflected objects share one colour/depth pass. The sky draws at far depth after the geometry. Colour and depth stay available for the water lookup. There are no capture-to-texture or HDR scene copies. Only visible water triangles run the lookup. The water pieces are found in every frame, with the lists of what the camera sees (ADR-0231), and without one in the picture the renderer opens no pass and allocates no capture textures.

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

### Apple M5 whole-frame measurements

On head `919b5cbf` at 2560 × 1440, each block measured 120 unpaced frames through GPU completion on AC power. The columns follow run order. Each cell gives median / p95 in milliseconds. The last column gives the change in median for each adjacent on/off pair.

| Fixture | Off 1 | On 1 | On 2 | Off 2 | Paired changes (ms) |
|---|---:|---:|---:|---:|---:|
| Day, chasm, still | 5.384/6.391 | 6.101/7.089 | 6.109/7.113 | 5.395/6.371 | +0.717, +0.714 |
| Day, chasm, moving | 5.921/6.836 | 6.626/7.585 | 6.615/7.546 | 5.909/6.922 | +0.705, +0.706 |
| Day, shore, still | 4.797/5.785 | 5.288/6.260 | 5.290/6.308 | 4.785/5.848 | +0.491, +0.506 |
| Day, shore, moving | 5.322/6.297 | 5.807/6.799 | 5.824/6.816 | 5.343/5.651 | +0.484, +0.481 |
| Harbour, 320 stones | 1.917/2.136 | 2.338/2.553 | 2.339/2.532 | 1.905/2.092 | +0.421, +0.434 |
| Night, chasm, still | 4.374/4.596 | 4.831/5.859 | 4.821/5.803 | 4.363/5.339 | +0.457, +0.457 |
| Night, chasm, moving | 4.454/4.712 | 4.898/5.920 | 4.900/5.868 | 4.464/5.463 | +0.443, +0.437 |
| Night, shore, still | 4.096/5.079 | 4.454/5.419 | 4.439/5.402 | 4.096/4.376 | +0.358, +0.343 |
| Night, shore, moving | 4.207/4.535 | 4.534/5.582 | 4.526/4.738 | 4.210/4.436 | +0.327, +0.316 |

Separate paced Metal timestamps yielded 960 valid samples over eight blocks. Capture and lookup intervals overlap on this GPU. Adding their durations would count shared time twice. The paired whole-frame measurements above give the incremental cost to the player. All ten water cases passed both plain and with Metal API and shader validation. In the daylight fog picture, the water, quay and their reflections meet in the haze at the horizon.

### The cost of the lit base colour (issue #1374)

Measured on 29 December 2026 on an Apple M5 at 2560 × 1440, release build, the harbour of `measure_req_rnd_093_harbour` with 320 stones and the shadows of the sun at `High`. Six rounds in turns, 400 frames each without pauses, whole frames through the completion of the GPU, medians: 2.03 ms with the same surface as ordinary ground without a mirror, 2.44 ms with the mirror and the base colour added as light, 2.90 ms with the base colour lit. The lit colour costs 0.47 ms there (0.46 to 0.47 in four of the six rounds; 0.14 and 0.62 in the two that something disturbed). The water was lit twice there: in the pass of solid surfaces, and again under the mirrored picture. [ADR-0231](ADR-0231-level-water-is-lit-once-before-the-reflections.md) leaves out the first.

## Limits

Reflected objects receive scene fog on both legs. Aerial perspective covers the viewing leg from the eye to the water. One level and one capture per view. The water is opaque with a constant material base colour, which the scene lights, and scalar roughness. It does not show the bottom through the surface. Steep waves, intersecting mirrors and underwater views need other rendering techniques.
