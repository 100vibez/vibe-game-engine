# REQ-RND-030: A game adds a part of the picture without changing the engine

| Field | Value |
|---|---|
| ID | REQ-RND-030 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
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

No test exists yet.

## Notes

Depends on REQ-RND-029. Several views in one frame are not part of this requirement.
