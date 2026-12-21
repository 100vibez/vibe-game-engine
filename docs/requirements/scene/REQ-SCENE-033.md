# REQ-SCENE-033: The build step computes a box around each entity of a world

| Field | Value |
|---|---|
| ID | REQ-SCENE-033 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

The build step SHALL compute, for each entity of a scene that is built as a world, a box that holds what the entity shows, lights and touches, in the coordinates of the world.

## Rationale

A game loads a scene whole. To load a part of it, the engine has to know where each entity is and how large it is, without loading it. A text scene has a transform for each entity and nothing about its size. The renderer has a ball around each object that it draws (`Bounds`), which it computes in a running game from the mesh that was loaded. The build step has no such value.

## Acceptance criteria

1. The caller of the build step names the scenes that are built as worlds. A scene that is not named so is built as before (REQ-SCENE-026).
2. The box of an entity has its sides along the axes of the world. The transform of the entity and of every entity over it is applied, those of instances included (REQ-SCENE-018).
3. The box holds the mesh of a `Mesh`, for a shape of the engine and for a model file.
4. The box holds the ball of the range of a `PointLight` and of a `SpotLight`.
5. The box holds the shape of a `Collider`.
6. An entity with none of these has a box with no size, at its position.
7. A component type of a game can give the box of its entity in its registration (REQ-SCENE-006). A type that gives none adds nothing to the box.
8. The box of an entity with everything under it is the smallest box that holds the box of the entity and the box of every entity under it.
9. A model file named by a mesh or by a collider is read through the reader of assets (REQ-ASSET-004). A model that cannot be read stops the build, with an error that names the scene, the entity and the file.
10. An entity that is not enabled, and every entity under it, has no box: it is not in the world (REQ-SCENE-026, criterion 4).
11. The same input gives the same boxes, bit for bit.

## Verification

Tests named `req_scene_033_*` in `vibe-scene` and, for models and colliders, in `vibe-engine`: entities with each kind of content, under parents that are moved, turned and scaled, and inside an instance; an entity with nothing; a type of a game that gives a box; a model that is missing; two builds compared.

## Notes

The local pose of a 3D collider contributes its placed shape to the box (REQ-SCENE-050, ADR-0165).

A model file becomes an input of the build of a world. REQ-SCENE-030 then has to count the content of the model when it decides what is built again.

How the box of a model is found without decoding the whole file in every build is left to the design. REQ-ASSET-018, which writes a model in the form of the engine, may carry the box.

A box and not a ball, because a cell of the grid is a box (REQ-SCENE-034). A turned mesh gets the box around its turned corners, which can be larger than needed.

A mesh that moves by itself in a running game, such as a model with an animation, has the box of its file. Nothing else is known when the world is built.

### As built (issue #544)

Criteria 2 to 11: the boxes. Criterion 1 came with issue #560: the settings of the build of a pack name the scenes that are worlds, `ScenePackSettings::worlds`, and give the `ModelBoxes`, `ScenePackSettings::models` (REQ-SCENE-036). A caller can also compute the boxes of a scene alone, with the function below.

**The function** is `EntityBoxes::of(scene, sources, registry, models)` of `vibe-scene`. It puts the entities of every instance in, checks the scene as the spawner does, and gives for each entity that is spawned two boxes, by the id of the entity: `of_entity`, the entity alone, and `with_everything_under`. A box is an `AxisBox`, with its smallest and its largest corner.

**What a component adds** is said by its type, in the registration (criterion 7): `ComponentRegistry::extent::<T>(function)`, for a type that is registered. The function gives an `Extent`:

| `Extent` | What it is | Who gives it |
|---|---|---|
| `Local(box)` | A box in the space of the entity. It moves, turns and scales with the entity | A `Mesh` with a shape of the engine; a `Collider` |
| `Around(radius)` | A ball around the position, in the units of the world. The scale of the entity does not change it | A `PointLight` and a `SpotLight`, with their range |
| `Model(file)` | The box of a model file, in the space of the entity | A `Mesh` with a model file |

The build step has no list of component names of its own: the built-in types are registered with their function like any other.

**A shape of the engine** has the box of the mesh that the renderer makes for it, so the two cannot differ. **A collider** scales with its entity, as it does in the running game.

**A model file** (criterion 9). The scene crate reads no asset, so the caller gives a `ModelBoxes`, as it gives the sources of scenes. `vibe_engine::model_boxes(root, reader)` is the one of the engine: it reads the file through the reader of assets, against the asset root, decodes it, and takes the box around its meshes where the file places them. A model that cannot be read is `SceneError::Model`, with the name of the scene, the entity and the file.

**A box that is turned** is the box around the eight turned corners of the box of the content, not around the turned content. So it can be larger than needed, and never smaller.

**The position** of an entity with nothing is the position that the engine gives the spawned entity: a test spawns the scene, lets the engine compute the transforms, and compares.

**Limits.**

- A model is read once for each spelling of its name in a build, and it is decoded whole. In every build it is read again: nothing is kept between two builds.
- The mesh of a shape of the engine is made once for each entity that has it.
- Data that the type cannot read adds nothing to the box, as the spawner leaves such a component out.

**Measured** (release build, 100 000 entities under 1 000 parents, 3 runs, no model file):

| The entities have | Time |
|---|---|
| Nothing | 116 to 119 ms |
| A cube | 431 to 435 ms |
| A ball of 16 rings | 1805 to 1807 ms |

So most of the time is the making of the meshes of the shapes: about 3 µs for a cube and 17 µs for a ball. Keeping the box of a shape that was seen would take that away; it is not done. Model files were not measured.

Tests: `crates/vibe-scene/tests/entity_boxes.rs`, the measurement in `crates/vibe-scene/tests/entity_boxes_time.rs`, and for model files and colliders `crates/vibe-engine/tests/world_boxes.rs`.
