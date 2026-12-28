# REQ-ASSET-043: A model keeps its nodes, its skins and its clips

| Field | Value |
|---|---|
| ID | REQ-ASSET-043 |
| Area | Assets |
| Priority | High |
| Status | Proposed |
| Source | Issue #1634; issue #1275; [ADR-0220](../../decisions/ADR-0220-figures-are-posed-on-the-cpu-and-the-skin-is-moved-once.md) |
| Crates | `vibe-assets` |

## Requirement

A loaded model SHALL hold every node of its source file with its name, its parent and its place at rest, the movements of the nodes as clips, and the skins that bind meshes to nodes, and the form of the model in a pack SHALL hold the same.

## Rationale

The reader multiplied the places of all parents into each mesh and dropped the rest: names, parents, nodes without a mesh, skins and animations. So a game could not turn the lid of a chest, could not put a light at a place that the model names (#1275), and could not move a figure (#1634).

## Acceptance criteria

1. A model has every node of the scene that is read, also one without a mesh, with its name, its parent and its place relative to the parent. A parent stands before its children.
2. The meshes of a model stand where they stood before. The reference pictures do not change.
3. An animation of the file is a clip with a name and a length. Its poses are evenly spread, 30 for a second, and the first and the last are those of the file. The spacing changes by as little as that needs. Values between the keys follow the kind of interpolation that the file names: a straight line, a step or a curve. A rotation goes the short way.
4. An animation that cannot be right is refused with its name and the fault: a count of values that does not fit, times that do not rise, a value that is not a number, or a length of more than an hour.
5. A skin has its joints, their matrices at rest, and up to four joints with weights for each vertex.
6. The model from a pack has the same nodes, clips and skins as the one from the source file. The version of the form is raised, so an old pack is refused with a message that says to build it again.
7. The report of the build names what is still left out, such as animations that change the shape of a mesh.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_asset_043_a_model_keeps_its_nodes_with_names_and_parents`, `req_asset_043_an_empty_node_has_its_place_in_the_model` in `crates/vibe-assets/tests/model_nodes.rs` |
| 2 | `req_asset_043_the_meshes_stand_where_their_nodes_are` in the same file, and the picture tests |
| 3 | `req_asset_043_a_clip_has_thirty_poses_a_second_from_its_first_to_its_last_key`, `req_asset_043_a_rotation_goes_the_short_way_and_never_jumps_to_its_opposite`, `req_asset_043_a_step_comes_in_the_pose_of_its_key`, `req_asset_043_a_curve_follows_the_slopes_of_its_keys`, `req_asset_043_a_shorter_channel_holds_its_last_value_and_nodes_outside_are_left_out` |
| 4 | `req_asset_043_an_animation_that_cannot_be_right_is_refused_by_name` |
| 5 | Not built. It comes with step 2 of ADR-0220 |
| 6 | `req_asset_043_the_pack_holds_the_same_nodes_and_clips`; `req_asset_043_a_clip_or_a_node_that_does_not_fit_the_model_is_refused` in `crates/vibe-assets/src/model/tests.rs`. Skins are open |
| 7 | `req_asset_043_the_pack_holds_the_same_nodes_and_clips` |

## Notes

- A clip that moves 60 nodes in position, rotation and scale takes 144 kB for two seconds.
- A step in the file comes in the pose at or after its key, so it can be up to 1/30 s late.
- How a clip is played is the subject of REQ-SCENE-059.
