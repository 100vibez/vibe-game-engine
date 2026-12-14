# REQ-CORE-015: The order of systems is stated with types of the engine

| Field | Value |
|---|---|
| ID | REQ-CORE-015 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issues #277 and #286; decisions 8 to 10 of `docs/decisions/ADR-0012-ecs-border.md`, and the third part (2c) of its order |
| Crates | `vibe-core`, and every crate that orders its systems |

## Requirement

A system SHALL state its order to other systems, and its group, through operations that the engine defines, and the result SHALL be a type of the engine.

## Rationale

[REQ-CORE-011](REQ-CORE-011.md) gave systems an order: before, after, one after the other, in a group. The four are methods of a trait of the library, `IntoSystemConfigs`, that a game brings in by name, and they give a type of the library. `world_system` gives the same type. So the way to order systems is the library's public API, with more methods that the engine never chose to offer, such as a condition for running.

`Schedule` of the library is exported too, and the world can run one. Nothing but tests uses it since the frame has phases ([REQ-CORE-010](REQ-CORE-010.md)).

## Acceptance criteria

1. A system, or several systems written together, can state this, and no more: that it runs before another; that it runs after another; that the systems written together run one after the other; that it belongs to a group.
2. "Another" is a system function or a group declared with `system_group!`.
3. What these operations give is a type that the engine defines. `App::add_system`, `App::add_system_in` and the two calls for startup systems take it, and they take a function with no order as today.
4. `world_system` gives that type.
5. `IntoSystemConfigs` and `Schedule` are no longer names of `vibe_core::ecs`. "Run a schedule on this world" leaves the list of [REQ-CORE-008](REQ-CORE-008.md).
6. What [REQ-CORE-011](REQ-CORE-011.md) says holds as before, with the same tests: the stated order is kept, a cycle stops the app with the names of its systems, and the check for two systems with no stated order works.
7. The systems of the workspace state their order in this way, and the order in which the systems of a `Game` run does not change. The list of `App::systems` is the same before and after.
8. After this requirement and [REQ-CORE-014](REQ-CORE-014.md), `vibe_core::ecs` takes these names from the library and no others: `Component`, `Resource`, `Event`; `With`, `Without`, `Added`, `Changed`; `Ref`, `Mut`; `Tick`, `DetectChanges`, `DetectChangesMut`. The Notes give the reason for each group.

## Verification

Tests named `req_core_015_*` in `crates/vibe-core/tests/order.rs` for criteria 1 to 4, with systems that write to a list. Criterion 5 and criterion 8 are read in `crates/vibe-core/src/ecs.rs`, the list of the names of `vibe_core::ecs`, and in `crates/vibe-ecs/src/lib.rs`, where the names of the library are taken (since issue #738; before it, in the module of `vibe-core`). Criterion 6 is the tests of REQ-CORE-011. Criterion 7 is the test of `crates/vibe-engine/tests/frame.rs`, and the list of `App::systems` of a `Game` printed before and after, which the pull request gives.

## Notes

**As built.** The operations are the methods `before`, `after`, `chain` and `in_group` of the trait `SystemOrder`, which every system has. They give `OrderedSystems`. `OrderTarget` and `SystemGroup` name what an order can be stated to and what a group is; a game does not implement them. A function of the whole world still states an order through `world_system`, and is not itself something that another system can name; other systems state an order to its group.

**What stays a type of the library, and why.** Decision 9 of ADR-0012 is not met in full after this requirement. Twelve names are left:

| Names | Why they stay |
|---|---|
| `Component`, `Resource`, `Event` | A game declares its types with `component!`, `resource!` and `event!` and does not write these. They are written where a function takes any component, such as `fn count<T: Component>()`. A trait of the engine in their place would have to be the same trait for the library to store the type |
| `With`, `Without`, `Added`, `Changed` | They say which rows a query gives. They have no methods. The library decides what a filter is; a filter of the engine is one more piece of `unsafe` code for each, of the kind of [REQ-CORE-007](REQ-CORE-007.md) |
| `Ref`, `Mut` | They are what a query gives for a component: `Mut` for `&mut T`, and `Ref` when the system asks whether the component changed. The world gives `Mut` too |
| `Tick`, `DetectChanges`, `DetectChangesMut` | The moment of a change, and the questions about it on `Ref` and `Mut`. One file of `vibe-engine` uses them, to draw again only what changed |

**Ten names since the upgrade of the library to 0.19 (issue #400).** `Component` and `Resource` are now traits of the engine. Each asks for the library's trait of the same name, so the library stores the type as before, and it says once that the type can be changed in place, which the library now asks in the type of each function that changes one. `vibe_core::ecs` takes the other ten names of criterion 8 from the library, and no others.

The second and third rows are the items of a query. Making them types of the engine means that the engine says what a query can ask for, which is a design of its own. The proposal is to decide it together with the upgrade of the library, the line "Apart" in the order of ADR-0012, when it is known what the library changed in them.

**Names.** The word for a group is already `system_group!`, so the operation of criterion 1 for a group is named after it, and not `in_set`. The names of the type of criterion 3 and of the operations are a choice for the pull request that implements this, as decision 13 of ADR-0012 says.

The tests of `vibe-core` that build a `Schedule` by hand use an `App` after this.
