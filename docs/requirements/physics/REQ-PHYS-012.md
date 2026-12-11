# REQ-PHYS-012: A shape that cannot be built creates no collider and is reported

| Field | Value |
|---|---|
| ID | REQ-PHYS-012 |
| Area | Physics |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #50; `crates/vibe-physics/src/systems.rs`, now `sync.rs` (`sync_new_colliders`) |
| Crates | `vibe-physics` |

## Requirement

When rapier cannot build the shape of a `Collider`, the physics systems SHALL create no collider for the entity and SHALL log a warning that names the entity and the kind of shape.

## Rationale

`sync_new_colliders` builds `ColliderShape::ConvexHull` with `SharedShape::convex_hull`, which returns `None` when the points have no hull (fewer than three points, for example). It builds `ColliderShape::TriMesh` with `SharedShape::trimesh`, which returns an error, for example for an empty index list. In both cases the code falls back to `SharedShape::ball(0.5)` and logs only its usual "Created collider" line at debug level. The 2D code does the same for `ColliderShape::ConvexPolygon`.

The game gets a ball of radius 0.5 where it asked for a mesh, and the entity is registered as if nothing had happened. Nothing tells the author that the data is wrong.

The rationale describes the code before issue #306.

## Acceptance criteria

1. A `Collider` with `ColliderShape::ConvexHull` and no points creates no rapier collider: `PhysicsWorld::collider_handle` returns `None` for the entity and the number of colliders is unchanged.
2. The same holds for a `ConvexHull` of two points.
3. The same holds for a `ColliderShape::TriMesh` with vertices and no triangles.
4. The same holds for a `TriMesh` with a triangle index that is not smaller than the number of vertices. The system does not panic.
5. In each case one record at `warn` level is logged. It contains the entity and the name of the shape variant. It is logged once, not on every update.
6. In each case a ray cast aimed at the position of the entity returns no hit for it.
7. The rigid body of the entity, and the colliders of other entities added in the same update, are created as usual.
8. Replacing the component with a `Collider` whose shape can be built creates the collider.
9. With the `2d` feature, criteria 1, 5, 6, 7 and 8 hold for `ColliderShape::ConvexPolygon` with no points.

## Verification

Tests named `req_phys_012_*` in `crates/vibe-physics/tests/invalid_shapes.rs`, for criteria 1 to 8. They use a `vibe_core::App` with `PhysicsPlugin` and assert the handles and the number of colliders. For criterion 5 the test installs a `log::Log` implementation that collects the records. Criterion 9 has no test: it waits for the 2D job of REQ-PHYS-007.

## Notes

Design choice: no collider and a warning. A system has no caller to return an error to, and a ball that the game did not ask for gives wrong collisions that are hard to trace.

Alternatives:

- Make the constructors fallible: `ColliderShape` would get functions for a convex hull and a triangle mesh that return a `Result`, so that bad data is found where it is made. The variants have public fields and derive `Deserialize`, so data from a file would still reach the system unchecked, and this requirement is needed in either case.
- Log at `error` level instead of `warn`.
- Fall back to a box around the points. This hides the fault less than the ball does, and still hides it.

Criterion 4: the library does not check that an index names a vertex, so the engine checks every index before it builds the mesh.

**As built (issue #306).** A `Collider` that changes to a shape that cannot be built loses the collider it had, with the same warning. The warning is written once for each change of the component. The 2D code for `ConvexPolygon` is written in the same way and compiles, but no test runs it, so the status is `Implemented` and not `Verified`.

Criterion 8 is a case of REQ-PHYS-004.
