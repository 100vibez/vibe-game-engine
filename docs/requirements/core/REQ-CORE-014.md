# REQ-CORE-014: Resources and events in a system are parameters of the engine

| Field | Value |
|---|---|
| ID | REQ-CORE-014 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issues #277 and #286; decisions 9 and 10 of `docs/decisions/ADR-0012-ecs-border.md`, and the third part (2c) of its order |
| Crates | `vibe-core`, and every crate with a system |

## Requirement

The system parameters that read and change a resource, and those that read and send an event, SHALL be types that the engine defines, each with a closed list of what it can do.

## Rationale

`Res`, `ResMut`, `EventReader`, `EventWriter` and `Events` in `vibe_core::ecs` are types of the library under their own names. A system of a game names them in its signature, about ninety times in this workspace, so every method of the library on them is a part of the public API of the engine. An upgrade of the library that renames one breaks every game. Queries, commands and removals are already types of the engine ([REQ-CORE-009](REQ-CORE-009.md)); these are the rest of what a system takes.

`Events` is also the only way to send an event from code that holds the world, such as the window loop and a test, and it is used there as a resource of the library.

## Acceptance criteria

1. `Res`, `ResMut`, `EventReader` and `EventWriter` in `vibe_core::ecs` are types that the engine defines. A system takes them as parameters, under these names, as it does today.
2. `Res<T>` can do this, and no more: give the value to read; say whether the value changed since the system last ran; say whether it was put since the system last ran.
3. `ResMut<T>` can do what `Res<T>` can, and give the value to change. A value that was given to change counts as changed.
4. A system can take a resource that may be missing, to read or to change, and gets nothing when it is missing. A system that takes `Res<T>` or `ResMut<T>` for a resource that is missing stops the app with a message that names the system and the resource, as today.
5. `EventReader<E>` can do this, and no more: give each event that was sent since the system last read, once and in the order it was sent; say whether there is none.
6. `EventWriter<E>` can send one event, and no more.
7. Code that holds the world can send an event of a type that was added, and can ask how many events of a type are kept. These two join the list of [REQ-CORE-008](REQ-CORE-008.md). `Events` is no longer a name of `vibe_core::ecs`.
8. What [REQ-CORE-012](REQ-CORE-012.md) says about events holds as before, with the same tests: each reader gets each event once, in any phase, and a type that was not added stops the app with the message that names `App::add_event`.
9. An operation is added to a list by a requirement.
10. The systems of the workspace use these types, and no behaviour changes.

## Verification

Tests named `req_core_014_*` in `crates/vibe-core/tests/system_params.rs`, each with a system that runs in an app: criteria 2 and 3 with a resource that one system changes in some frames and another reads; criterion 4 with the resource missing and present; criteria 5 and 6 with a sender and a reader; criterion 7 from a test that holds the world. Criterion 1 holds when the workspace compiles and `vibe_core::ecs` has no `pub use` of the library for these names. Criteria 8 and 10 are the test suite.

## Notes

**As built.** The parameters of criterion 4 are `OptionalRes<T>` and `OptionalResMut<T>`, with `get` and `get_mut`. The two operations of criterion 7 are `World::send_event`, which stops with a message that names `App::add_event` for a type that was not added, and `World::event_count`. A change that a system made to a resource is not a change for that same system the next time it runs: "since the system last ran" counts what others did.

Today a resource that may be missing is written `Option<Res<T>>`. With `Res` as a type of the engine, the rules of the language do not let the engine say what `Option<Res<T>>` means as a system parameter, so criterion 4 needs parameters with names of their own. Two places of the workspace change. The names are a choice for the pull request that implements this.

Criterion 2 has two questions about changes that no code of the workspace asks today. They are in the list because a game asks them often, and because the same questions exist for a component.

There is no criterion for speed. Each of these types holds the one of the library and hands a call to it, with nothing to go over. [REQ-CORE-009](REQ-CORE-009.md) has the measurement for queries, where there is a loop.

How a system is given an order is [REQ-CORE-015](REQ-CORE-015.md), which also lists the names that stay types of the library.
