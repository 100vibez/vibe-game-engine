# REQ-RND-030: A game adds a part of the picture without changing the engine

| Field | Value |
|---|---|
| ID | REQ-RND-030 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | `docs/rendering/design.md`, "Features" and step 5 of "Order of the work"; ADR-0010; issue #217 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A game SHALL be able to add its own feature to the frame, and to fill a slot with its own version, through the interface that the engine's features use, without a change to any crate of the engine.

## Rationale

The design says that the engine's own versions "have no private way in". Today a game can only switch the engine's passes on and off. An outline around a selected object, or a game's own fog, needs a change to `pipeline_builder.rs`.

## Acceptance criteria

1. A test outside of `vibe-renderer` adds an effect that changes the lit picture at the point "before tone mapping", and the picture shows it.
2. The same for the points "after solid objects" and "after tone mapping".
3. A test fills the slot for ambient occlusion with a version of its own that writes a constant, and the picture shows it.
4. The feature of the test reads depth and normals through the same typed handles as the engine's features, and brings its own shader.
5. Removing the feature from the configuration removes all of its passes and textures.
6. The engine's features are built on the public interface alone. No item that they use is private to the crate.

## Verification

| Criterion | How |
|---|---|
| 1 to 5 | Picture tests in `crates/vibe-engine/tests/render_features/`, in a file of their own that uses only the public API |
| 6 | Review. The test file above compiles against the public API |

Every criterion has its test since #431 (step 6 of ADR-0010), all in `crates/vibe-engine/tests/render_features/game_features.rs`:

| Criterion | Test |
|---|---|
| 1, 2 | `a_feature_of_the_game_changes_the_picture_at_each_point`: the surfaces that face up take the colour of an effect of the game at each of the three points, and after tone mapping with fast smoothing as well; red and the side of a box stay as they were. `features_at_one_point_follow_each_other`: a second feature at the same point reads what the first drew |
| 3 | `a_version_of_ambient_occlusion_from_the_game_fills_the_slot`: a version that writes 0.5 leaves half of the light from the surroundings, which is all the light of the scene there, within 0.2% |
| 4 | The effect of 1 and 2 reads the picture, depth and normals with `PassResources::texture` by the handles of `FrameTargets`, and brings its own WGSL |
| 5 | `a_feature_taken_out_of_the_configuration_leaves_nothing_behind`: after the feature is taken out, the counts of a frame and its picture equal those of a renderer that never had it, and the engine has let the feature go |
| 6 | The same file uses only the public interface of `vibe-engine` and `vibe-renderer`. The engine's features use none of the items that are private to the crate since #439 |

## Notes

Depends on REQ-RND-029. Several views in one frame are not part of this requirement.
