# REQ-SCENE-050: A scene keeps the local pose of a 3D collider

| Field | Value |
|---|---|
| ID | REQ-SCENE-050 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #673, part of #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/673#issuecomment-7916853112) |
| Crates | `vibe-scene`, `vibe-engine`, `vibe-physics` |

## Requirement

A scene SHALL preserve the displacement and rotation of a 3D collider through saving, loading, building and spawning, with existing scenes retaining their collision geometry.

## Rationale

A scene can already supply a shape and its sizes (REQ-SCENE-003). A level author needs to put that shape above the model's pivot without changing the model, adding a child or depending on fetched content for a primitive.

## Acceptance criteria

1. A scene without an offset retains its geometry after its format header is updated to version 3. The reader refuses versionless documents and versions 1 and 2 with a diagnostic identifying the missing or unsupported version. Missing displacement means zero and missing rotation means identity, independently. These omissions produce no warning. Existing parent and child workarounds stay as authored. Unknown fields still follow REQ-SCENE-014.
2. A collider set in a scene, including through the scene builder for the shapes it offers, survives save, reopen and spawn through the engine registry with the same local pose. A built game reads the same geometry as the source scene. Neither the entity transform nor shape data absorbs the offset. Model and mesh selection, sensor, density, material properties, impact settings and collision groups survive. Under REQ-SCENE-016 criteria 1 and 4, every newly saved document writes the new current version, including resaves with identity or no offset. A version 2 reader refuses it before interpreting components. The new reader also refuses earlier scene versions; update the header before reading an older scene.
3. A malformed displacement or rotation, including an orientation that cannot define a rotation, gives a readable diagnostic naming the entity and collider. For an otherwise readable document, spawning skips that collider and still spawns the other valid components and entities. An invalid live edit reports a warning and leaves the previous valid collider in place. A valid edit changes the offset on the same spawned entity without restoring a transform or unrelated value changed by the game (REQ-SCENE-047).
4. The world box of REQ-SCENE-033 criterion 5 contains the displaced and turned shape at build time, including through a parent or scene instance. This holds even when the shape uses a model other than the visible mesh, or extends beyond that mesh. The box still includes the entity's other contributions. For a world build, a model used only by the collider is required too. Failure to read it stops the build and identifies scene, entity and file under REQ-SCENE-033 criterion 9. This also applies at zero offset and to existing scenes. Ordinary scene spawning retains the runtime wait and failure rules of REQ-PHYS-027.

## Verification

Tests named `req_scene_050_*` in `crates/vibe-engine/tests/scene_components/offsets.rs` check the builder, text and runtime bytes, invalid pose warning and live edits preserving game values. `crates/vibe-engine/tests/world_boxes.rs` verifies displaced and turned primitive bounds, a collider-only model, and a missing model at zero and nonzero offsets. Version checks are in `crates/vibe-scene/tests/format.rs` and `crates/vibe-scene/tests/instances/placing.rs`. The shipped scene fixtures use version 3.

Remaining verification includes the complete packed-game ray comparison and the instance-specific model bounds cases.

## Notes

At `7e714a48`, `crates/vibe-engine/src/scene_components.rs` registers defaults for `Collider`. In `world_boxes.rs`, the collider supplies a local box for primitive and explicit shapes, but neither model variant contributes one. Relying on the visible mesh alone would miss an offset. Covering the placed geometry means even a legacy world build can now fail on a missing collider-only model that previously went unchecked. Streaming policy is unchanged.

ADR-0165 reconciles REQ-SCENE-003, 016 and 033 with REQ-PHYS-034. Keeping version 2 for a placed collider risks an older reader warning about unknown fields under REQ-SCENE-014 and spawning a centred collider. ADR-0165 fixes representation, validation and version changes and supersedes the older-version reading rule of ADR-0011. The repository scenes and fixtures are updated mechanically.
