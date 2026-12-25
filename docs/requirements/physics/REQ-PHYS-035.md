# REQ-PHYS-035: A step of the physics does not depend on where the ECS keeps an entity

| Field | Value |
|---|---|
| ID | REQ-PHYS-035 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #1347 |
| Crates | `vibe-physics`, `vibe-physics-2d` |

## Requirement

The same entities, with the same components of the physics and the same inputs, SHALL give the same step of the physics, whatever other components the entities have and in whatever order components were added to them.

## Rationale

The ECS keeps the entities that have the same components together, in a table. An entity that gets a component moves to another table, and a query then gives the entities in another order. This happens with every component, also with one that the physics never reads, and it can happen at a time that the game does not decide: the engine marks an entity whose assets are not loaded yet with `WaitingForAssets`, and takes the mark away when a loader thread has read the file.

The systems of the physics wrote to the library in the order of their queries. The library numbers bodies and colliders in the order of their creation. The numbers decide the order of the contacts of a pair, and with it the last digits of a step and which of two equal contacts counts as the hardest. So the same scene gave two different runs, depending on which file was read first.

It was found through a sound (issue #1347). A test of the impact sounds compares the hits of two runs of one scene bit for bit, and failed once in CI and passed in the next run of the same commit: the contact of a box that lands flat was at another corner. For characters the difference is not in the last digits: three characters that push one box left it 2.5 m apart in two runs, because the character that the query gives first pushes first.

Replays, the tests that compare two runs, and the sounds of impacts all rest on a step that repeats.

## Acceptance criteria

The criteria compare two runs in one program, on one computer: the game makes the same entities in the same order, gives them the same components of the physics, and runs the same steps. "The same" means equal bit for bit: the `ContactImpact` events with their step, entities, point, normal, impulse and speed, and the position and rotation of every body.

1. Two runs are the same when, before the first step, a component of which the physics knows nothing was added to some of the entities in one of them, to any of them and in any order. This holds in 3D and in 2D.
2. Two runs with several characters are the same when such a component was added to the characters in one of them, in any order. In a step the characters move in the order of `Entity`.
3. Two runs are the same when the game changes several bodies between two steps in another order: a `Velocity`, an `ExternalImpulse`, an `ExternalForce`, a `GravityScale`, or the `Transform`, each added or changed for every body of a pile at rest; or when it turns several entities on again in another order.
4. Two runs in which the game takes bodies away between two steps and then makes new ones are the same when a component of which the physics knows nothing was added before to the entities that go, in any order, whether the entities are despawned or lose their `RigidBodyType` and `Collider`. They are also the same when the entities lose these two components in another order. In a step the bodies and colliders are removed in the order of `Entity`.

## Verification

- Criterion 1: `req_phys_035_a_step_does_not_depend_on_where_the_ecs_keeps_an_entity` in `crates/vibe-physics/tests/storage_order.rs`, with two boxes that land flat on a floor and twelve ways to add the component, and `req_phys_035_a_step_does_not_depend_on_where_the_ecs_keeps_an_entity_in_2d` in `crates/vibe-physics-2d/src/tests/storage_order.rs`, with three boxes that land on each other. Both fail when bodies and colliders are created in the order of the query.
- Criterion 2: `req_phys_035_characters_do_not_depend_on_where_the_ecs_keeps_an_entity` in the first file: three characters walk into one box from three sides. It fails when the characters move in the order of the query.
- Criterion 3: `req_phys_035_changes_by_the_game_do_not_depend_on_where_the_ecs_keeps_an_entity` in the same file: the five kinds of change, each in the six orders of three boxes; and `req_phys_035_entities_turned_on_in_another_order_give_the_same_run`: three boxes turned off and then on in the six orders. These two tests are guards: they pass with the systems as they were too. For these kinds no order was found that changes a run.
- Criterion 4: `req_phys_035_removals_do_not_depend_on_where_the_ecs_keeps_an_entity` in the same file: two of four boxes go, and two new boxes land on each other. With the same commands and the entities kept elsewhere, the runs were the same before the change too: the ECS reports removed components in the order of the commands of the game, not in the order of its tables. With the two components removed in the other order, the test fails when the bodies are removed in the order of the report: the library gives a new body the number of the body that was removed last.
- Criterion 1, colliders that are solid from one side (2D): `req_phys_035_one_way_colliders_do_not_depend_on_where_the_ecs_keeps_an_entity` in the 2D file. A guard, like those of criterion 3.

**How it was found, as evidence and not as a test.** On an eight-core computer with twelve busy processes, `req_audio_014_the_hits_and_their_seeds_do_not_depend_on_the_frames` (`crates/vibe-engine/tests/impact_limits.rs`) failed in 53 of 1600 runs before the change, with the numbers of the failed CI run (the contact at z = 0.2 in one run and at z = −0.2 in the other), and in 0 of 1600 runs after it. Run alone it passed 60 times of 60 before the change, which is why CI saw it rarely. CI does not repeat this: a test that needs a loaded computer to fail is not a test.

## Notes

**How it is done.** Every system of the physics that writes to the library goes over its entities in the order of `Entity` (`crates/vibe-physics/src/order.rs`): the removal and the creation of bodies and colliders, the modifiers and collision groups, the one-way colliders of 2D, the changes of `Transform` and `Velocity`, forces and impulses, the characters, and the entities that are turned off and on. The order of `Entity` comes from the order in which the game made its entities, not from where they are kept or from the order of its commands. Three of these were shown to change a run: the creation, the characters, and the removal. The others have the same order so that the requirement holds by how the systems are written, and not only for the scenes that were tried.

**What it costs.** A system that goes over all its entities in every step (forces, impulses, characters, one-way colliders) collects them and puts them in order first. For 10,000 rows this took 101 µs, against 48 µs to go over them in the order of the query: 53 µs more in a step. A step of 10,000 bodies with a force each took 15 to 19 ms with the change and 16 to 20 ms without it, and a step of 1,000 characters 9.2 to 9.7 ms and 9.3 to 11.6 ms, on a computer that other work was using: the difference is below what these runs can show. The systems that read only what changed have an empty list in most steps.

**The other code of the crate.** Whether it writes to the library in the order of a query:

- `impacts.rs`: no. It sets the events of one collider when the collider is made or changed, inside the ordered creation, and reads the contacts after the step in the order of the library.
- `step_poses.rs`: no. It reads the poses of the bodies and writes the resource `StepPoses`, by entity.
- `wire.rs` and `components/model_shape.rs`: no. They make the edges and the shape of a collider from its component and touch no body.
- `one_way` (2D): `sync_one_way` did, for every one-way collider in every step. It has the order of `Entity` now. Its hooks run inside the step, in the order of the library.
- `character` (3D and 2D): `move_characters` did; see criterion 2. What a character does to the bodies that it pushes happens inside its turn.
- `activation.rs`: it went over the entities that were turned off or on in the order of the game's calls. It has the order of `Entity` now.
- Joints: the engine has none. The two sets of joints of the library stay empty.

**What is not promised here.**

- *Another kind of processor.* The library gives the same numbers between computers with the same kind of processor, and between kinds only with a feature that the engine leaves off ([REQ-INPUT-017](../input/REQ-INPUT-017.md), Notes; [ADR-0031](../../decisions/ADR-0031-recorded-input.md), "Processors of another kind"). This requirement adds nothing to that.
- *Another build.* Another version of the library or of the compiler, or other settings of the build, can give other last digits.
- *Entities made in another order, or a place of an entity used again.* The order of `Entity` then differs, and the bodies are created in another order. A game that wants the same run makes its entities in the same order.
- *Entities despawned in another order.* The ECS then gives the places of the entities to the new ones in another order, so the new entities are other entities: the case above.
- *When a collider is ready.* A collider whose shape comes from a model exists from the step in which its shape was made ready, on a thread beside the frame. Which step that is, is an input of the run in the sense of this requirement, and is not fixed by it.
- *Several threads.* The library is built without its feature for several threads (the lock file has no thread pool among its dependencies). With that feature this requirement would have to be checked again.
- *Code of a game that writes to `PhysicsWorld` itself* in the order of a query has the same fault, and this requirement does not cover it.

**Requirements that rest on this one.** [REQ-AUDIO-014](../audio/REQ-AUDIO-014.md), criterion 10 (two runs of a scene give the same hits and samples); [REQ-INPUT-017](../input/REQ-INPUT-017.md) and [REQ-INPUT-020](../input/REQ-INPUT-020.md), criterion 8 (a recording gives the same run on the same kind of processor); [REQ-DEMO-018](../demo/REQ-DEMO-018.md), criterion 4 (two runs of the whole game give the same states).
