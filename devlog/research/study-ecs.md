# Study: the ECS of the engine, its features, and the border to the library under it

| Field | Value |
|---|---|
| Date | 2026-12-07 |
| Issue | #246 |
| Result | [ADR-0012](../../docs/decisions/ADR-0012-ecs-border.md) (accepted on 2026-12-06), [ECS Features](../../docs/architecture/ecs-features.md) |

## Question

The maintainer asks that the engine is not coupled to the ECS library: the library is used inside, and nobody above the core works with its entities directly. Five questions follow.

1. How far is the engine from that today?
2. What can an ECS do, in depth, and what of it does the engine have, use and need?
3. Why does the engine have an ECS, and how does an engine have to work to use one at every level? This was asked while the study was written: the list of question 2 shows that the engine uses almost none of it.
4. Where should the border to the library be, and what does it cost?
5. Which names of the engine come from a product, and should not?

How this was done: an inventory of the code (counts of regular expressions over the crates and examples, checked by hand), a survey of published talks, papers and documentation, measurements of the library on this machine, and two trials of a border in a scratch workspace. What other engines and libraries do is in the private repository.

## Today

### What is used

The engine builds with version 0.15.4 of the ECS library, with its default features. Seven crates name it in their `Cargo.toml`: `vibe-core`, `vibe-scene`, `vibe-engine`, `vibe-physics`, `vibe-renderer`, `vibe-input` and `vibe-assets`. `vibe-ui`, `vibe-audio` and the source of `vibe-editor` do not use it. It brings 67 packages into the build, 9 of them of its own project; the reflection crate is one of them and nothing uses it.

The engine uses a small part of the library.

| Used | Where |
|---|---|
| `Component` and `Resource` derives | About 80, of which 62 on public types |
| `Entity` as a value | Hierarchy, scene id map, physics, the extraction of the renderer |
| The `World` directly | `App`, the scene spawner, the renderer, plugins |
| `Query` with `With`, `Without`, `Added` | Transform propagation, five systems of physics, one of the renderer |
| `Res`, `ResMut` | Physics |
| `RemovedComponents` | One system of physics |
| `Ref` and stored ticks | One file of the renderer |
| Exclusive systems | Loading the scene, the fly camera |

Not used anywhere: an order between systems (`before`, `after`, `chain`), system sets, run conditions, `Changed`, `Local`, `ParamSet`, named bundles, observers, hooks, required components, reflection, the bits of an entity, and the parallel executor. `Commands` is used by one example and one test.

The schedule is three `Schedule` values in `App` (before startup, startup, each frame), on one thread. Systems run in the order in which they were added. Rendering is not a system: it is a callback that gets the `World` after the systems.

### Where the library shows in the public API

| Crate | Public items that name a type of the library |
|---|---|
| `vibe-core` | 16: `App::add_system` and its two startup forms (`IntoSystemConfigs`), `App::world` and `world_mut`, `Parent(pub Entity)`, `Children(pub Vec<Entity>)`, `propagate_transforms`, the re-export of `World` |
| `vibe-scene` | 17: every function of `SceneSpawner` takes `&mut World`; `EntityIdMap` gives `Entity`; the spawner type of the registry takes `EntityWorldMut` |
| `vibe-engine` | 5, and two re-export blocks: `prelude` (11 names of the library) and `advanced::ecs` (its whole prelude) |
| `vibe-physics` | 26: `Entity` in `PhysicsWorld`, in ray hits and in the three event types; seven systems as public functions |
| `vibe-renderer` | 1: `camera_update_system` |
| `vibe-input`, `vibe-assets` | 0; only derives |

`docs/architecture/ecs.md` says it in its first sentence: the engine uses the library directly, and its documentation applies.

### What a game touches

| | |
|---|---|
| Examples that use no ECS type | 17 of 20. They use `Game`, scene documents and the builder |
| Examples with exclusive systems | 2 (`ssr-demo`, `taa-demo`), two systems each |
| Examples with systems that take parameters, and own components | 1 (`physics-demo`): three systems, three derives. It is the only one that lists the library in its `Cargo.toml` |
| Users of `vibe_engine::advanced::ecs` | None |

A game that derives `Component` has to list the library, with the version of the engine. The derive reads the `Cargo.toml` of the crate that it is used in, looks for a dependency with the name of the library, or for the larger crate of the same project, and writes that path. There is no setting for another path.

### What the engine already owns

`App`, `Plugin`, `Game`, `Time`, `Transform` and `GlobalTransform`, `Name`, the hierarchy (`Parent`, `Children`, and the id forms `EntityId`, `ParentId`, `ChildrenIds`), the id map, the scene document and its builder, the component registry and the spawner, the input resources, `PhysicsWorld`. `Plugin`, the builder and the document name no type of the library in a signature. The editor works on documents only.

### Measured

Version 0.15.4 of the library, release build, one thread, Intel Core i7-9700K. Entities have six components, 124 bytes together. Each number is the best of five runs where a run can be repeated.

| | 10 000 | 100 000 | 1 000 000 |
|---|---|---|---|
| Spawn one by one | 1.7 ms | 14.8 ms | 127 ms |
| Spawn as one batch | 1.0 ms | 9.2 ms | 80 ms |
| Memory of the world, for each entity | 305 B | 245 B | 223 B |
| Iterate, read one component | 0.011 ms | 0.11 ms | 0.86 ms |
| Iterate, write one of two | 0.032 ms | 0.32 ms | 4.0 ms |
| Query for changed, nothing changed | 0.004 ms | 0.043 ms | 0.48 ms |
| Read one component by entity, random order, each | 18 ns | 27 ns | 64 ns |
| Add a table component, each | 184 ns | 174 ns | 200 ns |
| Add a sparse-set component, each | 47 ns | 44 ns | 48 ns |
| Find the entities of one scene of 64, by a value | 0.017 ms | 0.17 ms | 1.7 ms |
| Despawn them, each | 186 ns | 289 ns | 330 ns |

100 000 entities in one table are read in 0.11 ms, in 100 tables in 0.11 ms, and in 10 000 tables in 0.26 ms.

What the numbers say:

- Reading is not the limit. A million entities are read in under a millisecond.
- The query for changed looks at every entity. With nothing changed it still costs half a millisecond for each system that asks, at a million.
- Changing the shape of an entity costs about 200 ns. Putting 50 000 entities of a cell into the world one by one is 6 to 10 ms on the main thread, before any component is read from a file. Removing them is 15 ms.
- A scene of a million entities took 1.3 s to spawn in the study of scenes. The library takes 0.13 s of that. The rest is reading each component from JSON.
- The memory is twice the size of the components.

Not measured: more than one thread (the feature is off), a real frame of a game, and anything against another library. The last needs a written plan first.

### What follows

1. **The engine is coupled today, in its public API and in its documentation.** What the maintainer asks for is a change, not the present state.
2. **The part that has to be hidden is small.** The engine uses perhaps a tenth of the library, and most games use none of it.
3. **The engine does not yet use what an ECS is for.** No order of systems, one thread, no events, a renderer that goes around the systems. Whatever border is chosen, these have to be designed anyway, and they can be designed as the engine's own from the start.
4. **Found on the way, not changed here:** the three event types of physics are never sent or read; `GlobalTransform` is written each frame and the renderer does not read it; `RenderWorld`, `Renderable` and the serializer type of the registry are not used; the renderer relies on the order of a query being the same in two frames; `docs/architecture/ecs.md` says that `ChildrenIds` is always empty, and it is filled since #235.

## 1. What an ECS can do

The whole list, with 119 features, is [ECS Features](../../docs/architecture/ecs-features.md). This section gives the choices behind them and what each costs.

### 1.1 Identity

An entity is a number: an index and a generation, so that a handle to a removed entity is seen as stale (West, C., 2018, RustConf). This number is for the running world only. It is different in every run. What a file, a saved game, a network message or the editor needs is a second, stable id, as a component with an index beside it. The engine has that already (`EntityId`).

For loading on other threads, ids have to be reserved without the world. For putting loaded data into a world without rewriting every reference, each cell or peer gets a range of ids.

### 1.2 Storage

| Storage | Good at | Bad at |
|---|---|---|
| Tables: one table for each set of component types, one column for each type (Copeland & Khoshafian, 1985, SIGMOD; Mertens, 2020, blog series) | Reading many components of many entities | Adding and removing a component: the entity moves to another table. Many sets of types give many small tables |
| Sparse sets: one array for each type (Briggs & Torczon, 1993, ACM LOPLAS; Caini, 2019–2020, blog series) | Adding and removing; a stable order | Reading several types together |
| Both, chosen for each component | | The author has to choose well |

On top of tables, four things matter for large worlds:

- **Blocks of a fixed size.** A table is a list of blocks. A block can carry data of its own (bounds, a version) and can be handed from one world to another whole.
- **A value shared by a block.** All entities of a block have the same value, for example their cell. Removing a cell is then removing blocks.
- **A bit for on and off**, so that a thing is turned off without moving to another table.
- **A list of values on an entity**, without child entities.

The library has tables and sparse sets, and none of the four.

### 1.3 Changing the shape

Adding or removing a component is the dear operation of table storage. What makes it bearable: inserting several components in one move, spawning in batches, changing every entity of a query at once, and buffers of commands that are applied at a fixed point, so that systems can ask for changes while they read. For reproducible runs the commands of parallel systems need a sort key.

### 1.4 Queries

Filters for with, without, optional. A query that remembers which tables match is cheap to run and has a cost when a table is made. Random access by entity is for following a reference and is slow in comparison (64 ns against 0.9 ns here). Beyond that: sorted and grouped queries, access to a whole column for SIMD, queries that are built while the program runs (for tools and scripts), and queries over relations (Mertens, 2022, blog series).

### 1.5 Finding what changed

| Way | Cost |
|---|---|
| A tick for each component of each entity | Memory, a write on every access, and a reader looks at every entity |
| A version for each block or column | Almost free; a reader skips whole blocks; coarse |
| A list of events | Exact; the list has to be read in time |

The library has the first. Version 0.20 adds a tick for a whole column, on request. For a world where most things stand still, the second is what lets the renderer and physics read only what moved.

Removals are a separate problem: the component is gone when the reader looks. The answers are a list of removals for each frame, or a hook.

### 1.6 Relations

Parent and child as two components that are kept equal is the common form, and the engine has it as its own types. More general: any relation from one entity to many, with rules for what happens to the others when one is removed. Relations as part of the table shape give fast queries over a graph and many small tables. Propagating transforms down the tree is the first system that has to scale: in parallel, and without touching trees that did not change.

### 1.7 Systems and their order

A system is a function that states what it reads and writes. From that, a scheduler can run systems in parallel, and can report two systems that touch the same data with no order between them (Gyrling, 2015, GDC, for jobs; Blumofe & Leiserson, 1999, Journal of the ACM, for work stealing). Order is given by constraints, by sets and by a few fixed phases of the frame. A fixed time step is its own schedule that runs zero or more times in a frame (Fiedler, 2004, blog).

The known trouble: behaviour that depends on an order that nobody wrote down, a delay of a frame through chains of deferred changes, and more threads than the work is worth.

### 1.8 Resources, events, reactions

One value of a type for the whole world. Events in two buffers that are swapped each frame. Reactions that run at once when a component is added or removed, which keep indexes right and hide the flow of control. Components that bring other components with them.

### 1.9 Types as data

A registry of types is what scenes, tools and scripts stand on. With it: writing a world to a file, copying an entity with rules for each type, rewriting the entities that a component names when a world is loaded or copied, a snapshot of a world, and the difference of two worlds for undo and live editing. The engine has a registry of its own in the scene crate, by name and with `serde`; ADR-0011 made it the only way a component is read.

A binary form of whole blocks is the fast way to load, and is tied to the build that wrote it. ADR-0011 chose that trade for the runtime form of scenes.

### 1.10 Several worlds

A second world for rendering, filled by a copy step, lets the next frame be simulated while this one is drawn (Tatarchuk et al., 2015, SIGGRAPH course). A private world on a worker thread, which is moved into the main world when it is complete, is how a cell is loaded without stopping the frame. With blocks, the move costs by the number of blocks. Without, it is a spawn for each entity on the main thread.

### 1.11 Scale

- A million entities with 100 bytes of components are 100 MB before any overhead. Ticks for each component can double that for small components.
- The large numbers in published worlds are things that stand still. What moves is a hundred to a thousand times fewer.
- Things far from any player are updated less often or as a group. Sleeping bodies and far cells are turned off.
- Space is cut in two ways: by storage (the cell is part of where the entity is stored, good for what stands still) and by an index beside it (a grid or a tree, good for what moves).

### 1.12 Network and reproducible runs

Sending snapshots and differences needs stable ids and a cheap "changed since" (Fiedler, 2015, blog series; Aldridge, 2011, GDC). Prediction with rollback needs a copy of the predicted state and systems that depend only on the world (Bernier, 2001, GDC; Ford, 2017, GDC). Sending only inputs needs the same order of iteration on every machine (Terrano & Bettner, 2001, GDC), which table storage does not give by itself: the order depends on the history of changes.

### 1.13 Tools

An inspector of entities, counts of tables and memory, the list of systems with their order and time, "why does this entity not match", "who changed this value", and a protocol so that tools run in another process.

### 1.14 How an ECS is shown to the author of a game

| Way | Gives | Costs |
|---|---|---|
| Directly | All of it, and code written by others for the same library | Every change of the library is a change for every game |
| Behind the engine's own types | The library can change or be replaced; the engine decides what a game can do | A second API to design, document and keep; fewer features; code written for the library does not fit |
| Authoring apart from running | Most authors never see the ECS | Every feature exists twice |

The engine is already on the third way for most games: a scene is the authoring form, and 17 of 20 examples stop there.

### 1.15 Where an ECS is weak

Too many tables from state kept as markers. Bugs of order. Trees and user interfaces. Logic that follows references from entity to entity. A few unique objects, where the pattern is overhead (Nystrom, 2014, book). Libraries with a world of their own, such as physics, whose state is kept twice and copied in both directions (Gray, 2020, blog). The engine has the last one today.

## 2. Why the engine has an ECS, and what it takes to use one

### 2.1 Why

No decision record of the engine says why it has an ECS. The library was there from the start, and the code grew beside it.

The reasons for which an ECS is chosen, from the literature:

| # | Reason | Source |
|---|---|---|
| 1 | Many things of the same kind are handled fast, because their data is together and is read in order | Acton, 2014, CppCon; Fabian, 2018, book |
| 2 | A thing of a game is made by putting parts together, not by a tree of classes | Bilas, 2002, GDC; West, M., 2007, blog; Martin, 2007, blog series |
| 3 | The whole state of the game is in one place and in one form, so that files, the editor, saved games and the network can all walk it without knowing each type | Mertens, 2023, blog |
| 4 | Work is spread over cores from what each system says it reads and writes | Gyrling, 2015, GDC |
| 5 | Parts of the engine meet through data, and not by calling each other | Martin, 2007, blog series |

Which of them this engine needs:

- **1 and 3** for the large worlds of ADR-0011: a million things that mostly stand still, loaded and removed in parts, edited, saved.
- **3** for the editor, which today works on files only and cannot look at a running game.
- **5** for how the engine is built: several sessions work on different crates at the same time. Crates that meet only through components and events can change without each other.
- **4** later. One thread is enough for what runs today.
- **2** is what a game author sees, and what scenes already give.

### 2.2 What it takes: six rules

An engine gets these gains only if it is built in a certain way. The survey and the failures it lists (section 1.15) come down to six rules.

| Rule | | What breaks without it |
|---|---|---|
| R1 | **The world is the truth.** The state of the running game is components and resources. A part with a structure of its own (a physics library, the GPU) holds a copy that systems fill, in a stated direction | Two copies that disagree; a save or an editor that sees half |
| R2 | **Work is systems in a schedule.** Everything that happens in a frame is a system in a named phase, with an order. Nothing goes around the schedule | Order that nobody wrote down; no parallel run; no tool can show the frame |
| R3 | **Parts meet through data.** A part reads components and events that another part wrote. It does not call the other part | Crates that cannot change alone |
| R4 | **A reader reads what changed.** The cost of a frame follows what moved, not what exists | A large world that stands still costs as much as one that moves |
| R5 | **Many alike things are rows, and their shape changes seldom.** State that flips often is a value or a bit, not a component that comes and goes. Loading and removing is done in batches | Many small tables; moves on every flip |
| R6 | **Types are data.** One registry knows every component type: its name, how it is read, written, copied. Files, tools and the network use the registry | Each of them keeps its own list of types |

What the rules do not say: that everything is an entity. The passes of the renderer, the solver of physics, the bytes of an asset and the layout of a user interface keep structures of their own. The rules are about where the truth is and where parts meet.

### 2.3 Each part of the engine against the rules

Lines are the source lines of the crate.

| Part | Lines | Today | Rules not met |
|---|---|---|---|
| The frame (`vibe-core`) | 1 800 | Time and input are written by the window loop, outside the schedule. One schedule with no phases and no order. The renderer is a callback after it | R2 |
| Transforms and hierarchy | | One system computes the world transform of every entity, every frame. The renderer does not read the result: it walks the parents again by itself | R1, R3, R4 |
| Scenes (`vibe-scene`) | 2 500 | Document to world, through the registry. There is no way from the world back to a document: the type for it exists and is not used. Spawned entity by entity | R6 in one direction; R5 |
| Physics (`vibe-physics`) | 2 000 | A physics library with its own world. Seven systems that copy to and from it exist as functions, and the plugin adds none. Three event types that nothing sends. No fixed step | R2, R3 |
| Renderer (`vibe-renderer`, and `render/` of `vibe-engine`) | 32 300 | Meets the world in one function, called from the callback. It builds its queries again each frame, reads every mesh each frame, compares ticks by hand in one file, and relies on a query giving the same order in two frames. A render world type exists and is not used | R2, R4 |
| Input (`vibe-input`) | 1 500 | Four resources, written by the window loop | R2 |
| Assets (`vibe-assets`) | 12 600 | Typed handles and a store for each type exist. A mesh component names its file by a string and not by a handle; whether an asset is loaded is not something a system can ask about an entity | R3 |
| Audio (`vibe-audio`) | 31 | Nothing | |
| User interface (`vibe-ui`) | 17 300 | A tree of its own. No ECS | Open question, below |
| Editor (`vibe-editor`) | 16 800 | Works on scene documents, with a renderer of its own. It has no world, so it cannot show a running game | R1, R6 |
| A game | | `Game`, scenes, and systems for the few that write them. No states of a game, no events, no fixed step, no order | R2 |

In one sentence: the engine has an ECS as a container for the scene, and each large part works beside it.

The user interface is a real question, not only a gap. Trees with ordered children and reactions to single nodes are where an ECS is weak (section 1.15). A user interface for tools and one for a game are also different needs. This study does not answer it.

### 2.4 What a frame would be

| Phase | What runs | Today |
|---|---|---|
| Start of frame | Time, input, events of the window | In the window loop |
| Fixed steps, zero or more | Physics; game logic that needs a fixed rate | Missing |
| Update | Game logic | The one schedule |
| After update | Transforms, bounds, what is visible | In the one schedule, with no order |
| Copy for the renderer | What changed, into lists or a world of the renderer | A function in the callback, reading everything |
| Draw | The render graph | The callback |

The names of the phases are to be chosen (section 8). What matters is that each is a place in the schedule, that a system says which one it is in, and that a tool can list them.

### 2.5 Result

The engine needs a stated purpose for its ECS and the six rules as the measure for every part. No part has to be rewritten for that at once. Each part gets its own study and decision, in an order that follows what blocks what:

| # | Work | Unblocks |
|---|---|---|
| 1 | The frame: phases, order, a fixed step, events; time and input inside the schedule | Everything below; REQ-PHYS-001, REQ-PHYS-003 |
| 2 | The border to the library (section 5) | A public API that is the engine's |
| 3 | Transforms: computed once, only for what changed, and read by every part | A large world that stands still |
| 4 | Physics on systems, events and the fixed step | Games with physics from a scene |
| 5 | The renderer: the copy step as a phase that reads changes | Done with the rendering work |
| 6 | Assets: handles in components, loading state as data | Scenes that load without stopping the frame |
| 7 | World to document, through the registry | Saved games; an editor that sees a running game |
| 8 | User interface, editor, audio | Their own studies |

Items 1 and 2 come first and do not depend on each other. Step 1 of ADR-0011 comes after the second part of item 2.

## 3. What the plans of the engine ask of the ECS

| Plan | Needs | In the library, 0.15 |
|---|---|---|
| Scene in scene, several scenes (step 1 of ADR-0011) | Stable ids; an entity knows its scene; removing a scene | Engine code. Removing by a value is a scan: 1.7 ms to find at a million |
| Runtime scenes (step 2) | A registry of types that also encodes | Engine code |
| A world in cells (step 3) | Ids reserved on other threads; batch spawn; removing in bulk; best: moving blocks | Batch spawn only. The rest came later (0.19, 0.20) or is in no version |
| A large world that mostly stands still | Reading only what changed | No. Every reader looks at every entity |
| Physics | An order between systems; a fixed step; events | Order and events: yes, not used. The fixed step is engine code |
| Rendering beside simulation | A copy step into a world or lists of the renderer | Engine code |
| More than one core | The parallel executor | Yes, as a feature that is off |
| The editor | An inspector over the registry; play mode from a copy of the world | Engine code |

Two things follow. Most of what the plans need is code of the engine whatever library is under it. And the two things that only storage can give, moving blocks and a version for each block, are in no version of the library.

## 4. The library

| | |
|---|---|
| Licence | MIT or Apache-2.0 |
| Version in the engine | 0.15.4, of November 2024 |
| Newest version | 0.20, of October 2026: five releases later |
| Pace | A release every 3.5 to 5 months, each with breaking changes |

Each release has a migration guide. The entries about the ECS, counted from the guides: 55 for 0.16, about 43 for 0.17, about 20 for 0.18, about 26 for 0.19, about 14 for 0.20. The later counts are a judgement from titles. Some of the changes go deep: the hierarchy components were renamed and rebuilt (0.16), the event trait was split in three (0.17), the `Component` trait got a required item (0.16), and a resource became a component (0.19).

What the versions after 0.15 added, of the feature list: relations from one to many, copying an entity, turning an entity off, components that cannot be changed in place, systems that return errors, a build without the standard library (0.16); a filter for spawned entities, propagation of a component down a tree (0.17); removing systems (0.18); ids reserved from any thread, resources as components, access to a whole column (0.19); a tick for a column, removing by a filter, a seeded random order for tests (0.20).

Source: the release notes and migration guides of the project, read on 2026-12-07.

An engine that shows the types of the library gets each of these as a breaking change of its own API. An engine that stays on an old version to avoid that, as this one does, does not get the features.

## 5. The border

### Candidates

**A. As today.** The types of the library are the API of the engine.

**B. One door, the same types.** One module of `vibe-core` is the only place that names the library. Every other crate and every game takes its ECS names from that module. The engine gives its own way to declare a component and a resource. The types behind the names are still those of the library.

**C. Types of the engine.** As B, and what crosses the public API is a type that the engine defines: its entity, its world with a closed list of operations, its query and its other system parameters. The library is a private dependency of `vibe-core`.

**D. An ECS of the engine.** No library.

### Two trials

Both in a scratch workspace with an "engine" crate and a "game" crate. The game does not name the library in its `Cargo.toml` or in its source.

| Trial | What the game does | Result |
|---|---|---|
| For B | Declares a component and a resource with a macro of the engine, writes a system with `Query`, `Res` taken from the engine, runs a frame | Works. The macro writes the three lines of the trait by hand, through a hidden re-export |
| For C | A system takes the engine's own `Query` type and asks for the engine's own `Entity` type | Works. Reading a million entities takes 0.89 ms through the engine's types and 0.88 to 0.91 ms through the library's: no difference |

What the trial for C needed: a struct around the library's query, which the library's own derive turns into a system parameter, and a struct around the library's entity with 8 `unsafe` lines that hand every call to the library. It did not cover `Commands`, resources, filters or the world, and it shows that the way works, not what all of it costs.

A limit that both trials share: the item of a query for `&mut T` is the library's change-detecting wrapper. A game seldom names it, but it is in error messages.

### Compared

| | A | B | C | D |
|---|---|---|---|---|
| A game names the library | In `Cargo.toml` and in source | No | No | There is none |
| A game holds an entity of the library | Yes | Yes, under the engine's name | No | No |
| A breaking release of the library breaks games | Yes | Often: the types are the same | Only if the engine lets it | |
| The engine decides what a game can do | No | By what it exports | Yes | Yes |
| The library can be replaced | A rewrite of every crate and game | A rewrite of every system | A rewrite inside `vibe-core` | |
| Storage for large worlds (blocks, versions) | Not in the library | Not in the library | Not in the library; can come later behind the border | To be built |
| Work now | None | Small: one module, one macro crate, imports in 7 crates | Medium: also the public signatures of core, scene and physics (about 60 items), and a world type | Large, and a long time before it is as good as the library |
| Risk | The engine cannot upgrade without breaking everything | The name is hidden and the coupling stays | A second API to keep; `unsafe` lines that follow the library | The engine stops for an ECS |

### Result

**C, reached through B**, and D left open behind it.

- B alone does not do what was asked. A game would still hold entities of the library under another name.
- C is what was asked, and it costs less than it would in most engines, because the engine uses so little of the library and so few games write systems.
- B is the first half of C. It can be merged alone and nothing in it is undone.
- D is not needed for anything planned before step 3 of ADR-0011. With C in place it becomes a change inside one crate, to be decided then from measurements, with a written plan for the comparison.

## 6. What changes for the border

| # | What | When |
|---|---|---|
| 1 | One module, `vibe_core::ecs` (shown as `vibe_engine::ecs`), is the only code that names the library. A check in CI fails when another file does | First |
| 2 | The engine's own way to declare a component and a resource. No game and no example lists the library | First |
| 3 | The engine's `Entity` type in every public signature: hierarchy, id map, physics, ray hits, events | Second |
| 4 | The engine's world type with a closed list of operations. `App::world` gives that. The scene spawner and the registry take that | Second |
| 5 | The engine's system parameters: query, filters, resources, commands, events. A system is added with an order, in phases that the engine names | Third |
| 6 | The library is upgraded, in its own issue, after 4. The cost is then inside `vibe-core` | After the second |
| 7 | What the library lacks for large worlds (ids for threads, bulk load and removal, versions) is designed with step 3 of ADR-0011, behind the border | Later |

What is exported is a closed list, and it grows by a requirement, not by a re-export.

`vibe_engine::advanced::ecs`, the whole prelude of the library, has no user and is removed with the first step.

### The order with the work on scenes

Step 1 of ADR-0011 (#245) adds public API over the ECS: a handle for a scene, a component that names an entity, a spawner that takes a world. If it is written first, it is written against the types of the library and changed again. The first and second parts of the border come before it. The requirements of #245 name behaviour and not types, so they do not change.

### What it touches of other work

The second part changes signatures in `vibe-physics` and the extraction code in `vibe-engine/src/render`. The rendering work has open issues on the second (#217, #228). It is done in agreement with that work, and in pull requests that do not overlap.

## 7. Not done in this study

- No comparison of speed with another library. That needs a written and accepted plan.
- No measurement with more than one thread.
- The trial for C did not cover commands, filters, resources and the world.
- The sources of section 1 were not read again for this study, except the release notes and the source of the derive of the library. The attributions are from the survey.
- No design of the phases of a frame and of the order of systems. It is its own piece of work, with physics (REQ-PHYS-001, REQ-PHYS-003).
- No decision on replacing the library.

## 8. Names

The maintainer asks that the engine's own names are looked at again: some are the names of a product. The example given was "prefab".

### Rule proposed

1. A name says what the thing is, in plain words.
2. A word that one product made up is not used, even when many people know it.
3. A word of the field, used in papers and textbooks, is fine: entity, component, system, scene, mesh, material, level of detail.
4. One glossary page says what each word of the engine means. A new word goes there first.

### Words found

Counted in `docs`, `devlog/research`, the source of the crates and the examples.

| Word | Where | From | Proposed |
|---|---|---|---|
| prefab | 6 documents; in code `AssetTypeId::Prefab` and the `.vmeta` kind `prefab` in `vibe-assets` | A product | No word of its own. It is a scene, and "an instance of a scene" (REQ-SCENE-018 already says this). The asset kind goes; its number in the pack format stays reserved |
| cook, cooked | The study of scenes; in code `cooked_dir`, `.vibe/Cooked/` in `vibe-assets` (18 lines) | A product | "build", "built": the build step, built data, `.vibe/built/` |
| streaming source | ADR-0011, Scene Features, the study of scenes | A product | To be chosen: "load centre", or "point of interest" |
| spawn, despawn | Everywhere (59 and 13 files) | The field, and the library | Keep |
| entity, component, system, resource, query, world | Everywhere | The field | Keep |
| archetype | ECS Features | The field (Mertens, 2020, blog series) | Keep, in documents only |
| viewport, gizmo, inspector | The editor | Tools in general | Keep |

Words that looked like matches and are not: "lumen" is the unit of light; "actor", "pawn" and "DOTS" matched inside other words.

### Names taken from the project of the library

The engine's API has the shape and the words of the project that the library belongs to: `App`, `Plugin`, `add_plugin`, `DefaultPlugins`, `MinimalPlugins`, `GlobalTransform`, `Commands`, `Res`, `ResMut`, the startup schedule and the one before it, `prelude`. Some are plain words (`App`, `Plugin`, `Transform`, `Parent`). Some are that project's own (`DefaultPlugins`, `MinimalPlugins`, `GlobalTransform`, `Res`).

Parts 2 and 3 of the border give the engine its own types for most of these, so that is when their names are chosen. Proposed: the names are part of the design of each part, and are listed in its pull request as choices for the maintainer.

### Not done

No name was changed by this study, except that the new feature list does not use "prefab". The changes in `vibe-assets` and in the merged documents are their own issue, after the rule is accepted.

## Sources

Papers [P], talks [T], articles, books and documentation [A].

- Acton, 2014, CppCon [T]
- Aldridge, 2011, GDC [T]
- Bernier, 2001, GDC [P]
- Bilas, 2002, GDC [T]
- Blumofe & Leiserson, 1999, Journal of the ACM [P]
- Briggs & Torczon, 1993, ACM LOPLAS [P]
- Caini, 2019–2020, blog series [A]
- Copeland & Khoshafian, 1985, SIGMOD [P]
- Fabian, 2018, book [A]
- Fiedler, 2004, blog [A]
- Fiedler, 2015, blog series [A]
- Ford, 2017, GDC [T]
- Gray, 2020, blog [A]
- Gyrling, 2015, GDC [T]
- Martin, 2007, blog series [A]
- Mertens, 2020, blog series [A]
- Mertens, 2022, blog series [A]
- Mertens, 2023, blog [A]
- Nystrom, 2014, book [A]
- Tatarchuk et al., 2015, SIGGRAPH course [T]
- Terrano & Bettner, 2001, GDC [P]
- West, C., 2018, RustConf [T]
- West, M., 2007, blog [A]
- The ECS library: release notes and migration guides of versions 0.15 to 0.20, and the source of its derive macros at version 0.15.0 [A]
