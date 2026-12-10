# ADR-0012: The running game is the ECS world, every part of the engine works through it, and the library under it is private

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-06: the pull request that added this record (#247) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-07 |
| Serves | The requirements that this record asks for |

## Context

The engine has had an ECS from the start, the library `bevy_ecs`, and no record says why. The study `devlog/research/study-ecs.md` found three things.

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

8. **The library is named in one module.** `vibe_core::ecs` is the only code of the workspace that names it, and only `vibe-core` lists it as a dependency. A check in CI fails when another file or manifest does.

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
| 4 | Physics on systems, events and the fixed step | 1 | Done (#302, #311). Drawing the pose between two fixed steps is open (#322) |
| 5 | The renderer: the copy step as a phase that reads changes | 1, 3; with the rendering work | Not started |
| 6 | Assets: handles in components, loading state as data | | Study done (#327). Decided in [ADR-0013](ADR-0013-assets.md); lines 1 to 4 of its order of work are done, but for one part of a criterion each of REQ-ASSET-005 and REQ-ASSET-008. Of line 5, reading and decoding off the main thread are done; the copies of the renderer are not |
| 7 | World to document, through the registry | 2b | Not started |
| 8 | User interface, editor, audio: their own studies | | Not started |
| Apart | The glossary, and the words "prefab", "cook" and "streaming source" | | Done (#254) |
| Apart | The upgrade of the library | 2b | Not started |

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
