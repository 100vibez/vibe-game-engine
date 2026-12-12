# REQ-SCENE-033: The build step computes a box around each entity of a world

| Field | Value |
|---|---|
| ID | REQ-SCENE-033 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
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
9. A model file is read through the reader of assets (REQ-ASSET-004). A model that cannot be read stops the build, with an error that names the scene, the entity and the file.
10. An entity that is not enabled, and every entity under it, has no box: it is not in the world (REQ-SCENE-026, criterion 4).
11. The same input gives the same boxes, bit for bit.

## Verification

Tests named `req_scene_033_*` in `vibe-scene` and, for models and colliders, in `vibe-engine`: entities with each kind of content, under parents that are moved, turned and scaled, and inside an instance; an entity with nothing; a type of a game that gives a box; a model that is missing; two builds compared.

## Notes

A model file becomes an input of the build of a world. REQ-SCENE-030 then has to count the content of the model when it decides what is built again.

How the box of a model is found without decoding the whole file in every build is left to the design. REQ-ASSET-018, which writes a model in the form of the engine, may carry the box.

A box and not a ball, because a cell of the grid is a box (REQ-SCENE-034). A turned mesh gets the box around its turned corners, which can be larger than needed.

A mesh that moves by itself in a running game, such as a model with an animation, has the box of its file. Nothing else is known when the world is built.
