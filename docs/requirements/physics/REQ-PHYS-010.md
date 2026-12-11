# REQ-PHYS-010: A collider has one sensor switch

| Field | Value |
|---|---|
| ID | REQ-PHYS-010 |
| Area | Physics |
| Priority | Low |
| Status | Verified |
| Source | Issue #50; `crates/vibe-physics/src/components.rs` (`Sensor`, `Collider::sensor`) |
| Crates | `vibe-physics` |

## Requirement

Whether a collider is a sensor SHALL be decided by the `sensor` field of its `Collider` component and by nothing else.

## Rationale

The crate has two ways to say that a collider is a sensor. `sync_new_colliders` in `systems.rs` reads the field `Collider::sensor` and passes it to rapier, so the field works. The marker component `Sensor` in `components.rs` is exported from the crate root and the crate prelude and is read by no system. An entity with the `Sensor` marker and `Collider::sensor == false` is a solid collider.

The rationale describes the code before issue #316.

## Acceptance criteria

1. A dynamic body falls through a static collider whose `Collider::sensor` is `true`.
2. A dynamic body comes to rest on the same collider when `Collider::sensor` is `false`.
3. `vibe-physics` exports no component named `Sensor`, and no other component that marks a collider as a sensor.

## Verification

Tests named `req_phys_010_*` in `crates/vibe-physics/tests/sensor.rs`, for criteria 1 and 2: they run fixed steps and assert the height of the body. Criterion 3 was checked by inspection: issue #316 removed the `Sensor` component, and no other item of the crate marks a collider as a sensor.

## Notes

Alternative: keep the `Sensor` marker and make a collider a sensor when the field is set or the marker is present. That keeps two sources for one fact, and needs a rule for what happens when the marker is removed while the field is `false`. The field already works and is saved with the component, so this requirement keeps the field.

A change of `Collider::sensor` after creation is a case of REQ-PHYS-004.
