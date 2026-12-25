# ADR-0025: A character is a component and a system in the fixed step, on Rapier's controller

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#570) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-PHYS-020 to REQ-PHYS-024. Issue #563, item G3 of the demo game (#558) |

## Context

The player of the demo game walks, jumps, climbs steps and pushes boxes (`devlog/roadmap/demo-game.md`). A dynamic body is a poor player: it tips over, slides on slopes, bounces at steps and cannot be steered exactly. Shipped engines use a kinematic shape that is swept through the world instead, a character controller. The engine has none (`docs/systems/physics.md`, "Not working yet"). Rapier 0.36 has one, `rapier3d::control::KinematicCharacterController`, which the engine does not use.

The record decides what the engine offers over Rapier's controller, how a moving character meets the drawing between two steps of [ADR-0022](ADR-0022-poses-between-two-steps.md), who owns gravity, jumps and velocity, and how a character pushes dynamic bodies.

### What shipped engines offer

Three shipped engines were looked at, and Rapier. What each of the three does, with the sources, is kept outside this repository.

| Question | What was found |
|---|---|
| What a character is | In two of the three, a shape that forces do not move and that moves only when the game asks; one of the two says that it still affects the bodies in its path. In the third, a component of the character that owns all of its motion, in modes: walking, falling, swimming, flying |
| What the game does | In the first two, the game moves the character. In one it passes a displacement, in its own update. In the other it sets a velocity and calls a move in the fixed tick; the call slides, changes the velocity by what it hit, and says whether the character is on the floor. In the third, the game gives an input vector and asks for a jump; the component accelerates, brakes, falls and lands |
| Gravity | In the first two, the game adds gravity itself. One of them has a second call that takes a velocity and applies gravity. The third has a gravity scale, 1 by default |
| The jump | The third starts a jump at 420 cm/s by default: a jump of 0.90 m under 9.81 m/s². The template of a new script of one of the others has a speed of 5.0 and a jump velocity of 4.5, a jump of 1.03 m |
| Slopes | One climbs only slopes less steep than a limit in degrees; its example uses 45. One has a greatest floor angle of 45° by default. One has 44.8° by default, and its guide says about 45 degrees |
| Steps | One steps up a stair only if the stair is closer to the ground than a setting; its manual gives 0.1 to 0.4 m for a person of 2 m. One has a greatest step height of 45 cm by default. One has no step climbing; a proposal for it is open |
| The gap to other colliders | One lets two colliders come as close as a setting; its manual advises 10 % of the radius, and more than 0.01. One has a margin of 0.001 m by default |
| Snapping to the floor | One snaps over 0.1 m by default, and not while the body moves up. It stops on slopes by default, and slides at most 6 times in a move |
| What a move reports | One says whether the character is on the ground, where it was hit, and its velocity, which is measured and not an input. One says whether the character is on the floor |
| Pushing dynamic bodies | Two of the three leave the push to the game; the example of one of them sets the velocity of a body that the character hit. The third has a mass, 100 kg by default, for when momentum is given to the character; with a switch it pushes the physics objects that it walks into, by a factor |
| Other defaults | One: a walking speed of 600 cm/s, a control in the air of 0.05, and a capsule with a radius of 34 cm and a half height of 88 cm. One: a shortest move, below which a move does nothing, which its manual says to leave at 0 |

The defaults of the engine whose component owns the motion were read in the source of an older version of it, and were not checked against the current version.

**Rapier 0.36, `KinematicCharacterController`** (`src/control/character_controller.rs`, and the [user guide](https://rapier.rs/docs/user_guides/rust/character_controller)). A call: `move_shape(dt, queries, shape, pose, desired_translation, on_hit)` sweeps a shape, slides it along what it hits and returns the translation and a grounded flag. The caller moves the body and adds gravity: "it is up to you to emulate gravity". Settings and defaults:

- `offset`, the gap to keep, 1 % of the height of the shape.
- `max_slope_climb_angle` and `min_slope_slide_angle`, both 45°.
- `snap_to_ground` 20 % of the height.
- `autostep`, off by default, with `max_height`, `min_width` and `include_dynamic_bodies`.

`solve_character_collision_impulses` gives the dynamic bodies that the character hit an impulse from its mass; dynamic bodies are otherwise not pushed, because "the character controller's offset prevents actual contacts from happening".

Two findings in the code of Rapier 0.36 decide part of what follows:

1. Its step climbing moves the character onto the step by at most the rest of the move of the call, and then by the full step height down again when that rest is short. A character that moves 3 cm in a step of 1/60 s never climbs. A test with a capsule of 0.3 m and a step of 0.28 m found this.
2. Its push uses the part of the move that is left after the hit. A character that pushes a box touches it again in each step with little of its move left; a box of 1 kg moved half as fast as the character in a test.

## Options considered

### What the engine offers over Rapier's controller

1. **A thin call.** A function that a game calls in its own system in the fixed step, with Rapier's settings, like `move_shape`. It is the least code. Each game writes gravity, the jump, the ground state and the push, and has to order its system against physics. Nothing in a scene file says that an entity is a character, so the editor cannot show one.
2. **A component with settings and a system in the fixed step.** `CharacterController` holds the settings, the game sets a wanted motion, and a system of `PhysicsPlugin` moves the character before the step of the simulation. The engine owns gravity, the jump, the ground and the push, and a scene file can make a character. Rapier's own plugin for another engine does the same with a component of its own. It is more code, and the engine decides behaviours a game may want different.

### How the shape and the body are given

1. **The controller owns its shape.** `CharacterController` has a radius and a height, and the system makes a body and a capsule in Rapier. The editor shows one component. But the body would be outside the systems that make, remove, move and record bodies, so removal, collision groups, sensors and the poses of ADR-0022 would need a second path.
2. **The entity has a body and a collider as any other.** The character is `RigidBodyType::KinematicPositionBased` with a `Collider`, best a capsule, and the controller reads the shape from the collider. Every existing path works: the body is made, removed, recorded for drawing, and the collider has groups and events. A scene file names three components where it could name one.

### Interpolation (ADR-0022)

1. **Move the body before the step.** The system sets where the kinematic body goes in the step, as a game that moves a platform in the fixed step does. The step moves it, `sync_transforms_to_ecs` writes the `Transform`, `record_step_poses` records the two poses, and the renderer draws between them. Nothing new is needed.
2. **Move the body after the step, by putting it there.** The character would be put at its new place, which ADR-0022 draws at once, so a walking character would move in jumps of one step. It would need its own record of poses.

### Who owns gravity, the jump and the velocity

1. **The game, as in Rapier.** The game keeps a velocity, adds gravity, starts a jump and passes a displacement. Every game writes the same lines, and a game that writes them in `Update` moves the character unevenly.
2. **The controller.** The game sets a wanted walking velocity and asks for a jump; the controller keeps the vertical speed, applies `PhysicsConfig::gravity` times its own scale, starts the jump, stops it at a ceiling and ends it on the ground. A game cannot shape a jump with this alone, but it can set the vertical speed that the controller keeps.

### How it pushes dynamic bodies

1. **Not at all.** The game reads the hits and pushes. A puzzle with boxes then needs code of its own for the main thing that the player does.
2. **Rapier's impulse.** Half speed on a light box, as found above.
3. **An impulse from the wanted velocity and two masses.** Each dynamic body that the move hit gets the impulse that makes its point of contact move away at the velocity of the character, shared by the two masses as in a contact without bounce. The character has a mass.

### Steps

1. **Rapier's autostep.** It does not climb at the speed of a walk (finding 1).
2. **A step of the engine.** When a character on the ground is stopped while it walks, it goes up by the step height, forward by its move, and down onto what is there. It is accepted when that ground is walkable and not higher than the step height over the ground the character stood on. The character climbs over the edge of a step in a few steps of the simulation.

## Decision

Option 2 for each question, and option 3 for the push.

- **`CharacterController`** is a component with the settings, read from a scene file under the name `CharacterController`, with a default for each field that is left out. The entity also has `RigidBodyType::KinematicPositionBased` and a `Collider`. A controller on another entity does nothing, with a warning when the component changes.
- **`CharacterMotion`** is what the game asks: `walk`, a velocity in the world whose part along Y is not used, and `jump`, which the next step uses and sets back to `false`. It can be set in any phase.
- **`CharacterState`** is what the step did: `grounded`, `sliding` (on ground too steep to stand on), `ground` (the entity under it), `velocity` (the move divided by the step) and `vertical_speed`, which the game can set.
- The system gives a character without a `CharacterMotion` or a `CharacterState` these components, once. So a character of a scene file falls and stands without code of the game.
- **`move_characters`** runs in `FixedStep` after the forces and before the poses before the step are kept. It calls `move_shape` for sliding along walls and slopes, with Rapier's step and snap off. It snaps and finds the ground itself, with a sweep of the shape and a short ray for the normal of the surface, so that a character on the edge of a step stands on the step. It climbs steps itself (option 2 of *Steps*).
- The collider of a character takes part in pairs with every kind of body, so that a sensor without a body, which counts as fixed, notices it. Rapier leaves kinematic–fixed pairs out by default.
- Up is +Y. The vertical part of `PhysicsConfig::gravity` is used.

The defaults:

| Field | Default | Source |
|---|---|---|
| `max_step_height` | 0.3 m | The manual of one engine: 0.1 to 0.4 m for a person of 2 m. Another engine: 0.45 m |
| `max_slope_degrees` | 45 | The default of one engine and of Rapier, and the example of another engine; the third engine 44.8 |
| `snap_to_ground` | 0.3 m | As high as the step: the character goes down any step it climbs without falling. One engine 0.1 m, Rapier 20 % of the height (0.36 m for 1.8 m) |
| `skin` | 0.02 m | Rapier: 1 % of the height, 0.018 m for 1.8 m. One engine: more than 0.01 and 10 % of the radius. Another engine 0.001 m |
| `jump_height` | 1.0 m | One engine 0.90 m, the template of another 1.03 m |
| `gravity_scale` | 1 | One of the engines |
| `mass` | 100 kg | One of the engines |

## Consequences

- A game makes a player with three components and sets `CharacterMotion` from its input; it reads `CharacterState`. It writes no system in the fixed step.
- The walking character is drawn between two steps as any body. **Turning the character's `Transform` in `Update` stops that** for the frame: ADR-0022 draws a body whose `Transform` the game changed outside the fixed step at its new place. A first-person game turns a camera under the character, not the character; the capsule does not need to turn. `docs/systems/physics.md` says so.
- Acceleration, braking and control in the air belong to the game: the character walks at the wanted velocity at once, also in the air. One of the three engines that were looked at has these in its component; the other two leave them to the game.
- A pushed box is moved by the momentum of the character's mass in each step it touches the box. The character has no limit of force: it pushes a box of 1000 kg at about half its speed. A limit can be added as a setting later.
- A character steps onto anything up to the step height, dynamic bodies included.
- A character standing on a moving platform is not carried yet. Rapier carries a character on a kinematic body when it moves along it, but no test checks it here, and the demo needs it only in level 3.
- A collider that is made in the same step as the character is not seen by its queries until the step after: Rapier adds it to the tree of the queries in the step.
- The engine owns code for ground, steps and push that Rapier also has. It is tested against the requirements, and Rapier's slide is still used.
- The 2D build has no character controller.

## Not decided here

- Crouching, swimming, flying and ladders.
- Carrying a box: the demo's `Pickup` does it with a ray cast (G4) and game code.
- Moving platforms, as above.

## Amendment of 21 December 2026 for translating platforms

**Status of this amendment.** Proposed. Merging the pull request that adds this record is the maintainer's acceptance.

**Serves** [REQ-PHYS-033](../requirements/physics/REQ-PHYS-033.md) (#1143). This supersedes the moving-platform limitation and the corresponding open question above for horizontal boxes translating in 3D.

The game supplies the platform target before physics. Reading the last velocity would miss starts and reversals. Adding the translation after the controller moves could push a character through a wall. Even with the platform stopped, sweeping against the supporting box can stall a walk at repeated hits at time zero.

Use the support from the last completed step. Discard a missing or filtered support before gravity and jump. A jump detaches before carry and inherits no platform velocity. Otherwise add the position target minus the current position of the supporting kinematic box to the requested walk. Sweep that combined motion once against obstacles, excluding the support to avoid a second contribution from the library.

The query tree still has the old box. Test the final capsule back in that frame by subtracting the box displacement for the downward cast. This costs a support query but preserves the rim and skin rules without moving the tree. At a flush crossing from a fixed landing to a stopped deck the walk continues across the seam. Before a fall sweep, look down from the requested horizontal destination through the fall distance plus ground reach. Exclude a deck found there from the sweep and test its new top separately. This avoids applying friction from its previous velocity on landing. A new support carries from the next step. On departure, the last supported move stands and the next step starts falling without inherited velocity.

Check the fixed steps in `character_platform.rs`, including blocked travel, stops, reversal, departure, jumps and landing. Rotation, crushing and imparting momentum to other bodies through carry remain outside this decision.

## Amendment of 26 December 2026: how far the ground is

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 4 of [REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md) (#1307). It changes one sentence of the decision above: the system "snaps and finds the ground itself, with a sweep of the shape". The sweep still finds a ground. How far the ground is no longer comes from the sweep.

**What was wrong.** A sweep of the library (a cast of a shape) ends its search by a tolerance that grows with the size of the two shapes. Measured in `vibe-physics`, with the library at 0.31.1 of its collision crate, over a grid of places and seven heights between 19 and 50 mm over the ground, with a probe that is not kept:

| Shape of the character | Ground | Largest error of the cast | Largest error of the closest points |
|---|---|---|---|
| Capsule | Box of 6 × 4 × 2.2 m | 0.64 to 0.83 mm | 0.054 mm; by its segment 0.0003 mm |
| Ball | The same box | 0.33 mm | none |
| Box, cylinder, cone | The same box | 0.002 to 0.019 mm | 0.0001 mm |
| Capsule | Floor of 100 m | 0.002 to 0.36 mm | 4.7 to 35 mm; by its segment 0.0002 mm |
| Box, cylinder, cone | Floor of 100 m | 15 to 17 mm | 0.0002 mm |
| Capsule | Floor of 1 km | 250 to 310 mm | 130 to 150 mm; by its segment 0.0002 mm |
| Box, cylinder, cone | Floor of 1 km | 16 mm | none: the library reports that the shapes intersect |

A character goes down by this answer in every step and stays where it is when the answer is under 0.1 mm. With an error over that, it goes down in one step and up in the next, without end (#1307: 0.146 mm in every step on the box of the first row).

**Options.**

1. *A wider band in which the character stays.* The error has no bound that holds for every size, and a band of millimetres lets a character hang over the ground or sink into its skin by as much. Rejected.
2. *Keep the character where it is while it does not ask to move and its ground does not move.* It hides the error at rest only: a walking character would still change its height by the error in every step. Rejected.
3. *Measure by closest points.* The closest points of two shapes with flat sides are exact at every size of the table. A round shape has to be taken apart first: a capsule as its segment with a radius, because the search of the library over a round shape is as rough as its cast.

**Decision.** Option 3. After the sweep found a ground, the system looks at every collider near the way down, and takes for each the place at which the shape keeps exactly its skin to it: by Newton's method on the distance of the closest points. The distance of two convex shapes along a straight move is convex, so a search that is over the place cannot pass it; one that starts inside the skin goes up past the place in its first round and comes down to it from there. A collider made of parts, as a mesh of triangles, is measured part by part, because its closest point can be on a wall beside the character. A part that is beside the shape (less than 5 % of a move down comes off the distance to it) does not count. The ground is the collider that the shape reaches first. What is beside the character, as the edge of a step higher than it climbs, is left out by the rule that the sweep used already.

Where a collider cannot be measured so, the answer of the sweep stays for that collider, and another collider replaces it only when the shape reaches it earlier. The second part of this amendment lists the four cases.

**What follows.**

- A character that stands has the same place in every bit, with each shape and on each ground of criterion 4.
- A character that walks keeps its height: on the box of the first row at 4 m/s its height changed by 0.36 mm in a step before and by 0.00006 mm after. The band of 0.1 mm stays, so a walking character can still sit up to 0.1 mm off its skin.
- The cost is one search for near colliders and two measures of closest points for a ground that is level, for each character in each step. The second part of this amendment has the times, on a box and on meshes.
- The sweeps of the library that move a character along walls and up steps are as rough as before (#1401). The shape casts that a game asks of `PhysicsWorld` were not measured: they cast with a target distance of zero, which takes another branch of the library than the casts of the table.

## Amendment of 26 December 2026, second part: where the search ends and which parts are measured

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 4 of [REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md) (#1405). The independent review of the first part found two faults in the measure, after it was merged.

**What was wrong.**

1. *The search did not end where the numbers are large.* It ended when a round moved the shape by less than 1 µm. The distance is taken from points in the coordinates of the world, and `f32` numbers are 3.8 µm apart from 32 m, 7.6 µm from 64 m and 15 µm from 128 m. Where no number lies within 1 µm of the distance that is looked for, the eight rounds passed, the measure gave nothing, and the rough answer of the sweep was used without a word: the fault of #1307 again. With three grounds added to the test (4 shapes × 147 places each): a capsule on a box with its top at 200 m moved at 8 places, by up to 0.50 mm; a ball on a mesh at 200 m at 18, by up to 0.20 mm; on a box of 400 m around the origin, whose top is 200 m from its own centre, a capsule at 23 and a ball at 4, by up to 0.23 mm. In 2D a box on a floor at 200 m moved at 9 of 120 places, by up to 13 mm.
2. *Every triangle near the feet was measured.* On a mesh that made a step with standing characters about a half longer (the table below).

**Decision.**

1. *The search ends by the spacing of the numbers where that is wider than 1 µm:* when a round moves the shape by less than 2.4 × 10⁻⁷ (twice the spacing of `f32`) of the largest coordinate of the two closest points, in the world and in the frame of the part. That is 5 µm at 20 m and 48 µm at 200 m; within 4 m of the origin of the world and of the collider it is the 1 µm of the first part. The last round is still applied, so the answer is as exact as the numbers are, not as wide as this end. Without this rule the three tests at 200 m fail as in the list above; with it they pass.
2. *Parts that cannot be the ground are not measured.* The parts of a collider are taken in the order in which the shape can reach them at the earliest, by the boxes around the shape and around each part. No part is measured that the shape cannot reach before the ground that is found already, and the search for one part is given up as soon as its closest points show the same. A move down by a length brings two shapes nearer by no more than that length, so both rules leave out only parts that would lose.

**Considered and not taken: to measure in the frame of the character.** It takes the height in the world out of the numbers, and the box at 200 m then stands still without the end by the spacing. It does not help where the top of a ground is far from the centre of its own collider (the box of 400 m, the mesh at 200 m): those two tests failed with it alone. So the end by the spacing is needed in either case, and it is enough alone. The measure stays in the coordinates of the world. With it, the 32 places that were compared on the path of `req_phys_020_a_character_slides_along_a_wall_with_the_part_along_it` are the same in every digit as with the first part.

**Found on the way, not repaired here.** The measure in the frame of the character changed the place of a walking character in its last bits, and that test then failed: in one step the move of the library along a wall gave the whole move that was asked, 5 cm of it into the wall, and the character stayed there. That step began 0.12 mm inside the skin at the wall. The measure of the ground has no part in that move; that it cannot happen with the measure in the coordinates of the world was not shown, only that the test passes. It is recorded in #1401, which is about the sweeps along walls.

**Up to which height.** The place of a character is itself an `f32`: it can stand only every 15 µm at 200 m and every 61 µm at 1 km. Above about 1 km the spacing reaches the band of 0.1 mm inside which a character is not moved, and no measure can then keep criterion 4. The tests go up to 200 m; nothing higher was tried.

**When the answer of the sweep stays for a collider.** Four cases:

1. The library gives no closest points: the two shapes intersect (a box or a cylinder that is deeper in the ground than its skin), or it does not support the pair (a ground of heights or of voxels of the library; the engine's own `Collider` has neither).
2. The search does not end in its eight rounds. No ground of the tests does this any more. Pairs with a round side were not measured: a cylinder on its rim, or a ground that is a cylinder on its side or a cone, where the closest points of the library can move by more than the end allows.
3. The part is beside the shape: less than 5 % of a move down comes off the distance to it.
4. By the exact measure the ground is further down than the reach, though the sweep found it inside.

The rule for "beside" of the measure (case 3) and the older one of the sweep (a contact higher than the centre of the round bottom) do not agree in a window of 0.24 mm of place at the edge of a ledge; there the answer of the sweep stays between two colliders, and inside one mesh the lower triangle counts.

**Which collider is the ground.** The one that the shape reaches first by the measure, and of two that it reaches at the same distance the one that was measured first: among colliders in the order in which the queries give them, among the parts of one collider the part whose box is nearest. It is the same in every step while the character stands.

**A character that is in the ground.** Before the first part, a character in the ground came out by one skin in a step. A capsule or a ball now comes out in one step, because its overlap is measured (a capsule down to an overlap of its radius). A box or a cylinder deeper than its skin comes out by one skin in a step, as before. `req_phys_022_a_round_character_in_the_ground_is_out_of_it_after_one_step` and `req_phys_022_a_character_that_starts_in_the_ground_comes_out_and_stands_still`.

**Cost.** The time of one step of the physics with 1,024 characters (capsules of 1.8 m, 2 m apart) that stand, or walk at 1.4 m/s, on a level ground of 100 × 100 m: one box, a mesh of squares of 1 m, and a mesh of squares of 10 cm (two million triangles). Each number is the median of 40 steps, taken five times in a run; the table has the least and the most of them. The three forms were run one after the other on an Intel Core i7-9700K under Linux, in the development build of the tests, while other programs used the computer: the same form gave times up to a third apart from one run to the next, so small differences say nothing. `crates/vibe-physics/tests/character_ground_cost.rs` prints the numbers.

| Scene | Before the first part | The first part as merged (two runs) | With this part (two runs) |
|---|---|---|---|
| One box, standing | 5.9 to 6.1 ms | 7.3 to 7.4 ms | 5.3 to 7.2 ms |
| One box, walking | 9.5 to 9.8 ms | 11.0 to 11.3 ms | 8.1 to 10.9 ms |
| Squares of 1 m, standing | 20.7 to 21.2 ms | 30.1 to 30.4 ms | 18.9 to 24.0 ms |
| Squares of 1 m, walking | 26.2 to 28.7 ms | 29.1 to 38.8 ms | 23.4 to 28.1 ms |
| Squares of 10 cm, standing | 218 to 220 ms | 275 to 397 ms | 196 to 244 ms |
| Squares of 10 cm, walking | 338 to 350 ms | 405 to 513 ms | 336 to 488 ms |

The first part made a step with standing characters on a mesh about a half longer (30 ms against 21 ms on the squares of 1 m). With this part the times are those from before the first part, as far as this computer can tell them apart. A character on the squares of 10 cm costs about 0.2 ms in a step in all three forms, also before the first part, so that cost does not come from the measure; where it comes from was not looked into.

**Not measured.** A walking character at 200 m and higher; any height over 200 m; the pairs of case 2; the cost with other shapes than the capsule on a mesh; the shape casts that a game asks of `PhysicsWorld`; a second platform.
