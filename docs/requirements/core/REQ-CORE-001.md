# REQ-CORE-001: Transform propagation runs after simulation and before rendering

| Field | Value |
|---|---|
| ID | REQ-CORE-001 |
| Area | Core runtime |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

The engine SHALL propagate transforms after gameplay and physics systems have run and before render extraction, in every frame.

## Rationale

There is a single schedule with no ordering contract, so a `Transform` changed by gameplay or physics can be rendered with a `GlobalTransform` from the previous frame.

## Acceptance criteria

1. A system that moves an entity in the update phase sees that movement reflected in the entity's `GlobalTransform` in the same frame's render extraction.
2. A body moved by the physics step is rendered at its new pose in the same frame.
3. The ordering is expressed in the schedule (system sets or stages), not by registration order.

## Verification

Integration test that runs one frame of the schedule with a system mutating a `Transform` and asserts the `GlobalTransform` seen after propagation.
