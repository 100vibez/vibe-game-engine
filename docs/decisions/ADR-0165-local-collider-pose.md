# ADR-0165: The 3D collider has a local pose

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | Issue #673, REQ-PHYS-034, REQ-SCENE-050, REQ-EDITOR-280, REQ-SCENE-016, REQ-EDITOR-072 |

## Context

A model can have its origin at the base while its collision shape has an elevated centre. Putting the shape on another entity changes ownership of contacts and adds hierarchy and body bookkeeping. Moving the entity displaces meshes and child entities. A compound shape could encode a second transform, but it would duplicate the placement fields for every shape kind and complicate queries and character sweeps.

## Decision

Store two finite three-component vectors on the 3D Collider, `local_position` in metres and `local_rotation_degrees` in Euler XYZ degrees. Omission of either gives zero. Using angles in the existing Inspector convention preserves entered axes for multi-selection edits and avoids decomposing and rewriting a quaternion on every edit. Invalid data fails decoding through the registry. The 2D Collider and tile-generated geometry retain their own schemas.

From the same decomposition as the body, use signed scale S, rotation R and position P. Scale geometry along its own axes by abs(S), then turn it by the local quaternion Q derived from the angles. The scaled relative offset is S × d, so the world origin is P + R(S × d) and the shape orientation is RQ. Attach that relative pose to the physics body. Casts for a character start at the shape pose while translation is applied once to the body pivot. Follow the actual body during simulation. Keep the original local transform and scale signs during write-back.

With a mirrored entity, the decomposition folds the reflection into the signed scale and rotation; a locally turned shape uses RQ, so its orientation does not mirror the unmirrored turned shape.

Use the same placement in world bounds and editor wires. Resolve model meshes with the cooking code used by the game. A selected model shape is loaded and cooked on a bounded background queue; the editor draws only the resolved shape. Its contrasting strokes are clipped to the scene picture and do not participate in picking, mesh outlines or game rendering.

Scene packing also validates models used solely by colliders, including when a scene was kept from an earlier build. A named model that cannot be read fails the scene or world build and the diagnostic includes its name. For normal runtime loading, model colliders keep their existing waiting and failure states.

## Consequences

The scene format advances to 3 and the runtime form to 6. Every save writes version 3. The reader refuses versionless documents and all other versions under the maintainer's G2 decision. The repository's scene and test fixture headers are migrated mechanically, including Tower after #1227 merged. Existing authored geometry needs no additional pose fields. This supersedes the older-version reading rule of ADR-0011 and REQ-SCENE-016; earlier readers cannot interpret the new format, and previous runtime packs must be rebuilt. No compatibility decoder is kept.

The component and builder APIs gain local pose fields. Unequal scales still have the existing physics approximation for round shapes; the wire is taken from the scaled collision geometry. Model cooking and bounds checks cost work and memory per selected or built model. A separate model can make a world box wider than the visible mesh and can fail a build that previously omitted the collider. The editor's regular Inspector undo and live edit rules apply, including REQ-EDITOR-261 in Play.
