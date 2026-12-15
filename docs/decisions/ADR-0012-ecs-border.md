# ADR-0012: The running game is the ECS world, every part of the engine works through it, and the library under it is private

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-06: the pull request that added this record (#247) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-07 |
| Serves | The requirements that this record asks for |

## Context

The engine has had an ECS from the start, on a library, and no record says why. The study `devlog/research/study-ecs.md` found three things.

**The engine uses the ECS as a container for the scene, and each large part works beside it.** Of the 119 features in [ECS Features](../architecture/ecs-features.md), the engine uses 13 in full. No system has an order to another. Time and input are written outside the schedule. The renderer is a callback that reads the whole world each frame. The systems of physics exist and no plugin adds them. The user interface and the editor have no ECS at all.

**The public API of the engine is the API of the library.** `vibe_engine::prelude` exports eleven of its types, about 60 public items have one in their signature, and a game that declares a component lists the library in its own `Cargo.toml`. The library has a breaking release every 3.5 to 5 months, and the engine is five versions behind.

**Some names of the engine are the names of a product**, "prefab" and "cook" among them, and much of the shape of its API is that of the project that the library belongs to.

The maintainer asks that the engine is not coupled to the library, that the architecture is looked at again as a whole so that the engine uses what an ECS gives at every level, and that the names are looked at again.

## Decision

### Purpose

1. **The engine has an ECS for these reasons**, in this order: the whole state of a running game is in one place and one form, so that files, the editor, saved games and the network can walk it; many things of the same kind are handled fast, which the large worlds of ADR-0011 need; parts of the engine meet through data, so that crates change without each other; work can be spread over cores.

### Rules for every part of the engine

2. **The world is the truth.** The state of the running game is components and resources. A part with a structure of its own, such as a physics library or the GPU, holds a copy that systems fill, in a stated direction.

3. **Work is systems in a schedule.** Everything that happens in a frame is a system in a phase that the engine names, with an order. Nothing goes around the schedule: not the renderer, not input, not time.

4. **Parts meet through data.** A part reads components and events that another part wrote. It does not call the other part.

5. **A reader reads what changed.** The cost of a frame follows what moved, not what exists.

6. **Many alike things are rows, and their shape changes seldom.** State that flips often is a value. Loading and removing is done in batches.

7. **Types are data.** One registry knows every component type. Files, tools and the network use it, in both directions.

These rules do not make everything an entity. The passes of the renderer, the solver of physics, the bytes of an asset and the layout of a user interface keep structures of their own.

A requirement or a design of any part is measured against rules 2 to 7 from now on. A part that does not meet them is not rewritten at once: it gets its own study and decision, in the order below.

### The border to the library

8. **The library is named in one module.** `vibe_core::ecs` is the only code of the workspace that names it, and only `vibe-core` lists it as a dependency. A check in CI fails when another file or manifest does. *Changed by the addition of issue #738: the one place is a crate, `vibe-ecs`.*

9. **A game works with types of the engine.** What crosses the public API of any crate is a type that the engine defines: its entity, its world, its queries and system parameters, its way to declare a component and a resource. `vibe_engine::ecs` shows them.

10. **The list is closed.** What a game can do with the ECS is what the engine exports. It grows by a requirement, not by a re-export. `vibe_engine::advanced::ecs` is removed.

11. **The library is not replaced now.** After this record, replacing or upgrading it is a change inside `vibe-core`. Either is decided in its own issue, from measurements. What the library lacks for large worlds is built behind the border, with step 3 of ADR-0011.

### Names

12. **A name of the engine says what the thing is, in plain words.** A word that one product made up is not used. A word of the field, from papers and textbooks, is fine. One glossary page holds the words of the engine.

13. **The names of the types of decision 9, and of the phases of decision 3, are chosen with their design**, and each pull request lists them as choices for the maintainer.

## Options considered for the border

| | Option | Why not, or why |
|---|---|---|
| A | As today | The engine cannot upgrade the library without breaking every game, and cannot replace it |
| B | One module that names the library; the same types under the engine's names | Hides the name. A game still holds entities of the library, and most breaking changes still reach it |
| C | Types of the engine at the public API; the library private to `vibe-core` | Chosen |
| D | An ECS of the engine | Not needed for anything planned before the world in cells. Open, behind C |

Two trials showed that B and C can be built: a game crate with a component, a resource and a system, with no name of the library in its manifest or its source; and a system that takes a query type and an entity type of the engine, which reads a million entities in the same time as with the library's types (0.89 ms against 0.88 to 0.91 ms).

## Order

| # | Work | Depends on | State on 2026-12-09 |
|---|---|---|---|
| 1 | The frame: phases, order of systems, a fixed step, events; time and input inside the schedule | | Done (#252, #263, #266, #271) |
| 2a | Border, first part: the module `vibe_core::ecs`; every other crate and example takes its names from it; the engine's way to declare a component and a resource; the check in CI | | Done (#248) |
| 2b | Border, second part: the engine's entity and world types in every public signature | 2a | Done (#250, #261) |
| 2c | Border, third part: the engine's system parameters | 1, 2b | Done (#277, #286) |
| 3 | Transforms: computed once, for what changed, read by every part | 1 | Done (#279, #293) |
| 4 | Physics on systems, events and the fixed step | 1 | Done (#302, #311, #322: [ADR-0022](ADR-0022-poses-between-two-steps.md)) |
| 5 | The renderer: the copy step as a phase that reads changes | 1, 3; with the rendering work | Not started |
| 6 | Assets: handles in components, loading state as data | | Study done (#327). Decided in [ADR-0013](ADR-0013-assets.md); lines 1 to 6 of its order of work are done |
| 7 | World to document, through the registry | 2b | Not started |
| 8 | User interface, editor, audio: their own studies | | The menus of games are components and systems ([ADR-0029](ADR-0029-game-ui.md)). The rest not started |
| Apart | The glossary, and the words "prefab", "cook" and "streaming source" | | Done (#254) |
| Apart | The upgrade of the library | 2b | Decided in the addition of issue #738; the work is issue #400 |

Each line is its own issues, requirements and, where the design is not small, its own study. Each leaves the engine working. 2a changes no behaviour.

Step 1 of ADR-0011 is implemented after 2b, so that its new public API is written once.

## Consequences

- The engine has a stated reason for its ECS and a measure for its parts. Most parts do not meet the measure today; the study lists where.
- A game that writes systems changes its imports in 2a, and the types it names in 2b and 2c. Today that is one example.
- The engine has a second API to design, document and keep. It has fewer features than the library until a requirement asks for one.
- Code that others wrote for the library does not fit the engine. Nothing of that kind is used today.
- `vibe-core` gets `unsafe` lines that hand calls to the library. They are few, in one module, and an upgrade has to read them again. The requirement for 2b says how they are tested.
- 2a needs a crate for the macros, a new member of the workspace. The root `Cargo.toml` is a shared file and changes under its own issue.
- 2b, 3 and 5 change code of physics and of the renderer. They are done in agreement with the rendering work, in pull requests that do not overlap.
- `docs/architecture/ecs.md` is written again: it describes the engine's ECS, and names the library as what is under it.
- Not decided here: the names and number of the phases, the parallel executor, a second world for rendering, how the user interface and the editor meet the world, and whether the library is replaced.

## Addition of issue #738: the border is a crate, and the library is upgraded

Accepted when the pull request of issue #738 is merged, which is the maintainer's acceptance. The maintainer said on 2026-12-14 that the upgrade of the library goes ahead, and that the whole border should probably be a crate of its own, so that the library cannot get out of it.

### What was found

Checked on `develop` at b6d893c6. The border was the module `crates/vibe-core/src/ecs/`: 10 files, 1449 lines, 56 of them with the name of the library.

Decision 8 was kept by a count of lines in `scripts/code_standards.py`. The compiler kept nothing: `vibe-core` listed the library, so each of its files could name it. The library reached out of the module in three ways:

1. **Twelve of its items were public as they are**: `Component`, `Resource`, `Event`, `Tick`, `DetectChanges`, `DetectChangesMut`, `Added`, `Changed`, `With`, `Without`, `Mut` and `Ref`.
2. **The rest of `vibe-core` went through entry points that only the crate could see.** `events.rs` used the library's list of events as a resource, one test used the library's world, and `app.rs` called a function that gives a type of the library, in three places.
3. **A hidden public module gave six items to the macros.**

The module also used two things of the rest of the crate: `Parent` and `Children`, for the hooks that keep them in agreement, and `Transform` with `GlobalTransform`, because a new world gave the second to an entity that gets the first.

### Decision

14. **The border is a crate, `vibe-ecs`.** It is the only code of the workspace that names the library, and its manifest is the only one that lists it, with the version. The root manifest does not name the library. The compiler keeps this now: a crate cannot name what it does not list. The manifest of `vibe-ecs` lists the names that are private to it, and the check of decision 8 reads them from there.

15. **Only `vibe-core` depends on `vibe-ecs`.** `vibe_core::ecs` is a written list of the names of `vibe-ecs` that a game gets: the closed list of decision 10, in one file. Every other crate and every game takes its names from `vibe_core::ecs` and `vibe_engine::ecs` as before. No import of theirs changes.

16. **What the core needs to run a world is one module, `vibe_ecs::engine`, in types of the engine.** It has the systems of a phase (`Systems`), and a trait of the world (`EngineWorld`) for the lists of events, the records of removals and a system that is run on a world directly. `vibe_core::ecs` does not show it. Nothing outside the crate reaches the library's world.

17. **The hierarchy is part of the crate.** `Parent` and `Children` are declared in `vibe-ecs` with their hooks; `vibe_core::components` shows them as before. That an entity with a `Transform` gets a `GlobalTransform` is declared with `Transform`, so a world of the crate knows no component of `vibe-core`.

18. **What the crate shows of the library is counted.** There are 22 such items: the twelve above, and ten for the macros (the six, and four more for the rule of decision 17). The check counts them and fails when the number changes without the baseline. Beside them, types and traits of the library stand in the signatures of public functions, where a game uses them and cannot name them: the bundle of components, the data, the filter and the iterator of a query, and the parameters of a system. The function that gave the library's form of a system can no longer be called from outside the crate.

19. **The library is upgraded inside the crate, one release at a time**: 0.16, 0.17, 0.18, 0.19 and 0.20, each a pull request that leaves the engine working and runs the tests of the workspace. Each says which of the items of decision 18 changed, and what a game sees of it. An item that the library renames keeps the name that the engine gave it.

### Options considered

| | Option | Why not, or why |
|---|---|---|
| A | The module stays in `vibe-core`, kept by the count | Only a script stands between the library and the rest of the crate, and it did not see the three ways above |
| B | A crate for the border | Chosen |
| C | A crate, and no item of the library shown: traits and filters of the engine | The four filters need `unsafe` code like that of the entity (REQ-CORE-007), four times, read again at each release. The traits cannot be hidden while a system is a function whose parameters the library reads. Open, behind B; the count of decision 18 says how much is left |

For the upgrade: all five releases in one pull request, or one release in each. One in each is chosen, because a failure of a test then points at one release, and the `unsafe` code of the entity is read once for each change of it.

### Consequences

- The workspace has one more member. The root `Cargo.toml` and `Cargo.lock` change.
- `vibe-ecs` depends on `vibe-core` for its tests only, so that the examples in its documentation are written as a game writes them.
- The nightly Miri job ran the tests of `vibe-core` only. The 14 examples and 2 tests of the module became tests of `vibe-ecs` and were not run by it, until the job was given the crate too (#739, #833).
- The rule of decision 17 uses a function that the library hides from its documentation and that its own derive macro uses. An upgrade reads it again.
- Two tests of `vibe-core` wrote a list of children by hand. They get the list from `vibe_ecs::engine::children_by_hand`.
- Measured with the two speed programs of `vibe-core`, release builds, three runs each on `develop` and on the branch, on one machine. A query over a million rows: 0.818 ms before and after, and 0.850 ms with the entity before and after. The system of the transforms over 100,000 entities: all moved 1.57 ms before and 1.51 ms after; 100 moved 56 µs and 60 µs; none moved 51 µs and 55 µs. The 4 µs were not explained. Marking the small functions of the crate for inlining did not change them, and was not kept.
- Not decided here: option C, and whether the library is replaced.

### The steps of the upgrade

Each step of decision 19 is written here by its pull request.

**0.16** (issue #400). Every change is in `crates/vibe-ecs/`, but for one loop of the transform system (below).

- *The items of decision 18.* The count stays 22. Of the ten for the macros, two left and two came: the macros now name the kind of a component (every component that the macros declare can be changed) and the type that registers components. The rule "a component brings another" is one hidden function of the crate, in the steps of the library's own macro for the same; it is the function that decision 17 says is read again.
- *What a game sees.* Nothing. `vibe_core::ecs` has the same names, and no file of another crate, of an example or of a tool changed for the upgrade.
- *`World::get_mut`.* The library now asks, in the type, that the component is of the kind that can be changed. To write that in the engine's function would put a type of the library in a public signature, which generic code of a game cannot name. The function stays open to every component: a check at build time stops a component that cannot be changed, and one `unsafe` line then calls the function of the library that asks the caller for that check. An example that must not compile shows it.
- *The standard library.* From 0.16 the library builds without the standard library unless it is asked for. The crate asks for it, so the build is the one of 0.15. `Cargo.lock` then lists the reflection crate of the library and what it needs, which are not built: Cargo writes them down for a feature that only passes a setting on to them.
- *A command for an entity that is gone.* `Commands::remove` stays silent, as before. The same call of the library would now write a warning.
- *The `unsafe` code of the entity (REQ-CORE-007).* The library moved four items from one trait to another. Each function still calls the same function of the library for the library's entity with the same arguments.
- *Measured* as in the Consequences above, the branch of #738 against this step. A query over a million rows: 0.817 ms and 0.850 ms with the entity, as before. The system of the transforms: all moved 1.51 ms before and 1.57 ms after, 100 moved 60 µs and 78 µs, none moved 55 µs and 74 µs. The cause is not the library: the same scan with the library alone takes the same time at 0.15 and at 0.16. A `for` loop over a query with a filter for change takes from 0.45 to 0.9 ns for a row, by how the compiler happens to build it, in both versions; `for_each` takes 0.29 ns in both. The two loops of the system are now written with `for_each`: all moved 1.34 ms, 100 moved 40 µs, none moved 35 µs.
- *Not run:* Miri. The undefined behaviour that stops the nightly job is in 0.15.4, and issue #400 says that 0.16.0 has the fix; the job itself shows whether it passes.

**0.17** (issue #400). Every change is in `crates/vibe-ecs/`.

- *Events.* What the engine calls an event (sent by one system, read by others, kept for two rounds) the library now calls a message, and it uses the word event for something else. By decision 19 the engine keeps its names: `Event`, `EventReader`, `EventWriter`, `event!`, `App::add_event`. `Event` of `vibe_core::ecs` is the library's trait for a message under the engine's name.
- *An event type is no longer a component too.* The library asked for that up to 0.16, so `event!` declared both. It asks no more, and `event!` declares the event only. No code of the workspace used an event type as a component.
- *The items of decision 18.* The count falls from 22 to 20, and the baseline of the check with it: the macro for a group of systems needs one item fewer, and the rule "a component brings another" is now one public call of the library, so the hidden function of the step to 0.16 is gone and one type less is named.
- *The order of entities.* The library's order of entities no longer says which entity is the later one. Eight tests of the renderer failed on it: things at the same depth are drawn in the order of their entities. The entity of the engine now compares by a rule of the engine, the one that the library had before: first how many times the place of the entity was used, then the place. Criterion 2 of REQ-CORE-007 says so and has a test. No file of the renderer changed.
- *The names of systems.* The library keeps the name of a system only with a feature of one of its own crates, which it turns on for nothing that the engine wants. The engine shows the names (`App::systems`, the error for a cycle, the report of systems with no order), so `vibe-ecs` lists that crate for the feature. It is the second name in the list of the private dependencies, it is not named in the code, and the nightly check for unused dependencies is told to pass over it.
- *The order of systems.* The library's errors for a schedule now hold keys and not names; the crate asks the library for the text with the names, so the messages of the engine still name the systems. What a system reads and writes is kept by the library where the crate can read it only until the order is worked out, so the check for an event type that was not added now runs before that, on the systems that were added since the last time.
- *The `unsafe` code of the entity (REQ-CORE-007).* The functions got one more lifetime and `fetch` one more argument. Each still calls the same function of the library for the library's entity with the same arguments.
- *What a game sees.* A type declared with `event!` is not a component. Nothing else.
- *Measured* as before, the step to 0.16 against this step. A query over a million rows: 0.817 ms and 0.847 ms with the entity (0.850 ms before). The system of the transforms: all moved 1.15 ms (1.34 ms before), 100 moved 41 µs (40 µs), none moved 36 µs (35 µs).
- *Not run:* Miri.

**0.18** (issue #400). Every change is in `crates/vibe-ecs/`, and the items of decision 18 are the same 20.

- *The count of entities.* The library's count is now of the places that it ever gave out, also those of removed entities. Eleven tests failed on it. `World::entity_count` now adds up the groups of the library's storage, so it counts the entities that are there, as before.
- *The `unsafe` code of the entity (REQ-CORE-007).* `fetch` now gives an `Option`, and there are two new items that are not `unsafe`. Each function still calls the same function of the library for the library's entity with the same arguments.
- *`Tick`* moved inside the library. The name of the engine is the same.
- *What a game sees.* Nothing.
- *Measured* as before, the step to 0.17 against this step. A query over a million rows: 0.817 ms as before; **with the entity 1.059 ms, from 0.847 ms**. The cause is the library and not the border: the same loop with the library alone, with its own entity, takes 0.85 ms at 0.17 and 1.06 ms at 0.18. The system of the transforms: all moved 1.22 ms (1.15 ms before), 100 moved 48 µs (41 µs), none moved 44 µs (36 µs). The steps to 0.19 and to 0.20 say whether these come back.
- *Not run:* Miri.

**0.19** (issue #400). The library now keeps each resource as a component on an entity of its own. Every change is in `crates/vibe-ecs/`, but for two tests.

- *`Component` and `Resource` are traits of the engine.* The library now asks, in the type of each function that changes a resource, that the resource is of the kind that can be changed in place, as it has asked for a component since 0.16. Written in the signatures of the engine, that is a type of the library that generic code of a game cannot name. Each of the two traits of the engine asks for the library's trait of the same name and says that once. The macros give a type both. A function such as `fn count<T: Component>()` is written as before.
- *The `unsafe` line of the step to 0.16 is gone.* `World::get_mut` asks for the engine's `Component`, so the type says what the check at build time said, and the example that must not compile is gone with it.
- *The items of decision 18.* The count falls from 20 to 18, and the baseline of the check with it: `Component` and `Resource` are no longer names of the library that are shown as they are. The ten that are left are in the note of REQ-CORE-015.
- *A type is a component or a resource, not both.* Before, one type could be declared as both. One test of `vibe-engine` did that, with a type that has a parameter; it now has two types. A game that does it gets an error of the compiler that names the library's trait.
- *A resource is not an entity of the game.* The world of the engine tells the library to keep the entities of resources out of every query that does not ask for them, and `World::entity_count` does not count them. A test checks both, and was seen to fail without each.
- *Two fresh worlds do not give the same entities any more.* An `App` puts resources before a game makes its first entity, and each takes a place. One test of `vibe-core` took two entities from an empty world and expected an app to give the same two; it now takes them from the app.
- *What `resource!` writes.* The steps of the library's own macro for a resource, as one hidden function of the crate. An upgrade reads it again, as it does the rule of decision 17.
- *Going over a query to change its rows.* The library asks one more trait of the query for that. `iter_mut`, `single_mut` and the `for` loop over `&mut Query` ask for it too. Every query that a game can write with the names of the engine has it.
- *The check for an event type that was not added.* The library no longer shows what a system reads and writes; it says so only as the answer of making the system ready. The crate makes each new system ready to get that answer, before the library does the same when it works out the order. This rests on one thing that was read in the code of the library and is not a promise of it: a system that has not run yet is the same after being made ready twice as after once. The tests of REQ-CORE-012 pass. The other way was to let the error come when the system first runs, with the text of the library, after other systems of the phase have run.
- *The hook of `Parent`* that the library called "replace" it now calls "discard". It runs at the same moments.
- *What a game sees.* A type cannot be both a component and a resource. Nothing else.
- *Measured* as before, the step to 0.18 against this step. A query over a million rows: 0.817 ms as before; **with the entity 0.863 ms, back from 1.059 ms** (0.847 ms at 0.17). The system of the transforms: all moved 1.24 ms (1.22 ms before), 100 moved 39 µs (48 µs), none moved 34 µs (44 µs).
- *Not run:* Miri.

**0.20** (issue #400). The last step. Every change is in two files of `crates/vibe-ecs/`.

- *The query of the entity.* The library's trait for a query has two more functions, and none of its functions has a default body any more. The entity of the engine passes both to the entity of the library, as it does the others. The `unsafe` code of the entity was read again against the library's own: it is the same, function by function.
- *What a system reads and writes* is now one of three: nothing, a list, or the whole world. The check for an event type that was not added reads the list, and passes over the other two; a system that takes the whole world has no reader or writer of events. The function that gave the list is marked as old in this release; the crate uses the one that the library names in its place.
- *The items of decision 18* stay 18.
- *`Cargo.lock`* lists one more version of two crates of the graphics library, for the reason of the step to 0.16: the library names them for features that the crate does not ask for. They are not built. The check of the dependencies passes.
- *What a game sees.* Nothing.
- *Measured* with the programs of the step to 0.19 and of this step, run in turn five times, while other work was loading the machine. The numbers are higher than those of the other steps for that reason, and are compared with each other only. A query over a million rows: 1.121 ms and 1.121 ms; with the entity 1.233 ms and 1.243 ms. The system of the transforms: all moved 1.76 ms and 1.59 ms, 100 moved 54 µs and 54 µs, none moved 47 µs and 47 µs. On a quiet machine this step was not measured.
- *Tests.* One test of the renderer failed in the run of the whole workspace, with "out of memory" of the graphics card, while another program held the card. The file of that test was run again alone: 281 passed, none failed.
- *Miri* was not run for the step. The nightly workflow ran it afterwards, on the branch of #833: it reports no undefined behaviour in the 24 tests and examples of `vibe-ecs` and the 170 of `vibe-core`. The undefined behaviour that stopped the job at 0.15 is gone.
