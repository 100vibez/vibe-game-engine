# REQ-PHYS-040: A body takes its mass in numbers, and is pushed at a point

| Field | Value |
|---|---|
| ID | REQ-PHYS-040 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #1595; the trackers #1589 and #1590 |
| Crates | `vibe-physics` |

## Requirement

A body whose entity has a `BodyMass` SHALL have the mass, the centre of mass and the inertia about its three axes that the component gives, whatever the shape and the density of its collider. `PhysicsWorld` SHALL give the centre of mass of a body in the world and the velocity of a point that moves with a body, and SHALL push a dynamic body once at a point in the world with an impulse, so that the body moves by its mass and turns by its inertia.

## Rationale

A body took its mass from the shape and the density of its collider, and a game could push it only at its centre of mass (`ExternalForce`, `ExternalImpulse`). A vehicle (#1595) needs both changed. Its mass and the height of its centre of mass are numbers of its tune, a kart of 190 kg with its centre 0.27 m over the road, while its collision shell is only a shape that is lifted off the ground. And each wheel pushes the body at the place where it touches the road: that push leans the body in a bend and dips its nose under braking, which a push at the centre does not do.

The same holds for anything that is tuned by numbers and pushed where it is touched: a boat on floats, a door that is hit at its edge.

## Acceptance criteria

Each body is a dynamic box without gravity, in steps of 1/60 s. "The kart" is a `BodyMass` of 190 kg, with its centre at (0, 0.27, 0) and an inertia of (90, 99, 72) kg·m².

1. After one step a body with the kart has a mass of 190 kg ± 0.001, its centre of mass at (0, 0.27, 0) in its own frame, and an inertia of (90, 99, 72) ± 0.01. The same holds for a collider of a density of 50.
2. `PhysicsWorld::centre_of_mass` gives the place in the world: for the kart at (1, 2, 3), turned by a quarter about Z, it is (0.73, 2, 3) ± 0.00001.
3. An impulse of 190 N·s along Z at the centre of mass gives the body 1 m/s along Z ± 0.00001 and no turning.
4. An impulse of 99 N·s along Z, one metre to the +X side of the centre of mass, turns the body at 1 rad/s about -Y ± 0.0001 and moves it at 99/190 m/s. `PhysicsWorld::velocity_at_point` then gives 99/190 + 1 m/s along Z for the point that was pushed.
5. `ExternalForce::at_point` gives the force and its torque about the centre of mass: 190 N along Y, one metre to the +Z side, has a torque of (-190, 0, 0) N·m, and after one second the body rises at 1 m/s ± 0.001 and turns at 190/90 rad/s about -X ± 0.01.
6. A static body and an entity without a body are not pushed: `apply_impulse_at_point` gives `false`. For an entity without a body the centre of mass and the velocity of a point are `None`.
7. A `BodyMass` that is added to a body that exists, or changed, counts from the next step on. A `Collider` that is changed afterwards does not bring its own mass back.
8. A body that lost its `BodyMass` has, after the next step, the mass and the centre of mass that its collider gives it.
9. A body that is made after the component has its mass. Without a body the component does nothing.
10. `BodyMass::of_box` gives the inertia of a box of one density: for 190 kg and sides of (1.6, 1.42, 2.1) m it is (101.75, 110.36, 72.46) ± 0.01.
11. The mass counts in the step in which it is given, before the pushes of that step: a body that is made with a `BodyMass` of 190 kg and an `ExternalImpulse` of 190 N·s along Z goes at 1 m/s ± 0.00001 after its first step.

## Verification

The tests `req_phys_040_*` in `crates/vibe-physics/tests/body_mass.rs`. Each makes bodies in an app with `PhysicsPlugin`, steps it, and reads the mass, the speed and the turning of the body in the library.

## Notes

3D only. `vibe-physics-2d` builds the same source and does not get the component.

The centre of mass is in the frame of the body, in metres; the scale of the entity does not move it. The inertia is about the axes of the body: a tensor that is turned against them is not supported.

A scene file and the editor do not know `BodyMass` yet. A game adds it in code.
