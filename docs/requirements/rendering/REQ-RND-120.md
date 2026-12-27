# REQ-RND-120: A built-in shape of any size is drawn in short triangles

| Field | Value |
|---|---|
| ID | REQ-RND-120 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1342 |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL draw a built-in shape (cube, plane, sphere, capsule, cylinder) whose scale makes a triangle longer than 128 m with its triangles divided, so that none is longer. The divided shape SHALL be the same surface, with every normal, texture coordinate and tangent where it was, and without gaps.

## Rationale

A graphics card finds what a vertex gives to a pixel with an error that grows with the size of the triangle. The floor of a new scene is a cube of 2000 m. On an RTX 2080 SUPER the place of a pixel on its two triangles was wrong by a part of a pixel, and by another part after the camera turned by a tenth of a pixel: the pattern of the ground flickered, and a texture that repeats on such a floor moves in the same way. A game should not have to know this to make a large floor from a cube.

## Acceptance criteria

1. A cube whose scale gives it a side of 2000 m is drawn with each edge of its triangles divided into 23, which are 12 × 23 × 23 triangles: its diagonal of 2828 m in pieces of at most 128 m. A cube with sides of 90 m is drawn with its 12 triangles.
2. The parts follow the scale: a shape whose scale changes is divided anew when the number of parts changes, and has its first triangles again when it is small again. Turning or moving a shape does not divide it.
3. A divided shape covers the same surface with the same side out. Every vertex has the normal, the texture coordinate and the tangent that the triangle had at its place. Every edge is drawn once in each direction with the same bits at its ends, also where two faces of a cube meet, so no gap opens.
4. The picture of a divided cube is that of the same surface made of cubes that are not divided, to one level of 255.
5. An edge is divided into 64 parts at most, and a divided shape has 262,144 triangles at most. A shape that would need more keeps longer triangles.
6. With the floor of a new scene, the pattern of the ground changes by no more than REQ-EDITOR-289 allows when the camera turns by a tenth of a pixel, on a graphics card as on the software driver, up to 3840 × 2160.

## Verification

| Criterion | How |
|---|---|
| 1, 2, 4 | The `req_rnd_120_*` cases in `crates/vibe-engine/tests/render_features/large_shapes.rs`, on the GPU |
| 2, 3, 5 | `req_rnd_120_*` in `crates/vibe-engine/src/render/mesh_parts.rs` |
| 6 | `req_editor_289_ground_detail_stays_still_in_tenth_pixel_turns` in `crates/vibe-editor/tests/viewport_renderer/grid_floors/ground/motion.rs` at 640 × 360 and 1280 × 720; at 2560 × 1440 and 3840 × 2160 it was measured once on an RTX 2080 SUPER, with the numbers in the record |

## Notes

[ADR-0198](../../decisions/ADR-0198-long-triangles-of-built-in-shapes-are-divided.md) has the measurements, what was not chosen and the limits. A model from a file is not divided: its triangles are the author's.
