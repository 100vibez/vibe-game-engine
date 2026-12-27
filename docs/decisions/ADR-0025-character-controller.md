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
- The sweeps of the library that move a character along walls and up steps are as rough as before (#1401). The shape casts that a game asks of `PhysicsWorld` were not measured: they cast with a target distance of zero, which takes another branch of the library than the casts of the table. The fourth part of this amendment, below, repairs both.

## Amendment of 26 December 2026, second part: where the search ends and which parts are measured

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 4 of [REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md) (#1405). The independent review of the first part found two faults in the measure, after it was merged.

**What was wrong.**

1. *The search did not end where the numbers are large.* It ended when a round moved the shape by less than 1 µm. The distance is taken from points in the coordinates of the world, and `f32` numbers are 3.8 µm apart from 32 m, 7.6 µm from 64 m and 15 µm from 128 m. Where no number lies within 1 µm of the distance that is looked for, the eight rounds passed, the measure gave nothing, and the rough answer of the sweep was used without a word: the fault of #1307 again. With three grounds added to the test (4 shapes × 147 places each): a capsule on a box with its top at 200 m moved at 8 places, by up to 0.50 mm; a ball on a mesh at 200 m at 18, by up to 0.20 mm; on a box of 400 m around the origin, whose top is 200 m from its own centre, a capsule at 23 and a ball at 4, by up to 0.23 mm. In 2D a box on a floor at 200 m moved at 9 of 120 places, by up to 13 mm.
2. *Every triangle near the feet was measured.* On a mesh that made a step with standing characters about a half longer (the table below).

**Decision.**

1. *The search ends by the spacing of the numbers where that is wider than 1 µm:* when less is left of the distance than 2.4 × 10⁻⁷ (twice the spacing of `f32`) of the largest coordinate of the two closest points, in the world and in the frame of the part. That is 5 µm at 20 m and 48 µm at 200 m; within 4 m of the origin of the world and of the collider it is the 1 µm of the first part. The last round is still applied, so the answer is as exact as the numbers are, not as wide as this end. What is compared is the rest of the distance and not the length of the last move: on a steep part the move is many times the rest (14 times on a face of 86°), and by the move the search did not end there away from the origin. Without this rule the three tests at 200 m fail as in the list above; with it they pass.
2. *Parts that cannot be the ground are not measured.* The parts of a collider are taken in the order in which the shape can reach them at the earliest, and the first part that it cannot reach before the ground that is found already ends the work. "At the earliest" comes from the boxes around the shape and around the part alone: the boxes are no further apart than the two, and a move down by a length brings two shapes nearer by no more than that length. Three things belong to the rule:
   - It holds only for a shape that is not in the skin of the part yet. A part whose box is nearer to the shape than the two may come is always measured, before all others: the shape can be in its skin already, its place is then somewhere up, and the boxes say nothing about how far. Without this point a capsule that is 7 cm in level ground beside a kerb came up by 21 mm too little (found by the independent review of this part), and a shape in the skin of a steep triangle by 4 mm.
   - A part that could win by less than the rounding of the measure (the end of point 1) is left out too. So of many level triangles under a flat bottom one is measured and not each. The answer can differ from a measure of every part by that rounding, and by no more.
   - Nothing is concluded from the closest points of one part about that part before its search has ended. A first form gave a search up as soon as its closest points showed that the part would lose. The closest points of the library are too rough for that over a part with far corners: for a cylinder over a triangle of 80 m they were 2 mm off in a distance of 22 mm, and the answer then differed from a measure of every part by 0.66 mm. Every part that is measured has its whole search.
3. *A ball is measured by its centre and its radius,* as a capsule is by its segment. The numbers are the same. The box around a centre or a segment says which triangle is reached first; the box around a whole ball made every triangle under the ball tie, and each was measured.

Five tests beside the measure (`crates/vibe-physics/src/character/exact/tests.rs` and the files under `exact/tests/`):

- `req_phys_022_the_parts_of_a_mesh_that_are_left_out_cannot_be_the_ground` compares the answer with a measure of every triangle, on a mesh with steep, large, thin and upright triangles, at the origin, moved and turned, and 200 m up, for a capsule, a ball, a box and a cylinder at 338 places each. The two agree within twice the rounding of the measure: 2 µm near the origin, 0.1 mm at 200 m.
- `req_phys_022_a_capsule_in_the_ground_beside_a_kerb_comes_out_by_the_kerb` is the case of the review: a capsule 3, 5, 7 and 10 cm in level ground, and a triangle beside it whose top edge is 0.21 m from the axis and 0.10 m over the ground. The kerb decides how far it comes up (0.1115 m from 7 cm deep, where the level ground alone asks for 0.09 m).
- `req_phys_022_coplanar_triangles_under_a_flat_bottom_give_the_answer_of_every_part`: the four shapes over level triangles of 25 cm, at the origin and 200 m up, in the ground, in the skin, at rest and over it.
- `req_phys_022_the_measure_answers_within_a_few_spacings_at_any_height` asks the measure through the queries of a world, where the gap is known: each shape over a box, over a box of 400 m and over a mesh, with the top at 0, 200 and 1,000 m, in its skin, at rest, a little over it and in a fall. The answer is off by less than 1.2 × 10⁻⁷ of the height, and of 1 m at the origin; four times that is allowed. The tests with a whole character at 200 m see the end of the search only where the sweep happens to be wrong; this one sees it for every shape.
- `req_phys_022_on_a_dense_mesh_few_of_the_near_triangles_are_searched` counts the searches of closest points (Cost, below).

**Considered and not taken: to measure in the frame of the character.** It takes the height in the world out of the numbers, and the box at 200 m then stands still without the end by the spacing. It does not help where the top of a ground is far from the centre of its own collider (the box of 400 m, the mesh at 200 m): those two tests failed with it alone. So the end by the spacing is needed in either case, and it is enough alone. The measure stays in the coordinates of the world (since the third part, below, triangles and boxes are measured against the place of the character). With it, the 32 places that were compared on the path of `req_phys_020_a_character_slides_along_a_wall_with_the_part_along_it` are the same in every digit as with the first part.

**Found on the way, not repaired here.** The measure in the frame of the character changed the place of a walking character in its last bits, and that test then failed: in one step the move of the library along a wall gave the whole move that was asked, 5 cm of it into the wall, and the character stayed there. That step began 0.12 mm inside the skin at the wall. The measure of the ground has no part in that move; that it cannot happen with the measure in the coordinates of the world was not shown, only that the test passes. It is recorded in #1401, which is about the sweeps along walls.

**How far from the origin of the world.** The place of a character is itself an `f32`: it can stand only every 15 µm at 200 m and every 61 µm at 1 km. From about 1 km the spacing reaches the band of 0.1 mm inside which a character is not moved, and no measure can then keep criterion 4. On level ground only the height counts. On a slope the distance from the origin along the ground counts as much: the closest point on a tilted face is rounded in X and Z too, and that enters the distance by the sine of the slope. So the criterion can hold within about 1 km of the origin of the world, and on level ground up to a height of about 1 km at any distance. The tests with a whole character go up to a height of 200 m and the test of the measure alone to 1 km; none stands far out on a slope. (In an `f32` model of the independent review, not the engine, a capsule on a face of 40° stood still 1 km out along X and changed its height from step to step 4 km out.)

**When the answer of the sweep stays for a collider.** Four cases (since the third part, below, only the first two: where the measure says that there is no ground, there is none):

1. The library gives no closest points: the two shapes intersect (a box or a cylinder that is deeper in the ground than its skin), or it does not support the pair (a ground of heights or of voxels of the library; the engine's own `Collider` has neither).
2. The search does not end in its eight rounds. No ground of the tests with a whole character does this any more. It happens where the closest points of the library are rougher than the end allows: over a part with far corners that is not level (below), and perhaps for pairs with a round side that were not measured, as a ground that is a cylinder on its side or a cone.
3. The part is beside the shape: less than 5 % of a move down comes off the distance to it.
4. By the exact measure the ground is further down than the reach, though the sweep found it inside.

The rule for "beside" of the measure (case 3) and the older one of the sweep (a contact higher than the centre of the round bottom) do not agree in a window of 0.24 mm of place at the edge of a ledge. There the answer of the sweep stayed between two colliders, and inside one mesh the lower triangle counted. Since the third part, below, the measure decides there too.

**Which collider is the ground.** The one that the shape reaches first by the measure, and of two that it reaches at the same distance the one that was measured first: among colliders in the order in which the queries give them, among the parts of one collider the part whose box is nearest (parts that are nearer to each other than the rounding of the measure count as the same distance). It is the same in every step while the character stands.

**The fallback says nothing.** When the measure gives nothing for a collider, nothing is logged or counted; the four cases above were the whole list, and since the third part, below, the first two and a round shape that is deeper than about its radius are. A line in the log would come in every step for every character beside a wall (case 3), so it would tell nothing; a count for a game to read would be new public API and is not added here.

**A character that is in the ground.** Before the first part, a character in the ground came out by one skin in a step. A capsule or a ball now comes out in one step, because its overlap is measured (down to an overlap of about its radius; deeper, by one skin in a step), also on a mesh with parts of different slopes (the test with the kerb, above). A box or a cylinder deeper than its skin comes out by one skin in a step, as before. `req_phys_022_a_round_character_in_the_ground_is_out_of_it_after_one_step` starts 50 mm deep, more than two skins, and reads the place after the first step; `req_phys_022_a_character_that_starts_in_the_ground_comes_out_and_stands_still` reads it after it settled.

**A part with far corners that is not level (#1418), measured in the review of this part and repaired in the third part, below.** Over one triangle that is turned by 0.6°, 10° or 30°, the closest points of the library are rough when its corners are far: the answer of the measure is off by up to 0.13 mm for a cylinder on a triangle of 20 m, by 2.5 to 2.7 mm for a box and a cylinder on one of 80 m, and for a capsule on one of 400 m the search does not end at up to 84 of 200 places. A whole character then moves from step to step at some places: a cylinder by 1 mm on a triangle of 20 m, a capsule by 20 mm on one of 400 m. On a level triangle of any size tried every shape is exact, and on triangles of 4 m no character moved. The tables are in #1418.

**Cost.** *Counted.* `req_phys_022_on_a_dense_mesh_few_of_the_near_triangles_are_searched` counts the searches of closest points that the ground of one shape asks for on a mesh of squares of 10 cm, as the mean of 25 places, beside the searches that a measure of every near triangle asks for there, as the first part did it:

| Shape | Level, at rest | Level, 0.3 m over its rest | Slope of 20°, at rest | Slope of 20°, 0.3 m over its rest |
|---|---|---|---|---|
| Capsule | 3.5 of 414 | 3.7 of 465 | 62 of 864 | 200 of 955 |
| Ball | 3.4 of 672 | 3.7 of 747 | 73 of 1,115 | 237 of 1,232 |
| Box | 3.5 of 231 | 4.0 of 232 | 54 of 654 | 143 of 738 |
| Cylinder | 25 of 243 | 29 of 259 | 59 of 683 | 140 of 767 |

The load of a computer does not change these numbers. The test fails when a shape at rest asks for more than an eighth, or a shape in a fall for more than a third, of the searches of every near triangle. On a slope the boxes say less than on level ground: at rest a tenth of the searches is left, in a fall a fifth.

*Timed.* One step of the physics with 1,024 characters, 2 m apart, that stand, or walk at 1.4 m/s, on a ground of 100 × 100 m: one box, a level mesh of squares of 1 m, one of squares of 10 cm (two million triangles), and a slope of 20° of squares of 10 cm; capsules of 1.8 m, and boxes as high and as wide. Each number is the median of 40 steps, taken five times; the table has the least and the most. `crates/vibe-physics/tests/character_ground_cost.rs` prints them. It was run once with the first part as merged and once with this part, one after the other, on an Intel Core i7-9700K under Linux, in the test profile of the workspace, which is optimised. Other programs used the computer: its load average was 0.6 to 2.2 during the run of this part, and 2.2 to 7.2 during the other.

| Scene | The first part as merged | With this part |
|---|---|---|
| One box, capsules standing | 7.9 to 8.1 ms | 5.4 ms |
| One box, capsules walking | 11.2 to 11.9 ms | 8.0 to 9.1 ms |
| One box, boxes standing | 6.7 to 7.1 ms | 5.1 to 6.9 ms |
| One box, boxes walking | 6.6 to 7.3 ms | 6.6 to 9.0 ms |
| Squares of 1 m, capsules standing | 22.0 to 22.2 ms | 18.3 to 18.7 ms |
| Squares of 1 m, capsules walking | 26.8 to 29.1 ms | 22.1 to 24.6 ms |
| Squares of 1 m, boxes standing | 20.2 to 20.3 ms | 15.1 to 20.5 ms |
| Squares of 1 m, boxes walking | 24.2 to 32.6 ms | 23.4 to 31.8 ms |
| Squares of 10 cm, capsules standing | 274 to 275 ms | 175 to 185 ms |
| Squares of 10 cm, capsules walking | 364 to 444 ms | 280 to 345 ms |
| Squares of 10 cm, boxes standing | 331 to 365 ms | 195 to 232 ms |
| Squares of 10 cm, boxes walking | 289 to 387 ms | 344 to 554 ms |
| Slope of squares of 10 cm, capsules standing | 356 to 484 ms | 381 to 385 ms |
| Slope of squares of 10 cm, capsules walking | 731 to 934 ms | 657 to 698 ms |
| Slope of squares of 10 cm, boxes standing | 315 to 317 ms | 136 ms |
| Slope of squares of 10 cm, boxes walking | 526 to 592 ms | 295 to 401 ms |

What the times bear. The rows of one box run the same code in both forms and differ by a third for the capsules (5.4 against 7.9 ms): that is the computer, and a difference of that size says nothing in any row. Larger than that: standing boxes on the slope take less than half (136 against 316 ms), standing boxes on the level squares of 10 cm about two thirds (195 to 232 against 331 to 365 ms), and standing capsules there two thirds (175 to 185 against 274 ms). Nothing can be said from them for walking boxes on level ground, nor for standing capsules on the slope (381 to 385 against 356 to 484 ms), though their searches fall from 864 to 62: most of the time of a step on the squares of 10 cm is not in the measure. A character there costs about 0.2 ms in a step in every form, also before the first part, when there was no measure; the sweeps of the library go over the same triangles before the measure does. That was not looked into here.

Over all runs of both parts (four sessions, with earlier forms of this part among them), a step with standing capsules on the level squares of 10 cm took 162 to 220 ms before the first part, 274 to 397 ms with the first part as merged, and 175 to 269 ms with a form of this part.

**Not measured.** A walking character at 200 m and higher; a whole character higher than 200 m, or far out on a slope; a ground with a round side (a cylinder on its side, a cone); stairs on a dense mesh, where the ground is looked for up to four times in a step; the shape casts that a game asks of `PhysicsWorld`; a second platform.

## Amendment of 26 December 2026, third part: triangles and boxes with far corners

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 4 of [REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md) and criterion 5 of [REQ-PHYS-033](../requirements/physics/REQ-PHYS-033.md) (#1418).

**The fault.** The search of the library for closest points works with the numbers of the corners, and ends by a tolerance that grows with them. Over a triangle with corners tens of metres away that is not level, the answer is off by millimetres or does not come. Boxes have the same fault when they are tilted, which #1418 did not say: over a box of 80 m at 0.6° a box was off by up to 3.2 mm, and over one of 400 m at 30° a capsule had no answer at 161 of 200 places.

**Choices looked at.**

1. *Cut large shapes into small ones when a collider is made.* It costs memory for every large collider, and gives a floor inner edges on which sweeps can catch.
2. *Give the library another tolerance.* It is fixed in the library.
3. *Do not ask the library where a plane answers, and ask it over a small piece otherwise.* It needs code of its own, and only for triangles and boxes.

**Decision.** Option 3, in `exact/faces.rs`, in 3D (points 1 and 2). Points 3 and 4 are in the code that 2D shares.

1. *The plane.* No point of a triangle is nearer to a shape than its plane. So where the lowest point of the shape against the plane comes down inside the triangle, the distance to the plane is the answer. It is computed in `f64` with the corners taken against the place of the character. A box is measured by its sides that look up.
2. *A piece.* Where the shape gets onto an edge, and a corner is further away than 8 times the size of what the shape can touch, the library searches as before, over the piece of the triangle that the shape can touch on its way down. A nearer triangle or box is searched whole.
3. *The measure says whether there is a ground, not only how far it is.* Until now the sweep of the library had to find a ground first, and its answer stayed where the measure found none. Tests with whole characters showed three faults of that:
   - At single places the sweep finds nothing over a large leaning triangle. A character that stood there lost its ground and began to fall.
   - It finds the side of a deck that the character passes by less than its tolerance, and a rim whose contact is steeper than the 5 % of case 3. The character was reported as standing on the deck and went down beside it by up to 0.29 m in one step; a box was lifted by 11 mm onto a deck that it had left.
   - The point of contact that it gives is wrong by much over a large triangle. That point decided whether a thinner shape was used, which rests 6 mm lower on a slope of 30°, so a character went up and down by 6 mm.

   Now every collider near the character is measured, whether the sweep found it or not, and always with the shape itself. The sweep counts only for a collider that cannot be measured (cases 1 and 2, and point 5), and not when its contact is as steep as a wall. Support ends where the contact with a rim is steeper than 5 %, which for the test capsule is 0.4 mm before it and its skin have left the deck. That holds for a capsule or a ball whose skin is under 11 % of its radius; for a smaller one the contact is beside its round bottom earlier (at 5.9 % for a radius of 0.15 m).
4. *Beside* is told from the shape as it is turned. A capsule that lies on its side was taken for one that stands, the floor counted as beside it, and it lay 2 cm in the floor. The test of REQ-PHYS-034 with a turned capsule now checks the height.
5. *Deep in the ground.* The ground that a round shape is in is over the middle of its round bottom when the shape is deeper than about its radius, as the edge of a step is that is too high to climb. The edge is outside the shape, in its skin at the most; the ground is nearer to its axis than its side. A place there is not "beside": it counts as not measured, and the sweep takes the shape up by a skin in a step, as before this part. The same holds for a shape whose middle is inside a large box, which touches none of the sides that are measured. An earlier form of this part said "no ground" in both cases, and a character that started there hung in the floor for good, or fell through a mesh. To ask "beside" at the place where the shape would come to rest was tried and not taken: a character then climbs a step of 0.32 m with a limit of 0.30 m.

**What was measured**, on an Apple M5. The measure alone, at 200 places for each of 4 shapes, on triangles and boxes of 4, 20, 80 and 400 m, level and at 0.6°, 10° and 30°: every place has an answer, off by at most 0.2 µm from the distance to the plane of the ground, which the test computes in `f32`; an independent model in more digits puts the plane alone at 0.03 µm. At the side of a large triangle a capsule, a ball and a box get the answer that they get at the side of one of 3 m, within 1 µm. A whole character, at 40 places for each shape on triangles and boxes of 20, 80 and 400 m at the three tilts, does not move. Before, the largest moves were 66 mm (a capsule on a triangle of 400 m at 30°) and 18 mm (a cylinder on a box of 400 m at 0.6°).

**Cost.** The plane answers without a search, so fewer searches are left. At rest on level squares of 10 cm a capsule asks for 1.5 and not 3.5, a ball for 1.4 and not 3.4; on the slope of 20° a capsule for 60 and not 62. On a slope of 20° made of squares of 5 m, where nearly every contact is inside a triangle, a capsule asks for 14 searches at rest, a ball for 15, a cylinder for 9 and a box for 5.

The time of a step with 1,024 characters, measured with `crates/vibe-physics/tests/character_ground_cost.rs` as the smallest and the largest of five steps (Apple M5; other programs ran on the computer, with a load of 3 to 10):

| Ground and characters | Before the third part | With it |
|---|---|---|
| One box, capsules standing / walking | 3.2 to 3.7 / 4.9 to 5.7 ms | 3.2 to 6.2 / 4.5 to 4.8 ms |
| One box, boxes standing / walking | 2.8 to 3.3 / 3.5 to 4.2 ms | 2.5 to 2.7 / 3.4 to 3.7 ms |
| Squares of 1 m, capsules standing / walking | 11 to 14 / 13 to 14 ms | 11 / 12 ms |
| Squares of 1 m, boxes standing / walking | 7.6 to 11 / 13 to 16 ms | 8.1 to 8.4 / 12 to 16 ms |
| Squares of 10 cm, capsules standing / walking | 101 to 103 / 164 to 188 ms | 100 / 159 to 178 ms |
| Squares of 10 cm, boxes standing / walking | 89 to 105 / 163 to 255 ms | 89 to 99 / 149 to 234 ms |
| Slope of squares of 10 cm, capsules standing / walking | 172 to 185 / 377 to 381 ms | 170 to 185 / 391 to 420 ms |
| Slope of squares of 10 cm, boxes standing / walking | 72 to 79 / 156 to 166 ms | 75 to 79 / 160 to 216 ms |
| Slope of squares of 5 m, capsules standing / walking | 7.4 to 7.5 / 19 to 20 ms | 7.0 to 7.1 / 19 to 23 ms |
| Slope of squares of 5 m, boxes standing / walking | 6.0 to 6.4 / 16 to 17 ms | 5.6 to 5.8 / 15 ms |

No row is much slower or faster. Walking capsules on the slope of squares of 10 cm took 3 to 11 % more.

**What stays.** At the edge of a triangle the closest points of the library are rough for a cylinder also when the triangle is small: between a triangle of 20 m and one of 3 m the answers differ by up to 18 µm on slopes of up to 30° and by 0.18 mm on a face of 80°, there by 0.3 m between one of 80 m and one of 3 m, and at some places only one of the two gives an answer (#1463). A convex hull, a cylinder or a cone as a large ground is searched whole, as before. In 2D there are no triangles and boxes are searched whole; its tests have no large ground that is tilted. Walking over edges was not measured. A capsule that starts half a metre deep in a mesh is not brought out, as before this part (#1467; the last part of this amendment does it). A character that walks at 5 mm/s does not climb a step, also as before; at 10 mm/s and faster it does (#1468).

## Amendment of 26 December 2026, fourth part: casts against large colliders and from far away

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 7 of [REQ-PHYS-018](../requirements/physics/REQ-PHYS-018.md) and criterion 9 of [REQ-PHYS-020](../requirements/physics/REQ-PHYS-020.md) (#1401).

**The fault.** The first part of this amendment left the casts of the library as they were. They move a character along walls and up steps, and answer `PhysicsWorld::shape_cast`. The search of a cast multiplies the corners of both shapes and the length of the way with each other in `f32`. So the error grows with the size of the collider and with the length of the cast. At a wall of 100 m, up to 4 of 10,000 casts of 5 cm straight into it found no wall; of moves that lean on the wall by a millimetre, about a fifth.

**Choices looked at.**

1. *State a largest size of a collider.* A floor of one box of 100 m is what most scenes start with.
2. *Cut large colliders into small ones when they are made.* Rejected in the third part, for the memory and the inner edges.
3. *The build of the library in `f64`.* A second copy of it beside the first, with shapes of its own.
4. *Give the library the piece of the collider that is near the way of the cast*, and search twice. This was built first. It repairs boxes and triangles only. By a model of the search that a review made, it still misses a wall that a character leans on, and stops a shape too early at the seam of two triangles. A hull, a cylinder, a capsule and a cone have no pieces and stay off by millimetres to centimetres (#1489).
5. *Search in `f64`, on the shapes of the library.*

**Decision.** Option 5, in `cast.rs`, for 3D and 2D.

1. *One place.* The queries of the library take a dispatcher, which is asked for each pair of shapes. The engine passes its own (`cast::DISPATCHER`), so the casts of the library's character controller, those of the engine's system and those of a game all go through it, also for each triangle of a mesh. Everything but a cast goes on to the dispatcher of the library.
2. *One search for all convex shapes.* It is the method that the library uses too, a ray cast against the difference of the two shapes (van den Bergen, 2004). The shapes still give their furthest point along a direction in `f32`. A corner is exact so, and a point on the round side of a cylinder of 50 m is good to some micrometres. All that is computed with these points is in `f64`.
3. *Flat sides first.* A box, a triangle and a segment lie behind the plane of each of their sides. So the shape first goes to where its lowest point is at the plane. When that point is over the side, they touch there, and there is no search. When it is not, the search begins from there, so that the triangle beside the one that is hit cannot stop the shape before their plane.
4. *Radii apart.* A ball is searched as a point and a capsule as a segment.
5. *A ball onto a ball is searched too.* The library has a formula for this pair, which takes 0.01 µs. In `f32` it holds for short casts and for very large balls only: two balls of 0.8 m, one cast from 400 m, are off by up to 159 mm, and some miss. The other formula of the library, for a half-space, is used as before: a half-space is not a shape that is searched.
6. *Along a side.* A way that comes nearer to a side by less than 0.5 µm for each metre goes along it. After a slide the way of a character is parallel to the side only as far as `f32` goes; without this rule a character stopped at the seam of two level boxes.
7. *What the library still does.* A shape that is so deep in a collider that the two overlap without their radii, a mesh that is cast, and a search that does not end in 100 steps. In 504,000 casts of random hulls, triangles, plates, cylinders and cones of 0.4 m to 1 km no search was left without an end, and none missed; the largest distance from the surface at the stop was 0.3 mm, on cones of 1 km (`crates/vibe-physics/src/cast/tests/random.rs`; 42,000 of them run by default). This is no independent check. The distance at the stop comes from the same code as the search, and a cast that keeps no distance and stops with the shapes touching or overlapping is not counted. The independent checks are the closed forms in `cast/tests/truth.rs`.

**What was measured**, on an Apple M5, for a ball, a capsule, a box and a cylinder, casts of 1 to 400 m, straight, at a slant and turned, and casts of 7 cm at the skin of a character. The largest error:

| Collider | Library alone | Now |
|---|---|---|
| Box, 4 / 100 / 1000 m | 1.1 / 23 / 249 mm, 1 miss | 0.02 mm |
| Mesh of two triangles, 4 / 100 / 1000 m | 4.4 / 22 / 249 mm | 0.04 mm |
| Capsule, 10 / 100 m | 1.4 / 12 mm | 0.02 mm |
| Cylinder, 10 / 100 m, its side | 1.8 / 18 mm, 1 miss | 0.05 mm |
| Cylinder, 10 / 100 m, its top | 0.9 / 6.4 mm | 0.03 mm |
| Convex hull, 10 / 100 m, its top | 0.9 / 11 mm | 0.02 mm |
| Cone, 10 / 50 m, a ball onto its side | 2.7 / 133 mm | 0.02 mm |
| Ball, 2 to 100 m | 19 mm, a ball from 400 m | 0.02 mm |
| Ball, 0.8 m, a ball of 0.8 m from 10 / 100 / 400 m | 0.12 / 9.3 / 159 mm, misses at 400 m | 0.02 mm |

These are ways of up to 45° from the normal; on boxes and meshes the angle does not matter. Of the errors, 0.015 mm is the rounding of a distance of 400 m.

*Ways that nearly go along a surface.* The search stops within a tolerance of a surface: 0.001 mm, and on a cylinder or a cone four steps of `f32` at its size more. Along the way that is the tolerance over the sine of the angle between the way and the surface. The largest found over 120 casts each of the four shapes, 80° to 89.9° from the normal, across the surface, and along the way at 1° and 0.1° to it:

| Collider | Across, early | Across, late | Along the way, early, 1° / 0.1° |
|---|---|---|---|
| Ball and capsule, 2 m to 1 km | 0.002 mm | 0.001 mm | 0.08 / 0.9 mm |
| Cylinder, 100 m, its side | 0.026 mm | 0.003 mm | 1.5 / 13 mm |
| Cylinder, 1 km, its side | 0.27 mm | 0.03 mm | 13 / 134 mm |
| Cylinder, 100 m, its top | 0.022 mm | 0.001 mm | 1.1 / 11 mm |
| Cylinder, 1 km, its top | 0.13 mm | 0.001 mm | 2.5 / 78 mm |
| Convex hull, 100 m, its top | 0.001 mm | 0.004 mm | 0.06 / 0.6 mm |

A cast that ends early costs a character nothing: it goes on along the surface. What ends late is the rounding of the points of the collider. The normal of a hit with 2 cm to keep is within 1° on colliders of up to 10 m, 1.6° on the side of a cylinder of 100 m and 4.3° on one of 1 km.

*Inside the skin.* A shape that starts nearer to a mesh than it is to keep meets the next triangle at the round edge of that distance, and the normal leans by the root of twice the depth over the distance: 1.9° for 0.01 mm of 2 cm, 5.8° for 0.1 mm. That is the geometry of a triangle with a distance to keep, and the search of the library had it too. At the seams of meshes, up to 75° from the normal, the error is at most 0.004 mm. No move of 5 cm to 5 m that goes 1 mm to 7 cm into a wall of 6 to 100 m, or down by 0.5 mm to 2 cm over a floor of 1 km, misses or goes too far.

**Cost of a cast** that hits, on an Apple M5 on 26 December 2026, with nothing being built and a load of 2.3 to 2.5 from other programs, one of which kept a core busy. The colliders are 0.8 to 100 m large, boxes and meshes 4 m to 1 km. The shapes are a ball, a capsule, a box and a cylinder. Each program timed 112 cases, the library and the search in one process.

In a release build:

| Collider | Library alone | Now | Times as long: a ball, a capsule | Times as long: a box, a cylinder |
|---|---|---|---|---|
| Box | 0.32 to 0.74 µs | 0.07 to 0.17 µs | 0.16 to 0.21 | 0.31 to 0.45 |
| Mesh of two triangles | 0.46 to 1.43 µs | 0.15 to 0.55 µs | 0.20 to 0.32 | 0.42 to 0.69 |
| Cylinder or convex hull, its flat top | 0.32 to 0.93 µs | 0.27 to 0.64 µs | 0.38 to 0.54 | 1.05 to 1.31 |
| Capsule, its round side | 1.17 to 1.39 µs | 0.21 to 0.91 µs | 0.17 to 0.22 | 0.23 to 0.71 |
| Cylinder, its round side | 1.03 to 1.50 µs | 0.76 to 1.76 µs | 0.65 to 1.16 | 1.16 to 1.34 |
| Ball, a ball onto it | 0.01 to 0.03 µs | 0.11 to 0.29 µs | 9 to 10 | - |
| Ball, another shape onto it | 1.49 to 2.22 µs | 0.20 to 0.49 µs | 0.09 to 0.16 | 0.10 to 0.28 |

In a test build (`cargo test`, `cargo run`), which compiles the engine with `opt-level` 1 and the library with 2:

| Collider | Library alone | Now | Times as long: a ball, a capsule | Times as long: a box, a cylinder |
|---|---|---|---|---|
| Box | 0.33 to 0.82 µs | 0.12 to 0.23 µs | 0.24 to 0.28 | 0.46 to 0.58 |
| Mesh of two triangles | 0.47 to 1.60 µs | 0.28 to 1.06 µs | 0.36 to 0.52 | 0.65 to 1.29 |
| Cylinder or convex hull, its flat top | 0.33 to 1.08 µs | 0.48 to 1.14 µs | 0.55 to 0.94 | 1.73 to 2.24 |
| Capsule, its round side | 1.23 to 1.59 µs | 0.38 to 1.72 µs | 0.30 to 0.33 | 0.39 to 1.26 |
| Cylinder, its round side | 1.08 to 1.70 µs | 1.58 to 3.33 µs | 1.11 to 2.30 | 2.15 to 2.61 |
| Ball, a ball onto it | 0.01 µs | 0.23 to 0.25 µs | 23 to 24 | - |
| Ball, another shape onto it | 1.62 to 2.51 µs | 0.33 to 0.83 µs | 0.14 to 0.23 | 0.16 to 0.44 |

The ball onto a ball is dearer since the library has a formula for it, which is not exact enough on large balls. It stays with the search.

**Cost of a step** with 100 characters in ms, library alone / now, the median of 200 steps, both in one process in turn, on an Apple M5 on which other programs were being built:

| Ground | Capsules standing | Capsules walking | Boxes standing | Boxes walking |
|---|---|---|---|---|
| One box of 100 m | 0.35 / 0.30 | 0.54 / 0.35 | 0.34 / 0.32 | 0.43 / 0.32 |
| Boxes of 4 m | 0.39 / 0.34 | 0.79 / 0.50 | 0.35 / 0.33 | 0.70 / 0.59 |
| Hulls of 4 m | 0.48 / 0.45 | 0.95 / 0.74 | 0.55 / 0.57 | 0.87 / 0.79 |
| Cylinders of 4 m | 1.22 / 0.97 | 1.94 / 1.34 | 1.18 / 1.15 | 2.18 / 1.76 |
| A mesh of squares of 1 m | 1.28 / 0.73 | 1.22 / 1.07 | 0.87 / 0.86 | 1.38 / 1.24 |
| A mesh of squares of 10 cm | 9.83 / 8.02 | 19.64 / 15.10 | 9.34 / 9.21 | 25.03 / 20.05 |
| A slope of 20 degrees of squares of 10 cm | 19.27 / 12.58 | 42.60 / 22.22 | 7.74 / 7.48 | 17.96 / 16.88 |
| A slope of 20 degrees of squares of 5 m | 0.71 / 0.62 | 1.92 / 1.10 | 0.56 / 0.53 | 1.65 / 1.25 |
| Walls of 100 m, boxes | 0.80 / 0.67 | 1.56 / 0.79 | 0.71 / 0.65 | 1.12 / 0.77 |
| Walls of 100 m, two triangles each | 1.55 / 1.07 | 2.36 / 1.69 | 1.17 / 1.15 | 1.72 / 1.47 |

The rows are those of `crates/vibe-physics/tests/character_ground_cost.rs` with fewer characters, and grounds of boxes, hulls and cylinders and rows of walls that are not in it. At the walls the characters walk along and lean on them a little. The grounds have no round side of a collider and no ball, the colliders on which a cast is dearest. The steps were timed before a last change that only ends a search that cannot go on. No row is dearer by more than 4 %, which is within what one row differs between two runs.

**What stays.** A shape that starts deep in a large collider has the rough answer of the library: a cylinder 20 cm in the top of a cylinder of 100 m, that moves up and out, is given a hit where there is none in 13 of 500 casts (#1497). On boxes and hulls of up to 100 m that was not seen. Far from the origin of the world the place of a collider is itself rounded. Rays and the closest points of the library are not touched (#1463). Shapes that turn while they move (the nonlinear casts of the library) go to the library; the engine makes none.

## Amendment of 26 December 2026, fifth part: out of a mesh from any depth

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

**Serves** criterion 4 of [REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md) (#1467).

**The fault.** A capsule of 1.8 m that started 0.5 m deep in a mesh of triangles stayed there, and from 1.4 m it fell through. A ball of 0.4 m fell through from 0.5 m. A mesh has no inside, so the measure had nothing to say: a triangle that crosses the segment of a capsule has no closest point, and one over the centre of a ball counts as no ground. The library made it worse. It pushes a character at rest out of what it is in, by the shortest way, and that is down when the character is deep.

**Choices looked at.**

1. *A ray down from the head.* It costs a ray for each character in each step, and takes the floor of the storey above for the ground when the head is in a ceiling.
2. *Give each mesh an inside*, as the library can by the normals of its edges. It holds for closed meshes, and the ground of a scene is often open.
3. *Ask the triangles near the character, which the measure lists already, where they cross its upright axis.*

**Decision.** Option 3, in `exact/sunk.rs`, in 3D.

1. A triangle that crosses the axis between the middle of the round bottom and the middle of the character is ground, whichever side it shows. Most of the character is over it.
2. Over the middle, the first triangle tells. When its front looks up, by the order of its corners, the character is in the ground under it. When its front looks down it is a ceiling, and the character stays.
3. The character comes out in one step, as a round shape does that is less deep than its radius. A ground that is too steep to stand on does not lift it.
4. When the library pushes a character at rest down, the same question is asked first, and the push is not taken when the character is in a mesh.

**What was measured.** On two triangles, on a closed mesh of 1 m and with 80 steps, a capsule comes out from 0.2 to 1.78 m, a ball from 0.3 to 0.78 m, a box and a cylinder from 0.2 to 1.78 m. The time of a step with 1,024 characters, by `character_ground_cost.rs` on an Apple M5 in turn with the code before, is the same within the spread of the runs: capsules standing on squares of 1 m take 7.1 to 7.4 ms and before 7.5 to 8.9 ms, on squares of 10 cm 78 to 94 ms and before 80 to 124 ms. The rows after boxes that stand on squares of 10 cm, the slopes among them, were not measured there. On the other machine, an Intel Core i7-9700K under Linux, the code before (909af2c1) and this change ran in turns, two rounds of five times each, and it is the same within the spread of the runs too: capsules standing on squares of 1 m take 12.2 ms and before 12.3 ms, on squares of 10 cm 140 ms and before 138 ms, as medians. In all twenty rows, the slopes among them, the medians differ by 3 % at most, except for capsules that walk on squares of 1 m: 16.4 ms and before 18.3 ms, where single runs go from 12 to 19 ms with both.

**What stays.** A character that is deeper than its height is not found and falls, as in a box from 1.5 m. A mesh that shows its back, as one that was mirrored, lets a character out only while its middle is over the ground. A ground of heights and compound shapes are not asked, and 2D has no triangles.
