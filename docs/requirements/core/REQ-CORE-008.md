# REQ-CORE-008: The world is a type of the engine, with a closed list of what it can do

| Field | Value |
|---|---|
| ID | REQ-CORE-008 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #250; decisions 9 and 10 of `docs/decisions/ADR-0012-ecs-border.md`, and the second part (2b) of its order |
| Crates | `vibe-core`, and every crate that takes a world |

## Requirement

The engine SHALL define the type of the world, with the operations of the list below and no others, and every public item of the workspace that takes or returns a world SHALL use that type.

## Rationale

`vibe_core::ecs::World` is the world of the library under a name of the engine. Every method of the library is a part of the public API of the engine, several hundred of them, and the engine cannot keep them the same when the library changes. The workspace uses about twenty.

## Acceptance criteria

1. `vibe_core::ecs::World` is a type that the engine defines. No public item gives the world of the library that is inside it.
2. The world has the operations of this list, and each takes and returns entities of [REQ-CORE-007](REQ-CORE-007.md):

   | Group | Operations |
   |---|---|
   | Entities | make one with components, or empty; remove one, with every entity under it; ask whether one exists; count them |
   | Hierarchy | give an entity a parent; take its parent away ([REQ-CORE-004](REQ-CORE-004.md)) |
   | Components of one entity | read one; change one; add some; remove one |
   | Resources | put one; put the default one when there is none; read; change; remove; ask whether there is one; take one out, work with it and the world, and put it back |
   | Queries | read or change the rows that match, from code that holds the world; get the row of one entity |
   | Events | send one, of a type that was added; count the kept ones of a type |
   | Changes | start a new moment for "what changed", for code that reads changes outside a system |

3. An operation on an entity that does not exist does not panic: a read gives nothing, and a change says that it did nothing.
4. An operation is added to the list by a requirement.
5. A system can be a function of the world: `fn save(world: &mut World)`, added with `add_system`, `add_startup_system` and `add_pre_startup_system`, in the same way as a function of system parameters. A closure works too.
6. `App::world`, `App::world_mut`, the render callback, the functions of the scene spawner and `HeadlessRenderer::world_mut` take or give this type.
7. A component type is put in and taken out of an entity for the scene file through this type and an entity: the functions that a component registers take `(&mut World, Entity, value)` to write and `(&World, Entity)` to read. `EntityRef` and `EntityWorldMut` leave `vibe_core::ecs`.
8. No behaviour of the engine changes: every test that passed before passes, after it is rewritten for the new signatures.

## Verification

Tests named `req_core_008_*` in `crates/vibe-core/tests/ecs_types.rs` cover the rows Entities, Components of one entity, Resources, Queries and Changes of the table of criterion 2, and criteria 3 and 5. The row Hierarchy is the tests `req_core_004_*` in `crates/vibe-core/tests/hierarchy.rs`. The row Events is `req_core_014_code_that_holds_the_world_sends_an_event_and_counts_the_kept_ones` in `crates/vibe-core/tests/system_params.rs`. Criteria 1, 6 and 7 hold when the workspace compiles, for the reason given in REQ-CORE-007. Criterion 8 is the test suite.

## Notes

**A resource is not an entity of the game (since the upgrade of the library to 0.19, issue #400).** The library now keeps each resource on an entity of its own. "Count them" of criterion 2 counts the entities of the game, and a query gives the entities of the game: the world of the engine keeps the entities of resources out of both. The test `req_core_008_a_resource_is_not_an_entity_of_the_game` checks it. A type is a component or a resource, not both; before 0.19 one type could be declared as both.

The list of criterion 2 is what the workspace calls today, counted on `develop` on 2026-12-07. The row "Changes" was added with the implementation: the renderer makes that call, and the count had missed it. Each operation hands the call to the library.

The names of the methods were chosen in the pull request that implements this. They keep the name that the workspace uses today where there is one (`spawn`, `despawn`, `get`, `get_mut`, `insert_resource`, `resource`, `query`), and give the operations of one entity directly on the world (`world.insert(entity, ...)`, `world.remove::<T>(entity)`), so that no second type stands for "one entity of the world".

The module became a folder of `vibe-core`, `src/ecs/`, and the check of REQ-CORE-006 took the whole folder as the home of the library. Since issue #738 the folder is a crate of its own, `crates/vibe-ecs/` ([REQ-CORE-017](REQ-CORE-017.md)).

A trial outside the repository built the world type as a wrapper with the same layout, and ran a function and a closure of that type as systems next to systems with parameters.

Some bounds in the signatures are traits of the library: what a set of components is, and what a query can ask for. A game meets them by writing a tuple, and does not name them. They stay until the library is replaced.

`Schedule`, `Res`, `ResMut`, the readers and writers of events, the filters of queries and the wrappers `Mut` and `Ref` were still types of the library after this requirement. The third part of the border changed most of them: [REQ-CORE-014](REQ-CORE-014.md) added the row "Events" to the list of criterion 2, and [REQ-CORE-015](REQ-CORE-015.md) took out the row "Running: run a schedule on this world".
