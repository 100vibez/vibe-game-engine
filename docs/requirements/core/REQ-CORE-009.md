# REQ-CORE-009: Queries, commands and removals in a system work with entities of the engine

| Field | Value |
|---|---|
| ID | REQ-CORE-009 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #250; decision 9 of `docs/decisions/ADR-0012-ecs-border.md`, and the second part (2b) of its order |
| Crates | `vibe-core`, and every crate with a system |

## Requirement

Every system parameter that takes or gives an entity SHALL be a type of the engine that takes and gives the entity of REQ-CORE-007.

## Rationale

Three system parameters of `vibe_core::ecs` have an entity in their methods: a query finds the row of one entity, commands make and change entities, and the list of removals names the entities that lost a component. They are types of the library, so they take and give its entity. With an entity type of the engine and these three unchanged, a system could not pass an entity from one to the other.

## Acceptance criteria

1. `Query`, `Commands` and `RemovedComponents` in `vibe_core::ecs` are types that the engine defines. A system takes them as parameters as it does today.
2. A query can do this, and no more: go over the rows that match, to read or to change; get the row of one entity, to read or to change; get the only row; say whether no row matches.
3. Commands can do this, and no more: make an entity with components, or an empty one, and give its `Entity` at once; add components to an entity; remove a component from one; remove an entity; put a resource. The changes are applied where they are applied today.
4. The list of removals gives each `Entity` that lost the component since the system last ran.
5. An entity that a system gets from any of the three can be given to any of the three, to the world of [REQ-CORE-008](REQ-CORE-008.md) and to a component such as `Parent`.
6. An operation is added to a list by a requirement.
7. The systems of the workspace use these types, and no behaviour changes.
8. Going over a million rows with the engine's query takes no longer than before the change, within the noise of the measurement. The pull request gives both times.
9. A record of a removal is dropped as an event of [REQ-CORE-012](REQ-CORE-012.md) is: at most two frames in which the fixed step ran after the removal. A system that runs in every frame, or in the fixed step, gets each removal once before that. After 1000 such frames with removals, the number of records is below a bound that does not depend on the number of frames.

## Verification

Tests named `req_core_009_*` in `crates/vibe-core/tests/ecs_types.rs` cover criteria 2 to 5, each with a system that runs in a schedule. Criterion 1 holds when the workspace compiles. Criterion 7 is the test suite. Criterion 8 is measured with the program of REQ-CORE-007.

Criterion 9: tests of the same name in `crates/vibe-core/tests/removals.rs`, with readers in every phase and in the fixed step and with the length of each frame set by the test, and in `crates/vibe-core/src/events/tests.rs`, which count the records that the world keeps.

## Notes

ADR-0012 puts "the engine's system parameters" in the third part of the border, after the work on the frame. These three are moved to the second part, because an entity of the engine cannot be used without them. The rest stay in the third part: `Res`, `ResMut`, the readers and writers of events, and how a system is given an order.

The lists of criteria 2 and 3 are what the workspace calls today, plus the only row and the empty question for a query, which games ask for often.

`RemovedComponents` keeps its name.

A trial outside the repository built the three as wrappers and ran them in systems.

[REQ-CORE-004](REQ-CORE-004.md) added two operations to the commands of criterion 3: give an entity a parent, and take its parent away. Removing an entity removes every entity under it.

Criterion 9 was added with issue #616. Until then nothing dropped the records of removals, so the memory of a game grew with every entity that it removed: a game that loaded and removed one cell of a world with 46 entities 1000 times had 11.4 MB in use, and has 0.44 MB with the records dropped. The records are dropped where the events are, at the start of a frame and only when the fixed step has run since the last time, for the reason that REQ-CORE-012 gives. The cost is the same: while the fixed step does not run, the records are kept. Dropping the records does not move the start from which code that reads the world outside a system sees a change.
