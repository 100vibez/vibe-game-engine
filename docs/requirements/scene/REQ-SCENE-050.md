# REQ-SCENE-050: A scene keeps the local pose of a 3D collider

| Field | Value |
|---|---|
| ID | REQ-SCENE-050 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #673, part of #558 |
| Crates | `vibe-scene`, `vibe-engine`, `vibe-physics` |

## Requirement

A scene SHALL preserve the displacement and rotation of a 3D collider through saving, loading, building and spawning, with existing scenes retaining their collision geometry.

## Rationale

A scene can already supply a shape and its sizes (REQ-SCENE-003). A level author needs to put that shape above the model's pivot without changing the model, adding a child or depending on fetched content for a primitive.

## Acceptance criteria

1. A previously valid scene without a collider offset, including a versionless document and versions 1 and 2, loads without migration by the author. Missing displacement means zero and missing rotation means identity, independently. These omissions produce no warning. Existing parent and child workarounds stay as authored. Unknown fields still follow REQ-SCENE-014.
2. A collider set in a scene, including through the scene builder for the shapes it offers, survives save, reopen and spawn through the engine registry with the same local pose. A built game reads the same geometry as the source scene. Neither the entity transform nor shape data absorbs the offset. Model and mesh selection, sensor, density, material properties, impact settings and collision groups survive. Under REQ-SCENE-016 criteria 1 and 4, every newly saved document writes the new current version, including resaves with identity or no offset. A version 2 reader refuses it before interpreting components. Unmodified older files remain readable as before.
3. A malformed displacement or rotation, including an orientation that cannot define a rotation, gives a readable diagnostic naming the entity and collider. For an otherwise readable document, spawning skips that collider and still spawns the other valid components and entities. An invalid live edit reports a warning and leaves the previous valid collider in place. A valid edit changes the offset on the same spawned entity without restoring a transform or unrelated value changed by the game (REQ-SCENE-047).
4. The world box of REQ-SCENE-033 criterion 5 contains the displaced and turned shape at build time, including through a parent or scene instance. This holds even when the shape uses a model other than the visible mesh, or extends beyond that mesh. The box still includes the entity's other contributions. For a world build, a model used only by the collider is required too. Failure to read it stops the build and identifies scene, entity and file under REQ-SCENE-033 criterion 9. This also applies at zero offset and to existing scenes. Ordinary scene spawning retains the runtime wait and failure rules of REQ-PHYS-027.

## Verification

Planned `req_scene_050_*` tests:

- **1–2.** Extend `crates/vibe-engine/tests/scene_components.rs` with old files, omitted parts, explicit identity, a turned box, a sensor and each model kind. Compare the spawned rotation by its action on three axes and position in metres within 0.0001. Load a built scene from a pack and repeat the hit and miss rays of REQ-PHYS-034. Save a legacy scene without an offset, one with explicit identity and one with a nonzero offset. Check the current version on each, refusal by a version 2 reader with both versions in the error, and successful loading of the untouched legacy file.
- **3.** Spawn a malformed collider beside a valid one and inspect the warnings and surviving components. Move a body in the game, change its friction there, then apply invalid and valid offsets through the edit path. Check identity, values and hits before and after the next step.
- **4.** In `crates/vibe-engine/tests/world_boxes.rs` check all eight transformed box corners and the extreme points of a separate asymmetric model beyond the visible mesh. Include an instance with unequal scale, a displaced static triangle mesh and a missing collider-only file in both a legacy scene and a scene with a nonzero offset. Check the build error and the distinct runtime failure path. Use small generated assets.

## Notes

At `7e714a48`, `crates/vibe-engine/src/scene_components.rs` registers defaults for `Collider`. In `world_boxes.rs`, the collider supplies a local box for primitive and explicit shapes, but neither model variant contributes one. Relying on the visible mesh alone would miss an offset. Covering the placed geometry means even a legacy world build can now fail on a missing collider-only model that previously went unchecked. Streaming policy is unchanged.

At acceptance reconcile REQ-SCENE-003, 016 and 033 with REQ-PHYS-034. Keeping version 2 for a placed collider risks an older reader warning about unknown fields under REQ-SCENE-014 and spawning a centred collider. G3 must settle representation, validation, versioning and compatibility under ADR-0011, including the cost of older readers refusing new files. No field names, format number, new builder interface or repository scene migration are decided here.
