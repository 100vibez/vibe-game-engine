# REQ-RND-080: A change of the colour or glow of still surfaces changes the indirect light without a flash

| Field | Value |
|---|---|
| ID | REQ-RND-080 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #950, found in #920; REQ-RND-071; REQ-RND-020; `docs/decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md` |
| Crates | `vibe-renderer` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, when only the colour or the glow of still surfaces changes, the indirect light that a surface receives SHALL, in every frame until the probes rest again, stay at most 3 % above the larger of its value before the change and its value at rest after it.

## Rationale

A user tunes a material by changing its colour in small steps, in the editor while the game plays (#920) or from a game. Each step flashes. In the Courtyard, about 8 frames after the ground was recoloured, the picture brightened sharply and then settled over about half a second (#950).

A change of the colour or the glow of a surface moves no surface. Since ADR-0138 (#916), every change of the scene that the rays of the probes go through makes each probe begin anew at its next measurement: it forgets its place, its light and its depths. That change is detected in `pass/indirect_light_pass.rs`, and a change of colour or glow counts as one: `surfaces_differ` (`objects/changes.rs`) finds it, and `ObjectTable::surfaces_changed` (`objects.rs`) reports it. ADR-0138 chose this for content that arrives in the first frames (REQ-RND-071). A probe that begins anew goes back to the centre of its cell, and is switched off while it is moved out of walls again; the probes around it take its weight. Before #916, a change of the scene kept what the probes had measured, as a change of the light still does (REQ-RND-071, criterion 2).

Measured on `develop` at c2b3431b, in the scene of the criteria below, on an NVIDIA GeForce RTX 2080 SUPER (Vulkan, driver 615.78.08). Values are the linear luminance before exposure. Each run had 420 frames to settle, recorded 10 frames before the change and 90 frames after it, then ran 420 more frames, and then recorded 10 more frames, whose mean is the value "at rest". Whether the probes rested was not asserted with `IndirectLightPass::rests`. Frames are counted from the frame of the change, which is frame 1. The luminance values of five runs agree to all six recorded decimals; the timings of the frames differ between runs. The floor changed from red (0.6, 0.25, 0.15) to grey 0.6, through the edit of the scene that the editor sends during Play:

- The new scene of the rays arrives in frame 2, and the probes begin anew.
- In the region of the criteria, low on the back wall, the luminance goes from 0.0417 to 0.0916 at rest. It is above its value at rest in frames 10 to 12 and 16 to 87, more than 3 % above it in frames 10 to 12 and 16 to 46, and highest in frames 26 to 28, at 0.1009, 10.1 % above.
- The same change of colour made through the lamp instead, a change of the light alone, is in no frame above the larger of the two values.
- Adding a cube, a change of the geometry, raises the same region to 19.5 % above its value at rest, and the mean of the whole picture to 4.8 % above its value at rest.

After the changes of colour, the mean of the whole picture does not overshoot. It has already changed by 38.5 % of its way (red to grey) and 45.0 % (grey to red) in the frame of the change, before the new scene of the rays arrives, because the floor is seen directly. It therefore cannot show the flash, and the criteria use a region that only bounced light reaches. In an open yard of 16 × 16 m under the sky, the same recolour gave no region above both values by more than 1.7 %: the flash depends on how the probes sit against the walls.

Not measured: a change of glow, the Courtyard, other GPUs and other graphics backends.

## Acceptance criteria

**The scene.** A closed room with an inside of 6 × 3 × 6 m. The floor, the ceiling and the four walls are boxes 0.5 m thick; the top of the floor is at y = 0, the inside of the back wall at z = −3. The walls and the ceiling are matte grey 0.7, the floor matte (roughness 0.9, not metal) in the colour that each criterion gives. The sun, the sky and the ambient light are off. One spot lamp at (0, 2.5, 0) points straight down, white, 40 cd, range 10 m, outer half-angle 0.6 rad, and lights only the middle of the floor. The camera is at (0, 1.6, 2.7) and looks at (0, 1.4, −3), with a vertical field of view of 60°, in a picture of 480 × 270 pixels. The renderer lays the probes of this scene 0.5 m apart, its smallest spacing.

**The region.** The mean linear luminance before exposure of the 9 × 9 pixels around where (1.2, 0.6, −3.0) on the back wall is seen. Only bounced light reaches it.

**At rest** means that `IndirectLightPass::rests` is true. "Before" is the value of the region in the frame before the change, once the probes rest; "after" is its value once they rest again after the change.

1. The floor changes from red (0.6, 0.25, 0.15) to grey 0.6, and in another run from grey to red. In every frame from the change until the probes rest again, and in no fewer than 120 frames, the region is at most 3 % above the larger of its values before and after.
2. The same as criterion 1, with the floor grey 0.6 in both runs, for a panel of 1 × 0.02 × 1 m lying on the floor with its centre at (1.5, 0.01, −2.0), matte black, whose glow (emissive colour white) changes from an intensity of 0 to 5, and in another run from 5 to 0. The intensity is that of the panel in the test of REQ-RND-020, criterion 4; the panel and the scene are not.
3. After each change of criteria 1 and 2, the region's value after differs from its value before by at least 20 % of the value before, and after 30 frames at least 40 % of that difference has happened, counted in its own direction. The region becomes brighter when the floor turns from red to grey and when the panel begins to glow, and darker in the reverse changes.
4. After the change of criterion 1 from red to grey, once the probes rest again, at most 0.5 % of the pixels of the picture differ by more than one step of 8 bits from the picture of a run in which the floor was grey from the first frame.
5. A matte grey cube of 0.8 m, which stands on the floor and touches no wall, changes in three runs together with the change of criterion 1 from red to grey:
   - it is added at (2.0, 0.4, −2.0) in the same frame as the change of colour;
   - it stands at (2.0, 0.4, −2.0) from the first frame and is moved to (−2.0, 0.4, −2.0) in the same frame as the change of colour;
   - it is added at (2.0, 0.4, −2.0) in the frame after the change of colour, while the scene of the rays for that change is still being prepared; the test holds that preparation back until the cube has been added, so that the two overlap.

   In each run, once the probes rest again, the picture meets the limit of REQ-RND-071, criterion 1, against a run in which the cube stood at its last place and the floor was grey from the first frame.
6. A change of the roughness of the floor from 0.9 to 0.2 alone, and of its metalness from 0 to 1 alone, leaves the probes at rest: `IndirectLightPass::rests` is true in every frame after it.

## Verification

| Criterion | Test |
|---|---|
| 1 to 4, 6 | Picture tests on the GPU in `crates/vibe-engine/tests/render_features/probe_material.rs`, which record the region in every frame after the change |
| 5 | Two picture tests in the same file; and `req_rnd_071_the_probes_end_the_same_whenever_the_content_arrived` in `crates/vibe-engine/tests/render_features/probe_history.rs` for REQ-RND-071, criterion 1. The first of the two holds back the preparation of the scene of the rays with `HeadlessRenderer::hold_probe_scenes` (ADR-0140) |
| Repeated changes | Unit tests `req_rnd_080_*` in `crates/vibe-renderer/src/gi/arrivals/tests.rs`, of the timeline of repeated changes in ADR-0140, amendment of 2026-12-20 |

## Notes

The limit of 3 % is not set by noise: the runs are deterministic on one GPU. It lies between what a change of the light alone gives today (never above both values) and what makes the probes begin anew (10.1 % for the change of colour, 19.5 % for the cube). Other regions of the walls and the ceiling stayed within 3 % during the flash in the region of the criteria, which is why the criteria name one region and its place.

Criterion 3 keeps a change of a surface from being slower than the light. REQ-RND-020, criterion 4, asks for 40 % after 15 frames when a lamp is switched on. A change of the lamp's colour in the scene of the criteria, which changes the light alone, reached 37 % to 45 % of its way in the region after 15 frames and 56 % to 62 % after 30, so 30 frames is the limit proposed here. When the probes begin anew, it reached 82 % to 93 % after 15 frames.

The pictures show the light, not where the probes are or what depths they measured. The criteria do not ask how the probes reach the light after the change; a decision record will (G3). It departs from ADR-0138, which makes the probes begin anew for any change of the scene of the rays. The number ADR-0140 is reserved for it on #950.

Out of scope:

- A change that the rays do not see: roughness, metalness and normal maps. The rays take one average colour and glow for each object. Criterion 6 checks that they leave the probes alone.
- The colour of objects that move, which are not part of the scene of the rays.
- A change of a masked material that moves its holes, and a texture that arrives late. These change where the surfaces are, or count as such today, and stay with REQ-RND-071.
- The reflection probes.
- How evenly the light changes in the picture (REQ-RND-105). Its steps are small, so with the default setting less than 40 % of a large change has arrived after 30 frames. Since 26 December 2026 the tests of criteria 1 to 4 show the light as it was measured, with `SceneBouncedLight::largest_step` at 0. The small steps can only make a rise smaller.
