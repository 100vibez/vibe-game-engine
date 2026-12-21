# ADR-0112: The components of physics in 2D are written in scene files with names that end in `2d`, and a 2D thing keeps the transform of 3D

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#895) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-007, REQ-SCENE-015. Issue #846, decision 7 of [ADR-0014](ADR-0014-2d-games.md) |

## Context

Checked on `develop` at 46e72151:

- A scene file names each component by text. The spawner finds its type in a `ComponentRegistry` by that name. `vibe_engine::component_registry` registers the components of `vibe-physics` under `RigidBody`, `Collider`, `CharacterController`, `Velocity`, `GravityScale`, `Damping`, `LockedAxes`, `Ccd`, `CollisionGroups` and `ExternalForce` (REQ-SCENE-003, REQ-SCENE-043). The registry maps one name to one type, and one type to one name.
- `vibe-physics-2d` is built from the source of `vibe-physics`, and its types have the same names, told apart by the crate ([ADR-0079](ADR-0079-physics-in-2d-beside-3d.md)): `vibe_physics_2d::Collider` and `vibe_physics::Collider` are two types. `RigidBodyType`, `GravityScale`, `Damping`, `Ccd` and `CollisionGroups` have the same fields in both, and are still two types each, because each crate simulates only the bodies of its own components.
- `vibe-engine` depends on `vibe-physics-2d` only with its feature `physics-2d`, which `TileColliders` needs ([ADR-0108](ADR-0108-colliders-from-tiles.md)); a 3D game does not build `rapier2d`. No 2D component is registered, so a 2D game builds its world in code (`examples/platformer`).
- The editor offers in Add Component every type that `vibe_engine::component_registry` describes, and those that the game of the open project describes in its `Components.vtypes` (ADR-0028). It depends on `vibe-engine` without features.
- `demo/project/Components.vtypes` is the description that the demo game writes of its registry, and `req_demo_002_*` fails when it differs from the registry of the demo in the build that runs the test.
- The transform of an entity in a scene file is `vibe_core::Transform` as serde writes it: `position` and `scale` of three numbers, `rotation` a quaternion of four. The runtime scenes of a pack encode it in binary (REQ-SCENE-027), and the changes of an instance name its fields (`transform.rotation`). The Inspector shows the rotation as three angles in degrees. Decision 1 of ADR-0014 keeps one transform for 2D; decision 7 leaves open whether the text form accepts one angle in place of a quaternion.
- `crates/vibe-scene/tests/repository_scenes.rs` spawns every `.vscene` file of the repository with the registry of `vibe-scene`, which has no physics. It leaves out the folders `demo` and `examples/sprite-game`, whose games test their own scenes. The tests of the runtime scenes in `crates/vibe-engine/tests/` read every scene file of the repository with the registry of the engine already.

## Options considered

### 1. The names of the 2D components in a scene file

1. **The name of the 3D component with `2d` at the end**: `RigidBody2d`, `Collider2d`, `Velocity2d`, `GravityScale2d`, `Damping2d`, `LockedAxes2d`, `Ccd2d`, `CollisionGroups2d`, `ExternalForce2d`. `TileColliders` exists only in 2D and keeps its name. One registry has both sets, so a game with both (example 6 of ADR-0014) and the editor read both. The Add Component list, sorted by name, shows each 2D name next to its 3D name. The names in files differ from the names of the types in Rust, as `RigidBody` already differs from `RigidBodyType`.
2. **A name with a prefix for the crate**: `physics_2d::Collider`, or `2d.Collider`. The registry is a map of text, so a separator is only a convention: the same as 1 with a longer name. The list of the editor sorts all 2D names together, away from what they correspond to.
3. **The same names, and each game registers the set of its dimension.** A 2D game reads `Collider` as the 2D type. A game with both cannot, the registry of the engine has the 3D types under those names already, and the editor cannot tell what a `Collider` of a file is without knowing the game.
4. **One name, and the data decides**: a `Collider` whose `Box` has two half extents is 2D. Fragile (a `Circle` is 2D, a `Sphere` 3D, a `Capsule` both), and nothing tells a `RigidBody` or a `Damping` of 2D from one of 3D.

### 2. Where the 2D names are registered

1. **In `vibe_engine::component_registry`, behind the feature `physics-2d`**, beside `TileColliders`. Every game that builds `vibe-engine` with the feature has the names. But Cargo turns a feature on for every package of one build: in `cargo test --workspace --all-features`, as CI and the full check run, the demo, a 3D game, gets them too, because the editor and `examples/platformer` turn the feature on. Its `Components.vtypes` (REQ-DEMO-002) would then differ between `cargo test -p vibe-demo` and a build of the workspace, and so would every game's in a workspace with a 2D member.
2. **A function of `vibe-engine` behind the feature, which a game calls**: `register_physics_2d(&mut ComponentRegistry)`, and `Game::register_physics_2d()` for a `Game`. A 2D game asks for the names in one line, as it adds the plugin of the 2D crate; the registry of a 3D game does not depend on what else is built. The editor calls the function for the types that it offers.
3. **A function of `vibe-physics-2d`** that registers its types in a registry: the physics crate would depend on `vibe-scene` and the renderer under it, for a list of names.
4. **Each game registers them**: every 2D game repeats the same ten lines, and the editor does not know them without a `Components.vtypes`.

### 3. The transform of a 2D thing in a scene file

1. **The same `transform`, with a rotation about z only.** x, y and z of `position`, `rotation` a quaternion `[0, 0, sin(a/2), cos(a/2)]`, `scale` x, y and 1. Nothing changes in the format, the binary encoding, the changes of instances, the editor or the code that reads a scene. The 2D physics reads x, y and the angle about z, and keeps z (REQ-PHYS-007). An angle is hard to write by hand as a quaternion; the Inspector shows and takes it in degrees, as the third of the three angles.
2. **`rotation` may also be one number, an angle in degrees about z.** A hand-written 2D scene reads better. But `Transform` would get a hand-made `Deserialize` that accepts two shapes, the binary encoding of runtime scenes (postcard) cannot read a value whose shape is chosen by its data, the changes of an instance would have two shapes for one field, and a scene saved by the editor would write the quaternion anyway, unless the editor chooses a shape for each entity.
3. **A separate `transform_2d`** with a position of three numbers, an angle and a scale of two. Two fields of an entity that can disagree, and every reader of a scene (the spawner, the boxes of a world, the packs, the editor's gizmo) reads both. Rule 7 of ADR-0014 ("There is one transform") rules it out.

### 4. The test of the scene files of the repository

1. **The test moves to `vibe-engine`**, and spawns each file with `vibe_engine::component_registry`, as a `Game` does. The engine knows `TileLayer`, `SpriteAnimation` and, with `physics-2d`, the 2D physics, so a 2D example can have a scene file without an exception in the test. With all features, as CI and the full check build, it reads every file; it needs the feature, which its manifest entry states.
2. **`vibe-scene` takes the engine as a dev-dependency.** Cargo allows the loop for tests, but the tests of the scene crate then build the whole engine, and the feature has to be turned on there as well.
3. **One more exception for each 2D example**, as for `examples/sprite-game`, with a test of its own in the example.

## Decision

**Recommendation: 1.1, 2.2, 3.1 and 4.1.** Implemented in the same branch:

- `vibe-engine` has, with the feature `physics-2d`, `register_physics_2d(&mut ComponentRegistry)` and `Game::register_physics_2d()`. They register the nine 2D names of option 1.1 and `TileColliders`, each with the defaults of its type for a field that is left out (`GravityScale2d` is a number, `RigidBody2d` and `Ccd2d` a word). `Collider2d` adds the box of its shape, flat in z, to the box of its entity (REQ-SCENE-033). The code is in `crates/vibe-engine/src/scene_components/physics_2d.rs`. `vibe_engine::component_registry` does not change.
- `TileColliders` derives `Serialize` and `Deserialize`.
- The editor depends on `vibe-engine` with `physics-2d`, and its types of the engine are those of `component_registry` and `register_physics_2d`, so its Add Component list has the 2D names, in words ("Collider 2D"). `Collider2d`, `RigidBody2d` and `TileColliders` have the icons of `Collider` and `RigidBody`.
- `crates/vibe-scene/tests/repository_scenes.rs` is now `crates/vibe-engine/tests/repository_scenes.rs`. It spawns with the registry of a 2D game, and has `required-features = ["physics-2d"]`.
- `examples/platformer` calls `Game::register_physics_2d` and keeps its three layers in `assets/level.vscene`: the ground with `TileColliders`, the clouds with the `Parallax` of [ADR-0111](ADR-0111-layers-that-follow-the-camera.md).
- No change to `Transform` or the format of a transform. The docs say how a 2D thing writes its angle.

The workspace manifest and `Cargo.lock` do not change: the editor already depends on `vibe-engine`, and `vibe-engine` on `vibe-physics-2d` as an optional dependency.

## Consequences

- A scene file can give an entity a body and a collider of either dimension, or both, and the editor offers both. A file with 2D names, read by a game that did not ask for them, gives a warning for each, and the rest of the entity is spawned, as for any name that is not registered.
- A 2D game that reads scene files turns on `physics-2d`, which `TileColliders` already needs, and calls `Game::register_physics_2d`. The registry and the `Components.vtypes` of a 3D game, the demo's among them, stay as they are.
- The editor builds `rapier2d`, about 34 s of a clean build (ADR-0079); a 3D game does not.
- The test of the scene files of the repository does not run without the feature: `cargo test -p vibe-engine` leaves it out, `cargo test --all-features` runs it.
- An angle in a hand-written scene is a quaternion. If the editor's 2D view (decision 8 of ADR-0014) or a measurement of hand-written files asks for a shorter form, option 3.2 can come then.

## Public names

For the maintainer to choose. An alternative is in brackets where there is a real one.

- In scene files: `RigidBody2d`, `Collider2d`, `Velocity2d`, `GravityScale2d`, `Damping2d`, `LockedAxes2d`, `Ccd2d`, `CollisionGroups2d`, `ExternalForce2d` (`RigidBody2D`, `Collider2D`, ...); `TileColliders`, as in Rust.
- In `vibe-engine`, with `physics-2d`: `register_physics_2d` and `Game::register_physics_2d` (`register_components_2d`, `Game::physics_2d_in_scenes`).

## Not decided here

- A shorter form of an angle in a scene file (option 3.2).
- What the hierarchy and the markers of the editor show for an entity with only a 2D collider: they look for `Collider`.
- A controller for characters in 2D, and its name in a scene.
