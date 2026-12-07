# REQ-CORE-001: Transform propagation runs after simulation and before rendering

| Field | Value |
|---|---|
| ID | REQ-CORE-001 |
| Area | Core runtime |
| Priority | High |
| Status | Proposed |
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
