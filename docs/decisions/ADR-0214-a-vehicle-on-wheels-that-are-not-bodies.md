# ADR-0214: A vehicle on wheels that are not bodies

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-27 |
| Serves | [REQ-PHYS-040](../requirements/physics/REQ-PHYS-040.md), [REQ-PHYS-041](../requirements/physics/REQ-PHYS-041.md), [REQ-PHYS-042](../requirements/physics/REQ-PHYS-042.md), issue #1595 |
| Rests on | [ADR-0025](ADR-0025-character-controller.md) |

## Context

Two games need a vehicle: a kart of 190 kg on a track with banks and jumps (#1590) and a sports car of 1,425 kg on a valley road (#1589). Their designer gives each as a sheet of numbers: mass, centre of mass, springs in N/m, travel in millimetres, a grip, and the accelerations that a person at the wheel should feel. The engine had bodies, colliders and casts, and no wheel.

The step is 1/60 s. At 86 m/s a wheel of 0.35 m turns about 240° in one step and moves 1.4 m.

## Options considered

1. **One body, and wheels that are casts.** In each step every wheel looks for the ground with a cast, and the engine computes the force of its spring and of its tyre and pushes the body with them.
2. **Wheels as bodies on joints.** Each wheel is a cylinder that the simulation holds to the body with a joint and a spring, and that rolls on the ground by friction. At the speeds above a wheel turns most of a circle in a step: the contact of a rolling cylinder jumps, and the grip of a tyre becomes whatever the solver of contacts leaves. The joints are not shown by the engine today, and the mass of a wheel (5% of the body) against that of the body makes them soft.
3. **A body that is moved by rules**, as the character is ([ADR-0025](ADR-0025-character-controller.md)): the game says where it goes. It cannot lean, land on its springs or be pushed by another body without a rule for each, and the sheet of the car asks for the transfer of load between the axles.
4. **The vehicle that comes with Rapier** (`DynamicRayCastVehicleController`). It is option 1, with these differences from what the sheets need: one ray for each wheel; a spring whose stiffness is scaled by the mass of the body and has no load at rest, so the numbers of a sheet do not go in; a grip to the front that is half of the grip to the side by a constant; the leaning that a tyre force causes is cut to a tenth by a constant that cannot be set; the ground is not pushed back.

## Decision

Option 1, in `crates/vibe-physics/src/vehicle/`, as a system that runs before the step of the simulation.

- **The body** is one dynamic body with a mass in numbers (`BodyMass`). Its collider is a shell over the ground.
- **The ground under a wheel** is found by a ball of the radius of the tyre, cast down along the up axis of the body from the end of the bump to the end of the droop. Between two faces of a road the normal of a ball turns from one to the other; that of a ray jumps. Every part that the ball meets on its way answers for itself: each collider, and each triangle of a mesh. A part that cannot carry the wheel is passed, and the ball goes on down to the next; the first part that can carry it is its ground. A ball that begins in several parts at once has met them all at the same time; its ground is then the one that it is deepest in. So a wall beside the wheel hides no ground from it, whether the ball is in the wall or only touches it, and what the wheel passes is left to the collider of the body. What decides is the face: for a triangle its own normal, so that the edge of a wall is no ground although the direction from the edge to the middle of the ball can lean up like ground, and a triangle whose front looks away from the ball carries nothing, as under an overhang. For every shape the direction from the touched point to the middle of the ball must be ground as well; for a box, a hull or a round shape that direction is the normal of the face that is touched, and at an edge it turns from one face to the next. The steepest ground is a limit (60°), and over the last 3° before it the load of the wheel falls to nothing, so that a face at the limit does not carry a wheel in one step and drop it in the next. All that the wheel does there fades with the load. The stop at the end of the bump gives way as the ground carries less, as a soft constraint does (Catto 2011, "Soft Constraints", Game Developers Conference): by itself it takes away that part of the approach, and nothing on ground that carries nothing. And a face that fades hides no ground: the ball goes on down, and the next part that it meets carries what is left, so that the wheel stands on both for the width of the fade and goes from the bank to the road under it without a jump. Of several faces that fade, each carries its part less what those before it carry, so the triangles of one bank carry together what one of them would (second review of the pull request of issue #1712, 30 December 2026). The wheel reports the forces of all its grounds together, and names the one that carries it with the largest force, the stop included: the part that the ground carries does not decide that, because at the end of the bump a face that carries the smaller part can push the harder. It turns once in a step, by its speed over the ground that it names (third review, same day). The first form of this, a nearest point of the world when the ball began in something, took one point for the whole ball: a wall nearer than the ground then hid the ground (issue #1712, 29 December 2026).
- **The spring** gives the load at rest, plus the stiffness times the travel, minus the damper times the speed at which the body leaves the ground; a second spring is added from a given travel. It is never a pull. At the end of the bump the body is stopped as by a contact without a bounce, one step ahead: it comes no nearer to the ground in a step than the wheel has travel left.
- **The tyre** asks for the impulse that stops its contact from moving to the side in this step, and along the wheel for the impulse of the drive and for that of the brake, which is never more than what stops the wheel. All wheels are solved together in rounds (Catto 2006, "Fast and Simple Physics using Sequential Impulses", Game Developers Conference). The two impulses of a tyre stay within its grip: the grip of the kind of ground, times the load, of which no more than three loads at rest count. A tune says how they share it: both in proportion, or turning first with a margin for the drive. A tyre with a peak slip angle holds less to the side under that angle.
- **Gravity** of the coming step is counted when the tyres hold, so a vehicle stands on a slope. The simulation adds gravity in parts of a step and moves the body between them; a push of the springs that came all at once, against a gravity that comes in parts, lifted a kart at rest by about 4 mm (measured by the tests of REQ-PHYS-042). So while a wheel stands on ground the system adds the gravity of the step to the body itself, and gives the body a force that takes the gravity of the simulation away. In the air the body is left to the simulation.
- **Sleep.** The simulation lets a body sleep under a speed at which a soft spring still moves by millimetres. A vehicle that moves faster than 0.01 m/s or 0.01 rad/s is kept awake, so that it comes to rest where its springs carry it.
- **What a game asks** is for each wheel: a steering angle, a drive force, a brake force and a scale of the grip. Which wheels drive, the split of the brake and the steering by speed are above this.
- **What a game reads** is for each wheel: ground, kind of surface, travel, load, the two forces, the part of the grip in use, slip angle, speed, point, normal and the angle rolled.
- **Movable ground** gets the opposite impulse of each wheel.
- **Arithmetic.** The code uses sums, products, divisions and square roots, and its own sine, cosine and arc tangent made of these, so that it adds no difference between two machines (issue #1597).

Four things are as in the vehicle systems that ship with other engines and physics libraries, which were read for this: wheels as casts and not bodies; a shape and not a ray for the cast where the ground has edges; the spring given at rest, in N/m, per wheel; and the load that counts for the grip cut off at a few loads at rest. One thing they offer was left out: steps of the vehicle inside a step of the simulation. The impulses here are found against the speed at the end of the step, which holds at 1/60 s for the stiffest spring of the two sheets (206 kN/m on 356 kg).

## Consequences

- A wheel has no mass and no spin of its own. A tyre does not spin up under power or lock under the brake; what a person sees of that is drawn by the game from the grip in use.
- A wheel stands on one point. A kerb lower than the travel is rolled over; one higher is met by the shell.
- The mass of a movable ground is not counted when the forces are found, so a light body under a wheel is pushed harder than it should be.
- A vehicle on its wheels and a body beside it do not fall by the same rule within a step: the vehicle gets the gravity of a step at once, the body in parts. Standing and driving this is not seen; in the air both fall alike.
- The force against gravity is in the user force of the body. With an `ExternalForce` on the entity both are added; other code that sets the force of the body of a vehicle directly in the library would take it away.
- A vehicle that sleeps is not computed, and does not notice that its ground was moved away. A drive that is asked of a wheel wakes it.
- Not there yet: a bar between the two wheels of an axle against leaning, and a tyre in the shape of a cylinder (issue #1518).
- 3D only.
