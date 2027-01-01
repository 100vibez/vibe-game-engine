# REQ-RND-178: A view looks only at the objects of the levels of detail that it has chosen

| Field | Value |
|---|---|
| ID | REQ-RND-178 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1762 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

To find what it draws, a view SHALL look only at the objects of the level of detail that it has chosen for each thing, and at the objects of things without levels. The picture and the draw calls SHALL be those of a view that looks at every object.

## Rationale

The table of objects has every level of a thing all the time (REQ-RND-155), and a mesh of more than 16,384 triangles is there in pieces. One level of a thing is drawn, but every view of every frame looked at all of them: the camera, each shadow map that is drawn, the motion on the screen, the glow, the mirror of water. In a drive through a wood 33,410 of 43,181 objects belong to trees. When the trees got 16 objects in place of 11, the whole frame became about 0.5 ms longer, with fewer draw calls and no more work for the graphics card (#1762).

## Acceptance criteria

1. A list for the camera, for a shadow map, or for a view with a place of its own looks at the objects of the chosen level of each thing, and at no object of its other levels. While one level gives way to another, the camera looks at both. The table counts the objects that the lists of a frame have looked at.
2. The reference pictures and the counts of the benchmark are the same to the byte as before.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_178_a_list_looks_at_the_levels_that_its_view_has`, `req_rnd_178_each_view_looks_at_the_level_that_it_has_chosen` and `req_rnd_178_the_camera_alone_looks_at_both_levels_of_a_change` in `crates/vibe-renderer/src/objects/walk/tests.rs` |
| 2 | `req_rnd_178_each_view_has_the_objects_of_its_own_level` in `crates/vibe-engine/src/render/state/scene_objects/level_tests.rs`; `scripts/same_pictures.sh`; `vibe-benchmark counts --check tools/benchmark/counts.json` |

## Notes

Not covered: a list that is kept from one frame to the next, and leaving out a whole thing outside of the view before its objects are looked at.
