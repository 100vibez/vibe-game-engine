# REQ-RND-179: A scene looks the same wherever it lies in the world

| Field | Value |
|---|---|
| ID | REQ-RND-179 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1769: dots on lit trunks at rest, 625 m from the origin |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Where a scene lies in the world SHALL NOT change its picture, up to 10 kilometres from the origin. The corners of what is drawn, the place that a pixel shows, and the ray that goes through it SHALL be counted from the camera. They SHALL NOT move between the places within a pixel that temporal smoothing looks through.

## Rationale

Deferred lighting has only the depth of a pixel and works out where in the world it is. The inverse of the whole matrix of the camera does that, but the place of the camera is in that matrix, and 32 bits then leave centimetres of error at hundreds of metres from the origin. The error is another one in each frame of temporal smoothing. Shades then jump from frame to frame, and the smoothing leaves single dark and light pixels at their edges.

## Acceptance criteria

1. What a pixel shows, up to 120 m from the camera, is found within 2 cm along the line of sight and within 0.001 of a pixel across it, whichever place within the pixel is looked through: with the camera at the origin and 625, 1,000 and 10,000 m away. The ray through a pixel is within 0.001 of a pixel there.
2. The same scene, lit at the origin, 1,000 m and 10,000 m away, gives the same picture: with temporal smoothing at most one pixel in 10,000 differs by more than 8 of 255, and without it at most one in 1,000. This holds with lit air and with level water.
3. While the camera stands still, at most 5 % more pixels change from frame to frame there than at the origin.
4. What stands 3 cm before a wall 40 m away is not hidden by it there: a pane of glass, a sprite, a text, a body that shines and one that moves. No pixel differs by more than 8 of 255 from the picture at the origin.
5. A sheet of level water 120 km wide, seen from 32 m above it, 2.3 km from the origin, is drawn whole: no pixel of it is left out.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_179_a_place_is_found_as_well_far_from_the_origin` and `req_rnd_179_a_ray_is_the_same_far_from_the_origin` in `crates/vibe-renderer/src/place_of_depth/tests.rs` |
| 2, 3 | `req_rnd_179_a_scene_looks_the_same_far_from_the_origin` in `crates/vibe-engine/tests/render_features/far_from_origin.rs` |
| 2, one flat face in the sun at the coast of an island | `req_rnd_179_a_flat_face_far_from_the_origin_does_not_shade_itself` there |
| 4 | `req_rnd_179_what_stands_close_before_a_wall_stays_before_it` there |
| 5 | `req_rnd_179_the_sea_is_drawn_whole_from_a_cliff` there |

## Notes

**Who counts from the camera.** From a depth: deferred lighting, the light of the probes on the screen, the bed of level water and what its mirrored picture shows, and how far the light in the air is seen. Rays: the sky, the sky in water, the light in the air and the air itself. Reflections of the screen, ambient occlusion and ray shadows go back through the lens alone and never had the fault.

**Corners.** All passes that write the depth of the camera or compare with it place their corners with one function, `clip_of_place`. A pass that did it in its own way would lose pixels to the others. The position of a corner is `@invariant` in each of them: without it the same function may give another last bit in another pass, and a corner that is 60 km away makes centimetres of it.

**What is not counted from the camera.** A place on the screen alone (x and y) keeps the whole matrix: there the error stays far under a pixel. So do `ObjectDepth`, which the editor compares only with itself, and the unlit pipeline, which has no other depth beside it. The maps of lamps have a lens of their own: issue #1770.

**What differs without smoothing** are single pixels, nearly all at the hard edges of shadows: in the scene of the test 116 of 518,400 at 1,000 m, and 3 when nothing throws a shadow. At 10,000 m they are 82 and 49.

**How far it can go.** The places themselves are numbers of 32 bits. At 10,000 m two of them that follow each other lie 1 mm apart, and at 100,000 m 8 mm. This is not cured here.
