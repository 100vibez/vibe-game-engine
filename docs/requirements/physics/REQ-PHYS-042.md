# REQ-PHYS-042: A body stands and drives on sprung wheels that share their grip

| Field | Value |
|---|---|
| ID | REQ-PHYS-042 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #1595; the trackers #1589 and #1590 |
| Crates | `vibe-physics` |

## Requirement

A dynamic body whose entity has a `Vehicle` SHALL be carried by the wheels of that component. In each fixed step, before the step of the simulation, each wheel SHALL find the ground under it within its travel, push the body up by its spring and its damper, stop without a bounce at the end of its bump, and push the body along the ground by the drive and the brake that `VehicleDrive` asks of it and against its motion to the side. The two forces of a tyre along the ground together SHALL NOT be more than its grip times its load. `VehicleState` SHALL tell for each wheel its ground, travel, load, forces, the part of its grip in use, its slip angle and how far it rolled.

## Rationale

A kart or a car is felt through four patches of rubber. The body leans on the outer wheels in a bend, dips its nose under the brakes and squats under power, because each force acts where a tyre touches the road and not at the centre of the body. A tyre that already turns the body with all its grip has nothing left to brake with: that is why a driver brakes before the bend and not in it. Both come from this requirement and from nothing a game writes.

The numbers of a vehicle are those of a workshop: N/m, N·s/m, millimetres of travel, kilograms. A designer writes a sheet in them and the vehicle drives by the sheet. The game decides what is asked of each wheel: which wheels drive, how the brake is split, how far the wheels steer at a speed. So one kind of wheel serves a kart whose four wheels drive and a car whose rear wheels do.

How it works and what else was considered: [ADR-0214](../../decisions/ADR-0214-a-vehicle-on-wheels-that-are-not-bodies.md).

## Acceptance criteria

"The kart" is a body of 190 kg ([REQ-PHYS-040](REQ-PHYS-040.md)) whose centre of mass is 0.27 m over the road, under a shell that does not touch the road. It has four wheels of 0.3 m, 1.2 m apart from front to rear, 1.22 m apart at the front and 1.26 m at the rear. Each wheel carries 466 N at rest on a spring of 12 kN/m with a damper of 850 N·s/m, goes 65 mm up and 35 mm down, and has a second spring of 60 kN/m over the last 15 mm. Its tyres have a grip of 1.55 and share it in proportion. The road is flat and gravity is 9.81 m/s². A step is 1/60 s.

1. After its first steps an entity with a `Vehicle` has a `VehicleDrive` and a `VehicleState`. Without a body the state stays empty.
2. The kart stands: after 20 steps it has moved less than 1 mm, and each wheel has a travel within 1 mm of zero, a load of 466 N ± 1%, the normal of the road and a point on the road.
3. One metre over the road no wheel stands on ground: each has its droop as travel, -35 mm, and no load, and the kart falls as any body does.
4. With three times its mass the kart stands 54.6 mm ± 1 mm lower: 50 mm on the first spring and 4.6 mm on both. It swings for more than a second on its way there, and does not fall asleep before it is there.
5. Dropped so that it lands at 3 m/s, the kart goes down to the end of its bump, between 60 and 66 mm under its rest, does not leave the road again, and comes to rest within 1 mm of its rest.
6. With a drive of 332.5 N at each wheel the kart goes at 7 m/s ± 1% after one second, straight, and each wheel reports that force and that speed.
7. With brakes of 620 N at each front wheel and 330 N at each rear wheel the kart slows from 20 m/s to 10 m/s ± 1% in one second, stops after 20 m ± 0.3 m, and stands. No wheel rolls back: the brake stops a wheel and never turns it.
8. With brakes that ask for more than the tyres hold the kart slows at 1.55 g: after one second it goes at 20 - 15.2 m/s ± 2% of 15.2. Each tyre uses all of its grip, and its force is 1.55 times its load.
9. With a `WheelDrive::grip` of 0.5 it slows at half of that.
10. At 3 m/s, with the left front wheel on a circle of 5.39 m and the right one on a circle of 6.61 m, the kart turns to the left on a circle of 6.03 m ± 1% for its centre.
11. At 20 m/s with the front wheels at 0.3 rad the kart cannot turn as tightly as they ask. In every step the force of each tyre along the road is at most 1.55 times its load, and the body is pulled to the side at between 0.9 and 1.05 times 1.55 g at the most.
12. With a peak of 6° in the tune, tyres that go 3° to the side of where they point report that angle ± 0.05° and hold with half of their grip ± 2%.
13. On a slope of 10° the kart stands with brakes of 500 N at each wheel when its nose points down the slope, and without a brake when it stands across: it moves less than 1 mm in 5 s. Without a brake, nose down, it rolls 0.85 m ± 3% in the first second and stays straight.
14. A wall beside the kart that its tyres reach into, but its shell does not, changes nothing: the kart stands as in criterion 2. With its wheels 0.1 m further out, so that the tyres are 0.16 and 0.18 m in the wall, the same holds for a wall that is one box and for one of triangles in cells of 1 m, while the kart stands and while it rolls along the wall at 3 m/s and at 10 m/s for two seconds: in every step all four wheels stand on the road, none carries more than 1.5 times its load at rest or, once the kart has settled, less than 0.8 times it, the normal of each wheel is that of the road, and the kart rises by less than 2 mm and sinks by less than 5 mm. The same holds when the edge of one tyre only touches a wall of triangles, 1 mm short of it, at it and 1 mm in it, and when the middle of that wheel is in the plane of the wall, 1 mm before it and 1 mm behind it, so that half of the tyre is in the wall: at rest, at 3 m/s and at 10 m/s for two seconds. A wall beside a wheel hides no ground from it: before a step of 105 mm the front wheels stand on the step with the load that they have there without the wall, ± 5%, whether the wall is a box, a mesh of triangles, or one mesh with the step. The top edge of a wall of triangles 0.12 m high that the tyres are in carries no wheel, although the direction from that edge to the middle of the tyre leans up like ground, whichever way the triangles are wound. A sheet of triangles over the wheels, which the tyres are in from below, carries none, and neither does a face that falls away from the kart by 55° from an edge that the tyres reach over: its steepness is that of ground, and so is the direction from that edge to the middle of a tyre, but the tyre meets it from behind. Tyres that begin 15 mm in level triangles in cells of 1 m stand on the triangle under their middle, wherever the lines of the cells lie under them: the normal of each wheel is upright in every step, and the kart does not go 1 mm to the side in a second. A box, a hull and a round shape are judged by the direction from the touched point to the middle of the tyre alone, as they were, because at an edge of theirs that direction turns from one face to the next and the edge of a kerb so carries a tyre as it did; a triangle is judged by its own face as well, because one triangle of a wall does not know that nothing lies beyond its edge. So the edge of a step of 105 mm carries a tyre of 0.3 m from where that direction is 49.5° from upright, the same for a box, for the hull of its eight corners and for a mesh, and a kerb of 0.12 m with a top carries a tyre that hangs over its edge the same as a box and as triangles.
15. On a plate of 1000 kg that does not fall by itself the kart pushes the plate down: after one second the two together have the momentum that the weight of the kart gave them, ± 0.5%.
16. The kart sleeps after 2 s at rest and nothing is computed for it. A drive that is asked of a wheel wakes it.
17. A wheel rolls by the way it went: 5 rad ± 0.02 after 1.5 m.
18. The same requests in the same steps give the same pose of the body after 600 steps, bit for bit, in two runs on one machine.
19. The load of a wheel fades before the steepest ground. On ground up to 3° less steep than `steepest_ground`, 57° for the kart, a wheel has its whole load. From there the load falls with the cosine of the steepness, to nothing at the limit: on ground of 58.5° it is half of the load at 57°, ± a tenth of that load, and from 59.9° on it is less than a twentieth. Ground at the limit, which rounding takes in one step and refuses in the next, so gives next to no force either way. All that a wheel does on such ground fades with its load. The stop at the end of the bump gives that part of what it gives on ground that carries the whole load: a kart that comes down at 3 m/s with one wheel at the end of its bump on a bank, and one at rest there, gets from a bank of 58.5° half of what it gets at 57°, ± a tenth, and from 59.9° on less than a twentieth, as the force on its body and as the load that the wheel reports; a bank that can move is pushed back with the same, to 1%. Two wheels that meet the bank together stop one body, and each stop gives way by itself: so each gives a little more than that part, and never more than two that share one stop can, which for the part p that the ground carries is 2p / (1 + p). With both wheels of one side on the bank the kart gets 61% at 58.5° and 5% at 59.9°, less with every tenth of a degree, and less than a hundredth from 59.99° on. What ground that fades does not carry, the next ground on the way of the tyre does: with a road 10 mm under the place where a bank takes the tyre, the wheel carries the part of the 586 N of the bank that the bank carries and the rest of the 466 N of the road, ± 2% of 466 N, at every steepness from 56° to 61°, it reports the one of the two that carries more as its ground, and across the limit the kart stands at the same height to 0.2 mm. The triangles of one bank carry together what one of them would. The fade follows the tune: with a steepest ground of 30° it lies between 27° and 30°. A steepest ground of less than 3° has a fade that begins at level ground, and one of 0° or 0.01°, whose cosine is one, has none: level ground carries the whole load, and neither a slope of 30° nor the top edge of a low wall beside the wheels carries any.

## Verification

The tests `req_phys_042_*` in `crates/vibe-physics/tests/vehicle.rs` (criteria 1 to 7, 16 and 17) `crates/vibe-physics/tests/vehicle_walls.rs` (criteria 14 and 19) and `crates/vibe-physics/tests/vehicle_grip.rs` (the others). Each makes the kart in an app with `PhysicsPlugin` and steps it. The sharing of the grip is tested by itself in `crates/vibe-physics/src/vehicle/solve.rs`, and the arithmetic in `crates/vibe-physics/src/vehicle/math.rs`.

## Notes

3D only.

Forward is -Z of the body, up +Y and right +X. A positive steering angle turns a wheel to the left.

A cast finds a collider from the step after the one in which it was made: a vehicle that is made in the same step as its ground falls for that one step.

While a wheel stands on ground, the system adds the gravity of the step to the body itself and holds the body with a force against the gravity of the simulation, because the simulation adds gravity in parts of a step. That force is in the user force of the body, beside an `ExternalForce`.

Not there yet: a bar between the two wheels of an axle against leaning; a tyre in the shape of a cylinder (issue #1518); the mass of a movable ground in the search for the forces, so a light body that a wheel stands on is pushed harder than it should be; a vehicle that sleeps does not notice that its ground was moved away. The same path on two different machines is issue #1597.

A scene file and the editor do not know these components yet. A game adds them in code.
