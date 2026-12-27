# REQ-PHYS-041: A collider has a kind of surface, and a tyre a grip on each kind

| Field | Value |
|---|---|
| ID | REQ-PHYS-041 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #1595; the trackers #1589 and #1590 |
| Crates | `vibe-physics` |

## Requirement

A collider SHALL carry the kind of its surface as a small number, `SurfaceKind`, to which the game gives the meaning. A `Vehicle` SHALL have a grip for each kind, and each of its tyres SHALL hold by the grip of the kind that it stands on. `VehicleState` SHALL tell the kind under each wheel.

## Rationale

The same tyre holds well on a road and badly on the grass beside it, and another vehicle on the same grass holds differently again. So the ground cannot carry the grip as one number: it says what it is, and each vehicle says how its tyres hold on that. The kart of #1590 has 1.55 on its deck, 1.40 on fabric and 0.80 on the runoff; the car of #1589 has 1.16 on a dry road and 0.50 on gravel.

`Collider::friction` stays what it is: the friction between two bodies that touch. A tyre does not use it.

The kind is also what a game reads for the sound and the dust of a wheel.

## Acceptance criteria

"The kart" is the vehicle of [REQ-PHYS-042](REQ-PHYS-042.md), with a grip of 1.55 on kind 0 and of 0.8 on kind 1.

1. On a road with `SurfaceKind(1)` the kart brakes from 20 m/s with all that its tyres hold at 0.8 g: after one second it goes at 20 - 7.85 m/s ± 2% of 7.85.
2. `VehicleState` gives the entity of the road and `SurfaceKind(1)` for each wheel.
3. A collider without the component is of kind 0: on a plain road the kart brakes at 1.55 g ([REQ-PHYS-042](REQ-PHYS-042.md), criterion 8).
4. A kind without an entry in the list has the grip of kind 0, and a vehicle with an empty list has a grip of 1.

## Verification

The tests `req_phys_041_*` in `crates/vibe-physics/tests/vehicle_grip.rs`.

## Notes

3D only.

The kind is read when a wheel finds its ground. One collider has one kind: a road with two surfaces has two colliders.

A scene file and the editor do not know `SurfaceKind` yet. A game adds it in code.
