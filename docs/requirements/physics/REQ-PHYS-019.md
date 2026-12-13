# REQ-PHYS-019: Queries test only the colliders near their path, and see every collider of the world

| Field | Value |
|---|---|
| ID | REQ-PHYS-019 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #562; item G4 of `devlog/roadmap/demo-game.md` (tracker #558); `crates/vibe-physics/src/world.rs` (`ray_cast`, `point_intersections`) |
| Crates | `vibe-physics` |

## Requirement

A ray cast, a shape cast and `point_intersections` SHALL test against their shape only the colliders whose bounding boxes lie on their path, so that their work does not grow with the number of colliders away from it, and they SHALL find every collider that the physics world holds, where the world holds it, also while the simulation is paused.

## Rationale

`ray_cast` and `point_intersections` tested every collider of the world, one after the other. The review of 2026-12-02 (`devlog/research/engine-review-2026-12-02.md`) noted it. A level has thousands of colliders, and a game casts several rays and shapes in each step.

The library keeps a tree of bounding boxes for its broad phase, and its query pipeline walks it. The step brings the tree up to date. When the simulation is paused there is no step, so a collider added or moved then would not be in the tree.

## Acceptance criteria

1. Among 100 and among 10 000 boxes without bodies on a grid, a ray cast straight down onto the box at the origin finds it and tests one collider, the same number for both.
2. Criterion 1 holds for a sphere cast.
3. Among 3600 far colliders, a ray cast and a sphere cast find the collider in their path.
4. After a dynamic body has fallen for 60 steps, a ray finds it where it is.
5. While `PhysicsConfig::paused` is set, a ray cast, a shape cast and `point_intersections` find a collider added during the pause and a collider moved during the pause where it is, and do not find a removed collider or a moved collider where it was.
6. After a pause in which a ground and a ball over it were added, the simulation goes on: the ball falls, comes to rest on the ground, and one `CollisionStarted` is sent.

## Verification

Criteria 1 and 2: `req_phys_019_a_ray_tests_the_colliders_near_it_and_not_the_others` and `req_phys_019_a_shape_cast_tests_the_colliders_near_it_and_not_the_others` in `crates/vibe-physics/src/query/cost.rs`. The library calls the filter of a query once for each collider whose box the query reaches, before it tests the shape; the tests count these calls. Criteria 3 to 6: tests named `req_phys_019_*` in `crates/vibe-physics/tests/queries.rs`.

## Notes

Measured once on an Apple M5 with `cargo test --release`, as the mean of 10 000 ray casts straight down onto a grid of boxes: 116 ns with 100 colliders, 91 ns with 10 000 and 68 ns with 90 000. The loop over every collider that the ray cast used before took 0.84 µs, 42 µs and 612 µs. These figures are not a criterion: they depend on the machine. The count of criterion 1 does not.

While the simulation is paused, `physics_step` puts the box of every collider into the tree in each fixed step, through the function of the library for that (`BroadPhaseBvh::set_aabb`), which the next step takes into account. This costs one box for each collider while paused, and nothing while the simulation runs.

A query sees the world as the physics systems last wrote it, in the phase `FixedStep`. A `Transform` changed by the game in `Update` moves the collider in the next fixed step, and a query sees the new place from then on. This is the same in Unity when its transforms are not synchronised automatically.
