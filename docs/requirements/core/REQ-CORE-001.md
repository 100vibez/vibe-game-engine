# REQ-CORE-001: Transform propagation runs after simulation and before rendering

| Field | Value |
|---|---|
| ID | REQ-CORE-001 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Finding #2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

The engine SHALL propagate transforms after gameplay and physics systems have run and before render extraction, in every frame.

## Rationale

There is a single schedule with no ordering contract, so a system that reads `GlobalTransform` after gameplay or physics has changed a `Transform` can see the value from the previous frame. Rendering computes world transforms itself at extraction and is not affected; physics write-back (REQ-PHYS-006) and gameplay code that reads `GlobalTransform` are.

## Acceptance criteria

1. A system that moves an entity in the update phase sees that movement reflected in the entity's `GlobalTransform` in a system that runs after propagation in the same frame.
2. A body moved by the physics step has an up-to-date `GlobalTransform` before the frame is rendered.
3. The ordering is expressed in the schedule (system sets or stages), not by registration order.

## Verification

Integration test that runs one frame of the schedule with a system mutating a `Transform` and asserts the `GlobalTransform` seen after propagation.

## Notes

[REQ-CORE-010](REQ-CORE-010.md) names the phases of the frame. The transforms are computed in `Derive`, after `FixedStep` and `Update` and before `Collect` and `Draw`.

**As built (issue #293).** `CorePlugin` adds `propagate_transforms` to `Derive`. The tests are `req_core_001_*` in `crates/vibe-core/tests/transforms.rs`, with the system that reads added before the system that moves. Criterion 2 is tested with a system of the test that moves an entity in `FixedStep`: physics has no system of its own yet, a game calls it from one of its systems. The test with a real body belongs to step 4 of ADR-0012 and to [REQ-PHYS-006](../physics/REQ-PHYS-006.md), and this requirement stays `Implemented` until then.

The rationale above describes the code before [REQ-CORE-016](REQ-CORE-016.md): the renderer now reads `GlobalTransform` too.

**Verified (issue #302).** Physics now runs as systems in `FixedStep`. `req_core_001_a_body_that_physics_moved_has_its_world_transform_in_the_same_frame` in `crates/vibe-physics/tests/plugin.rs` is the test of criterion 2 with a real body.
