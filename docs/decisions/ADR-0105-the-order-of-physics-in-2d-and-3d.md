# ADR-0105: The systems of physics in 2D run after those in 3D, through a group of `vibe-core`

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#877) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-007, REQ-CORE-011. Issue #847, follows [ADR-0079](ADR-0079-physics-in-2d-beside-3d.md) |

## Context

Checked on `develop` at dad92a93:

- `vibe-physics` and `vibe-physics-2d` are built from one source, `crates/vibe-physics/src/`, with `cfg(dim3)` or `cfg(dim2)` (ADR-0079). `add_physics` in `plugin.rs` adds 14 systems in 3D and 13 in 2D (no `move_characters`) to the phase `FixedStep`, as one chain.
- An app with the plugins of both crates has two chains with no order between them. Both write `Transform` (`sync_new_bodies`, `sync_new_colliders`, `sync_changed_transforms`, `sync_transforms_to_ecs`, `record_step_poses`) and `StepPoses` (`keep_poses_before_step`, `record_step_poses`). `App::check_order` reports 12 pairs. Each simulation has bodies of its own components, so the results do not change today, but an app that checks its order cannot pass: the test of `examples/platformer` had to accept pairs in `FixedStep`.
- The 2D crate does not depend on the 3D one, and the 3D crate does not depend on the 2D one: a 3D game does not build `rapier2d`, and a 2D game should not build `rapier3d`. Both depend on `vibe-core`.
- A system can state its order to a system function or to a group declared with `system_group!` (`crates/vibe-ecs/src/order.rs`). `vibe-core` has two such groups, `StartOfFrame` and `WindowInput`, for the order of the phase `Input`.

So the order needs a name that both crates can write. A type made by the shared source is two types, one in each crate, and neither crate can name the systems of the other.

## Options considered

1. **A group of `vibe-core` with a value for each dimension**: `PhysicsSystems::Dim3` and `PhysicsSystems::Dim2`. The shared source puts its chain in the value of its `cfg`, and the 2D build adds `.after(PhysicsSystems::Dim3)`. In an app with one crate the other value is a group without systems, which the order allows. The `cfg` that already makes the two crates is all that differs, in one function of `plugin.rs`. A game can order its own systems of `FixedStep` after the physics of either dimension.
2. **One group of `vibe-core` for 3D only**, `Physics3d`, which the 2D build runs after. The same code; a game can order after 3D, but not after 2D.
3. **`vibe-physics-2d` depends on `vibe-physics`** and orders after its function `sync_velocities_from_rapier`. Every 2D game builds `rapier3d`, about 89 s of a clean build (ADR-0079).
4. **Both chains in one group of `vibe-core`** with `ambiguous_with` between them, so that the check does not report them. No order, only silence, and the border to the ECS library (`crates/vibe-ecs`) does not offer it.

Why 2D after 3D and not before: the order does not change the results today. 2D after 3D lets the 2D crate state it, and the 3D crate, which every game has, stays as it is.

## Decision

**Recommendation: option 1.** Implemented in the same branch:

- `vibe_core::PhysicsSystems`, in `crates/vibe-core/src/frame.rs` next to `StartOfFrame` and `WindowInput`, with `Dim3` and `Dim2`.
- `add_physics` puts its chain in its group: `in_group` in `crates/vibe-physics/src/plugin.rs` has a body for `cfg(dim3)` and one for `cfg(dim2)`; the second also states `.after(PhysicsSystems::Dim3)`.
- Criterion 6 of REQ-PHYS-007, with the test `req_phys_007_the_systems_of_2d_run_after_those_of_3d`.
- The test of `examples/platformer` asserts that no system is unordered, in every phase.

## Consequences

- An app with both crates passes `check_order`, whichever plugin it adds first. In each fixed step the 3D simulation steps, writes `Transform` and records its poses, and then the 2D one does.
- An app with one crate has the order it had: its chain is the same, in a group that nothing else is in.
- A system of `FixedStep` that reads what a step gave can state `.after(PhysicsSystems::Dim3)` or `.after(PhysicsSystems::Dim2)` and need not name a function of physics.

## Public names

For the maintainer to choose. In `vibe-core`: `PhysicsSystems`, with `Dim3` and `Dim2` (as the `cfg` of the two builds). Other choices: `PhysicsSystems::In3d` and `In2d`; `Physics::Space` and `Physics::Plane`.

## Not decided here

- Whether other crates of the engine order their systems of `FixedStep` against these groups. No system of the engine or of an example outside tests is in `FixedStep` today.
