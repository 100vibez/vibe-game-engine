# REQ-PHYS-007: Physics in 2D is built and tested beside physics in 3D

| Field | Value |
|---|---|
| ID | REQ-PHYS-007 |
| Area | Physics |
| Priority | Low |
| Status | Verified |
| Source | Finding #15, `devlog/research/engine-review-2026-12-02.md`; decisions 6 and 7 of ADR-0014; issues #633, #847, #846 and #902 |
| Crates | `vibe-physics`, `vibe-physics-2d`, `vibe-core`, `vibe-engine`, `vibe-editor` |

## Requirement

The 2D physics backend SHALL be built and tested in every CI run, and an app SHALL be able to have it beside the 3D backend. Its components SHALL have 2D values, and it SHALL write x, y and the angle about z into `Transform` and keep z. With the feature `physics-2d` of `vibe-engine`, a scene file of a game that asks for them SHALL be able to give an entity each of its components, the registry of a game that does not SHALL stay as it is, and the editor SHALL offer them.

## Rationale

Until issue #633 the backends were two features of `vibe-physics` that excluded each other: the 2D code was behind `cfg(all(feature = "2d", not(feature = "3d")))`, CI built with `--all-features`, where 3D won, and no game could have both. ADR-0014 rules such features out (decision 6) and has an example of a game that mixes 2D and 3D (example 6). [ADR-0079](../../decisions/ADR-0079-physics-in-2d-beside-3d.md) makes 2D the crate `vibe-physics-2d`, built from the source of `vibe-physics`.

## Acceptance criteria

1. A dynamic body with a circle over a static box, both of the 2D crate, falls onto the box and lies on it. Its `Transform` has the x and y of the body, its rotation is the angle of the body about z, and its z and its scale are those it had.
2. An app with the plugins of both crates simulates a body of each: each falls onto a ground of its crate, each crate's `PhysicsWorld` has the bodies of its own components only, and `StepPoses` holds the bodies of both while they move.
3. The 2D crate has no feature, and its tests are tests of its library, so that `cargo clippy --all-targets --all-features` and the test job of a pull request (`cargo nextest run --all-features --lib`) build and run them with the rest of the workspace.
4. Criteria 1 to 6 and 8 to 10 of [REQ-PHYS-008](REQ-PHYS-008.md) hold with the 2D components: gravity scale, damping, CCD, and `LockedAxes` with `translation_x`, `translation_y` and `rotation`.
5. Criteria 1, 5, 6, 7 and 8 of [REQ-PHYS-012](REQ-PHYS-012.md) hold for `ColliderShape::ConvexPolygon` with no points.
6. In an app with the plugins of both crates, added in either order, every system of 2D in `FixedStep` runs after every system of 3D, and `App::unordered_systems` reports nothing with `App::check_order(true)`. An app with one of the two crates reports nothing either.
7. With the feature `physics-2d`, a scene file with entities that have `RigidBody2d`, `Collider2d`, `Velocity2d`, `GravityScale2d`, `Damping2d`, `LockedAxes2d`, `Ccd2d`, `CollisionGroups2d`, `ExternalForce2d`, `TileColliders`, `CharacterController2d`, `OneWay` and `PassOneWay` spawns with the registry of the engine and `register_physics_2d` without a warning, and each entity has the 2D component of each of its names, with the values of the file; a field that is left out, and an entry `{}`, have the default of the type; every 2D shape, `Segments` among them, is read as written. The entity gets no 3D component from them. `ExternalImpulse2d` is a name that no type has.
8. A scene with them that is written as JSON and read again (`PassOneWay` is written `{}`), and a scene into which the components of the spawned entity are written, give the same components. Each has a binary encoding for runtime scenes. A `Collider2d` adds the rectangle of its shape, with no depth, to the box of its entity.
9. In a `Game` with `Game::register_physics_2d` and the plugin of the 2D crate, a dynamic body of a scene file whose transform is at x 3, y 2, z -1.5, turned by 30 degrees about z, with a `Velocity2d` and a `GravityScale2d` of 0, moves with that velocity from its first step, within 0.1 after 1 s, keeps its angle, its z and its scale.
10. The editor's Add Component list offers the thirteen components, in words ("Collider 2D"), and adds each with the default of its type, which the registry of a 2D game reads without a warning.
11. A game without the feature `physics-2d` does not build `rapier2d`: `cargo tree -p vibe-engine -e normal` names no `rapier2d`. `vibe_engine::component_registry` has none of the thirteen names, with or without the feature, so the `Components.vtypes` of a 3D game does not depend on the features of the build.

## Verification

Criteria 1 to 6: tests named `req_phys_007_*` in `crates/vibe-physics-2d/src/tests/`, which `crates/vibe-physics/src/lib.rs` includes under `cfg(all(test, dim2))`:

- Criterion 1: `req_phys_007_a_body_falls_onto_a_box` and `req_phys_007_the_transform_gets_x_y_and_the_angle_and_keeps_z` in `falling.rs`.
- Criterion 2: `req_phys_007_bodies_of_2d_and_3d_fall_in_one_app` in `falling.rs`. It fails when a simulation empties `StepPoses` in each step, as before #633.
- Criterion 3: the manifest `crates/vibe-physics-2d/Cargo.toml` has no `[features]`, and the tests of criteria 1, 2, 4 and 5 are in the library, so the test job of CI runs them. Checked by inspection and by the run of the job.
- Criterion 4: the tests in `modifiers.rs`. Criteria 1 to 6 of REQ-PHYS-008 have a test each (2 and 3 share one); 8 has one; 10 is checked in the test of a body made after its components, and 9 in the test of removed components.
- Criterion 5: the tests in `invalid_shapes.rs`. They also try a polygon of two points and one of three points on a line.
- Criterion 6: `req_phys_007_the_systems_of_2d_run_after_those_of_3d` in `falling.rs`. It fails without the groups of [ADR-0105](../../decisions/ADR-0105-the-order-of-physics-in-2d-and-3d.md), with the 12 pairs of issue #847. `it_runs_and_jumps_onto_a_platform` in `examples/platformer/tests/play/moves.rs` asserts the same for a game with both crates.

Criteria 7 to 9 and 11 are tests of the library of `vibe-engine` with the feature `physics-2d`, in `crates/vibe-engine/src/scene_components/physics_2d/tests.rs`, so that the test job of CI, which builds with all features, runs them:

- Criterion 7: `req_phys_007_the_2d_components_of_a_scene_file_have_its_values`, `req_phys_007_every_2d_shape_and_every_default_is_read` and `req_phys_007_an_impulse_in_2d_is_not_a_component_of_a_scene`.
- Criterion 8: `req_phys_007_the_2d_components_round_trip_through_a_scene_file` and `req_phys_007_a_2d_collider_adds_its_rectangle_to_the_box_of_its_entity`.
- Criterion 9: `req_phys_007_a_2d_body_of_a_game_starts_and_moves_as_its_scene_says`.
- Criterion 10: `req_phys_007_add_component_offers_the_components_of_the_physics_in_2d` in `crates/vibe-editor/tests/inspector_physics.rs`, an `egui_kittest` test of the editor, and `req_phys_007_a_component_of_2d_ends_in_2d` in `crates/vibe-editor/src/shell/inspector/words.rs`.
- Criterion 11: by inspection, with `cargo tree -p vibe-engine -e normal | grep rapier2d`, which prints nothing; with `--features physics-2d` it prints `rapier2d`. `req_phys_007_the_registry_of_the_engine_has_no_2d_names` in `tests.rs` checks the registry, and `req_demo_002_*` in `demo/game/tests/start.rs` passes in a build with all features.

## Notes

Criteria 4 and 5 were criterion 11 of REQ-PHYS-008 and criterion 9 of REQ-PHYS-012. They moved here with the acceptance of ADR-0014.

Criterion 7 of REQ-PHYS-008 (a fast body with CCD stops at a thin wall) is not part of criterion 4, as it was not part of criterion 11 of REQ-PHYS-008.

**As built (issue #633).** The first test of criterion 5 found that the library panics for a polygon of fewer than two points: the 2D code checks for three before it asks the library. Each simulation now forgets in `StepPoses` only what it recorded in the step before (`StepPoses::forget`), which criterion 2 needs. The 2D tests are in the folder of the 2D crate and are compiled as part of its library, because the CI job of a pull request runs only the tests of libraries.

**In a game (issue #802).** `examples/platformer` runs on the 2D crate beside the 3D one that `Game` adds: a dynamic character on the static colliders of a tile map. Its tests in `examples/platformer/tests/play/moves.rs` show the character falling onto the ground and jumping onto a platform. Since issue #845 the engine makes the colliders of the ground from its tiles ([REQ-PHYS-029](REQ-PHYS-029.md)). Since issue #902 the character is the kinematic character of the 2D crate ([REQ-PHYS-030](REQ-PHYS-030.md)), no longer a dynamic body that the example moved in its own code.

**The order (issue #847).** The two crates share one source, and neither depends on the other, so the order is stated through a group of `vibe-core` that both can name, `PhysicsSystems`, with a value for each dimension ([ADR-0105](../../decisions/ADR-0105-the-order-of-physics-in-2d-and-3d.md)). Before, the 12 pairs of systems with no order between them did not change the results, as each simulation has its own bodies, but an app that checks its order could not pass.

**Scene files (issue #846).** The 2D types have the names of the 3D ones, and a scene names a component by text, so a scene names each 2D component with `2d` at the end ([ADR-0112](../../decisions/ADR-0112-physics-in-2d-in-scene-files.md)). The names are registered by `vibe-engine` behind its feature `physics-2d`, beside `TileColliders`, when a game asks with `Game::register_physics_2d`, and not in the registry of every game: Cargo turns a feature on for the whole of a build of the workspace, so the demo's `Components.vtypes` would otherwise depend on what else is built. The editor turns the feature on and registers them for the types that it offers. A 2D thing keeps the transform of 3D, turned about z only: the format of a transform does not change. `examples/platformer` keeps its level in `assets/level.vscene`, with `TileColliders` on the ground.

**The character and one-way colliders (issue #902).** `register_physics_2d` also registers `CharacterController2d`, `OneWay` and `PassOneWay`: a type with a 3D form gets `2d`, one without keeps its name ([ADR-0115](../../decisions/ADR-0115-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md)). `examples/platformer` moves its character with the 2D controller and has a layer of planks with `TileColliders` and `one_way` in its scene. The editor shows an entity with `Collider2d` or `CharacterController2d` in the Hierarchy and the Viewport as one with the 3D component (REQ-EDITOR-110, REQ-EDITOR-149).
