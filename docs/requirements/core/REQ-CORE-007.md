# REQ-CORE-007: An entity is a type of the engine

| Field | Value |
|---|---|
| ID | REQ-CORE-007 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #250; decision 9 of `docs/decisions/ADR-0012-ecs-border.md`, and the second part (2b) of its order |
| Crates | `vibe-core`, and every crate that names an entity |

## Requirement

The engine SHALL define the type that names an entity of a running world, and every public item of the workspace that takes, returns or holds an entity SHALL use that type.

## Rationale

`vibe_core::ecs::Entity` is the entity type of the ECS library under a name of the engine ([REQ-CORE-006](REQ-CORE-006.md)). A game holds values of the library, and so do `Parent`, `Children`, the collision events and the map from file ids to entities. A release of the library that changes its entity type changes all of them.

## Acceptance criteria

1. `vibe_core::ecs::Entity` is a type that the engine defines. No public item gives the value of the library that is inside it, and none makes an `Entity` from one.
2. An `Entity` can be copied, compared, ordered, hashed and printed. It is 8 bytes, and so is an `Option<Entity>`. Of two entities of a world that removed no entity, the one that was made later is the greater.
3. An `Entity` is made only by a world: by spawning, or by reading one that exists. There is no public way to make one from numbers.
4. An `Entity` is not written to a file. It has no serialization. What a file holds is the `EntityId` of the entity.
5. A query can ask for the entity of each row: `Query<(Entity, &Health)>` gives values of the engine's type.
6. Every public field, argument and return value in the workspace that is an entity has this type. That covers `Parent`, `Children`, the collision events and the queries of physics, the map of the scene spawner and the items of the renderer.
7. The code that lets a query give the engine's type is in one file, `crates/vibe-ecs/src/entity.rs`. Each `unsafe` function in it does one thing: it calls the same function of the library for the library's entity, with the same arguments.
8. A test spawns entities with different sets of components, removes some, and reads the rest with a query. The entities that the query gives are the ones that the world gave at the spawn, each with its own components.
9. Reading one component of a million entities through a query takes no longer than before the change, within the noise of the measurement. The pull request gives both times.

## Verification

Tests named `req_core_007_*` in `crates/vibe-core/tests/ecs_types.rs` cover criteria 2, 5 and 8. Criteria 1, 3, 4 and 6 hold when the workspace compiles: the module `vibe_core::ecs` no longer exports the library's entity, and the check of REQ-CORE-006 lets no other file name the library. Criterion 7 is checked by inspection in review. Criterion 9 is measured with `cargo run --release -p vibe-core --example query_speed`, before and after the change. On the machine of the change it gave 0.817 ms before and 0.817 ms after for one component, and 0.855 ms and 0.857 ms with the entity.

## Notes

**The order of entities is the engine's own since the upgrade of the library to 0.17 (issue #400).** Up to 0.16 the order was the one of the library, and the later entity was the greater. From 0.17 the order of the library says nothing about which entity is the later one. The renderer draws things at the same depth in the order of their entities ([REQ-RND-040](../rendering/REQ-RND-040.md), [REQ-RND-045](../rendering/REQ-RND-045.md)), so the last sentence of criterion 2 was added, with a test, and the entity compares by a rule of the engine: first how many times its place in the world was used before, then the place. That is the order that the library had at 0.15.

The type is a wrapper of the library's entity with the same layout. A trial outside the repository built it, with a query that gives it, and read a million entities in the same time as with the library's type.

The `unsafe` code of criterion 7 is the first in `vibe-core`. It exists because the library asks for it from every type that a query can give. An upgrade of the library has to read that file again. Running the tests of that file under a checker of undefined behaviour in CI is a change of CI and has its own issue.

Tests that need an entity today make one from a number. After this requirement they spawn it in a world.

[REQ-CORE-009](REQ-CORE-009.md) covers the system parameters that an entity passes through.
