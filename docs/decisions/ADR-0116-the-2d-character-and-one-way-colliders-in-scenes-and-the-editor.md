# ADR-0116: The 2D character and one-way colliders are written in scene files, and the editor shows 2D colliders and characters as those of 3D

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#915) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-007, REQ-EDITOR-110, REQ-EDITOR-149. Issue #902; follows [ADR-0112](ADR-0112-physics-in-2d-in-scene-files.md) and [ADR-0113](ADR-0113-a-character-and-one-way-colliders-in-2d.md) |

## Context

Checked on `develop` at d0da0183:

- ADR-0112 names the 2D components in a scene with the name of the 3D component and `2d` at the end (`Collider2d`), and keeps `TileColliders`, which has no 3D form, as it is. It leaves open "a controller for characters in 2D, and its name in a scene" and "what the hierarchy and the markers of the editor show for an entity with only a 2D collider: they look for `Collider`".
- Since ADR-0113, `vibe-physics-2d` has `CharacterController`, `CharacterMotion` and `CharacterState`, as `vibe-physics`, and `OneWay { normal }` and `PassOneWay`, which `vibe-physics` does not have. `register_physics_2d` registers none of them. In 3D the registry has `CharacterController` and not the motion or the state, which the game sets and reads while it runs.
- `OneWay` and `CharacterController` derive `Serialize` and `Deserialize`. `PassOneWay` is a unit struct without them; a unit struct is written `null` by `serde`. Components without fields in a scene are written `{}`, as `AudioListener {}` is.
- The editor's Hierarchy gives an entity the kind character for `CharacterController`, trigger for a `Collider` whose `sensor` is true, and collider for `Collider` (`crates/vibe-editor/src/shell/hierarchy/kind.rs`). An entity with `Collider2d` only is of no kind of its own, the crosshair. The Inspector's header names the kind from the same components (`inspector/header.rs`).
- The Viewport has no marker for a collider that is not a sensor, with only components of physics, under something that draws (`viewport/markers/rule.rs`, REQ-EDITOR-149). The list of those components has the 3D names only, so the 2D collider of a sprite gets a marker on the sprite.

## Options considered

### 1. The names in a scene

1. **`CharacterController2d`, `OneWay`, `PassOneWay`**: the rule of ADR-0112. A type with a 3D form gets `2d`; one without keeps its name, as `TileColliders`.
2. **`OneWay2d` and `PassOneWay2d` too**: every 2D name ends in `2d`, so the Add Component list shows them together. But the suffix tells a 2D type from its 3D one, and these have none; a later 3D `OneWay` would take the plain name and leave the two forms named unlike every other pair.

### 2. How `PassOneWay` is written

1. **`{}`, by a `serde` form of an empty struct, and the type stays a unit struct**: `PassOneWay` in code, `{}` in a file, as `AudioListener`. The registry reads it with defaults, so `{}` is also what the editor adds.
2. **`PassOneWay {}`, a struct with no fields**, as `AudioListener`: no hand-made form, but the code of every game and test writes `PassOneWay {}`.
3. **Not in a scene**: a game adds and removes it at run time to drop. A thing that never stands on one-way platforms, such as a ghost, would need code for it.

### 3. The editor

1. **A 2D collider and a 2D character have the kinds of 3D**: `Collider2d` gives the kind collider, `CharacterController2d` the kind character, a `Collider2d` whose `sensor` is true the kind trigger; the list of components of physics for the markers has the 2D names and `OneWay` and `PassOneWay`. The icons and colours are those of 3D, so a mixed scene (example 6 of ADR-0014) shows a wall as a wall in either dimension.
2. **New kinds for 2D**, with icons of their own: the user sees the dimension in the Hierarchy, but the icon font has no 2D forms of the collider and the character, and the Inspector already names the component ("Collider 2D").

`TileColliders` gives no kind in either option: the entity is a tile layer, which draws, and a tile layer has no kind of its own in the Hierarchy yet.

## Decision

**Recommendation: 1.1, 2.1 and 3.1.** Implemented in the same branch:

- `register_physics_2d` also registers `CharacterController2d`, `OneWay` and `PassOneWay`, each with the defaults of its type for a field that is left out. `PassOneWay` derives `Serialize` and `Deserialize` through a private empty struct and is written `{}`.
- The editor's Hierarchy and Inspector header give `Collider2d` and `CharacterController2d` the kinds of `Collider` and `CharacterController`, and a sensor of either dimension is a trigger. The markers count the 2D components of physics, `OneWay` and `PassOneWay` as components of physics. Add Component shows "Character Controller 2D", "One Way" and "Pass One Way", with the icons of the character, the collider and the body.
- `examples/platformer` moves its character with the 2D controller and has a layer of planks with `TileColliders` and `one_way` in its scene.

## Consequences

- A 2D scene file can hold a whole character (`RigidBody2d`, `Collider2d`, `CharacterController2d`) and platforms that are solid from one side. The game still sets `CharacterMotion` and reads `CharacterState` in code.
- A scene file that names `PassOneWay` with `null`, as `serde` writes a unit struct, is not read: the form is `{}`.
- The Hierarchy does not tell a 2D collider from a 3D one; the Inspector does, by the names of the components.

## Public names

For the maintainer to choose. An alternative is in brackets.

- In scene files: `CharacterController2d` (`CharacterController2D`), `OneWay` (`OneWay2d`), `PassOneWay` (`PassOneWay2d`).
