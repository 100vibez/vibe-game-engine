# ECS Features

All features and functions of an entity component system that we know of, and for each: whether the library under the engine has it, and whether the engine uses it.

The list was made for the [study of the ECS](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-ecs.md), from published talks, papers and documentation. It shows **what exists**. What Vibe builds, and where the border to the library is, is decided in [ADR-0012](../decisions/ADR-0012-ecs-border.md).

Last compared with the code: 2026-12-09. For the upgrade of the library from 0.15 to 0.20 on 2026-12-14, the rows that named a later version were read again in the code of each release: twenty rows changed. The other rows of the column are as they were compared at 0.15.

## How to read it

| Column | Meaning |
|---|---|
| **Library** | Version 0.20.1 of the ECS library, the version that the engine builds with. "Since" and a version mark a feature that came with the upgrade from 0.15 |
| **Engine** | Whether the engine uses the feature, or has it by code of its own |
| **Matters for** | The work that needs it, where one is known. Empty does not mean that it is not useful |

| Sign | Meaning |
|---|---|
| ✅&nbsp;Yes | It is there and works |
| 🟡&nbsp;Partly | With a limit that matters |
| ❌&nbsp;No | Missing, or there and without effect |

What each feature costs is in the study, section 1.

| Feature | What it gives | Library | Engine | Matters for |
|---|---|---|---|---|
| Index + generation handle | O(1) lookup, stale-handle detection | ✅&nbsp;Yes | ✅&nbsp;Yes. Every entity |  |
| 64-bit ids (32+32) | No practical wrap, 4 billion slots | ✅&nbsp;Yes | ✅&nbsp;Yes |  |
| Id recycling policy (LIFO/FIFO, delay) | Dense index space | 🟡&nbsp;Partly. Free ids are used again; the policy is not chosen | ❌&nbsp;No |  |
| Reserved ids (atomic, any system) | Parallel/deferred creation with real ids | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Remote reservation (no world access) | Loader threads allocate ids | ✅&nbsp;Yes. Since 0.19 | ❌&nbsp;No | Loading on worker threads (step 3 of ADR-0011) |
| Stable/persistent id component + index | Saves, scenes, network, editor refs | ❌&nbsp;No | ✅&nbsp;Yes. `EntityId` and the id map of the scene crate. Engine code, not the library | Scenes, saved games, the editor |
| Id ranges per world/cell/peer | Merge without remap; prediction ids | ❌&nbsp;No | ❌&nbsp;No | Loading a world in parts |
| Entity relocation between worlds | Streaming, staging | ❌&nbsp;No | ❌&nbsp;No | Loading a world in parts |
| Components/systems/resources as entities | One mechanism for metadata | 🟡&nbsp;Partly. Resources are on entities since 0.19; components have ids and are not entities | ❌&nbsp;No |  |
| Entity names/paths | Tools, lookup by name | ❌&nbsp;No | 🟡&nbsp;Partly. `Name` is a component; nothing looks an entity up by it |  |
| Archetype tables (SoA) | Fast multi-component iteration | ✅&nbsp;Yes | ✅&nbsp;Yes. Every component is in a table |  |
| Fixed-size chunks | Stable allocs, per-chunk metadata, chunk moves | ❌&nbsp;No | ❌&nbsp;No | Moving loaded data into the world by blocks |
| Sparse-set storage | O(1) add/remove, stable order | ✅&nbsp;Yes | ❌&nbsp;No. No component asks for it |  |
| Per-component storage choice | Fit storage to usage | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Non-fragmenting sparse components | No archetype growth | ❌&nbsp;No | ❌&nbsp;No |  |
| Owning groups over sparse sets | Table-like speed for one combination | ❌&nbsp;No | ❌&nbsp;No |  |
| Bitset membership joins | Simple, flexible containers | ❌&nbsp;No | ❌&nbsp;No |  |
| Tag components | Free filters | ✅&nbsp;Yes | ✅&nbsp;Yes. Markers in filters |  |
| Shared (per-chunk value) components | Grouping/filter by value | ❌&nbsp;No | ❌&nbsp;No |  |
| Chunk components | Whole-chunk tests (bounds, LOD) | ❌&nbsp;No | ❌&nbsp;No |  |
| Enableable components | Toggle without structural change, in jobs | ❌&nbsp;No | ❌&nbsp;No | Turning a thing off without moving it |
| Runtime-defined components | Scripting, mods, editor types | ✅&nbsp;Yes | ❌&nbsp;No | Scripts and types of a game that are not known when the engine is built |
| Per-entity dynamic buffers | Lists without child entities | ❌&nbsp;No | ❌&nbsp;No |  |
| Blob/asset references | Shared immutable data | ❌&nbsp;No | ❌&nbsp;No |  |
| Immutable components | Every change observable | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No |  |
| Pointer-stable storage option | External references to components | ❌&nbsp;No | ❌&nbsp;No |  |
| Archetype graph with cached edges | O(1) destination lookup | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Bundle insert/remove (one move) | Avoids N intermediate archetypes | ✅&nbsp;Yes | ✅&nbsp;Yes. The scene spawner inserts seven components in one move |  |
| Batch spawn | Bulk column writes | ✅&nbsp;Yes | ❌&nbsp;No. A scene is spawned entity by entity | Loading a cell in one frame |
| Batch add/remove by query; whole-chunk retag | Orders of magnitude cheaper | ❌&nbsp;No | ❌&nbsp;No | Loading and removing a cell |
| Bulk despawn by filter | Fast unload | ✅&nbsp;Yes. Since 0.20 | ❌&nbsp;No | Removing a cell |
| Command buffers | Safe changes during iteration | ✅&nbsp;Yes | 🟡&nbsp;Partly. One example and one test use commands |  |
| Automatic sync-point insertion | Minimal serial sections | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Parallel command recording | Commands from jobs | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Sort keys for deterministic playback | Reproducibility | ❌&nbsp;No | ❌&nbsp;No |  |
| Delayed/timed commands | Simple timers | ❌&nbsp;No. Since 0.19 in another crate of the library's family, which the engine does not use | ❌&nbsp;No |  |
| Empty-archetype cleanup | Bounded metadata | ❌&nbsp;No | ❌&nbsp;No |  |
| With/without/any/optional filters | Archetype-level matching | ✅&nbsp;Yes | ✅&nbsp;Yes. `With`, `Without` |  |
| Cached queries | Iteration independent of archetype count | ✅&nbsp;Yes | 🟡&nbsp;Partly. Systems have cached queries. The renderer builds its queries again each frame |  |
| Uncached queries | No standing cost | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Chunk/column-slice iteration | SIMD, early-out | ✅&nbsp;Yes. Since 0.19 | ❌&nbsp;No |  |
| Random access by entity | Reference following | ✅&nbsp;Yes | ✅&nbsp;Yes |  |
| Multi-entity disjoint access | Safe pair interactions | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Sorted queries | Ordered processing | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Group-by | Per-cell/per-depth iteration | ❌&nbsp;No | ❌&nbsp;No |  |
| Change filters | Skip unchanged | ❌&nbsp;No | ❌&nbsp;No |  |
| Pair/relationship terms, wildcards | Graph filters in queries | ❌&nbsp;No | ❌&nbsp;No |  |
| Variables/joins (rule engine) | Declarative graph queries | ❌&nbsp;No | ❌&nbsp;No |  |
| Traversal terms (self/up/cascade) | Inherited data, ordered hierarchies | ❌&nbsp;No | ❌&nbsp;No |  |
| Runtime query builder / DSL | Tools, scripts | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Query transmute/lens | Reusable helpers | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Default query filters (hide disabled) | Uniform disabling | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No |  |
| Per-entity ticks (added/changed) | Fine-grained, no clear pass | ✅&nbsp;Yes | ✅&nbsp;Yes. `Changed` in the transform system and in physics, `Added` in physics; ticks read by hand in one file of the renderer |  |
| Per-chunk/column versions | Near-free, skip whole chunks | ❌&nbsp;No | ❌&nbsp;No | Reading only what changed, at a million entities |
| Summary tick per column (opt-in) | Skip unchanged columns | ✅&nbsp;Yes. Since 0.20 | ❌&nbsp;No | The same |
| Removal detection (event list/hook) | React to removals | ✅&nbsp;Yes | ✅&nbsp;Yes. `RemovedComponents` in the transform system and in physics |  |
| Cleanup components | External resource release | ❌&nbsp;No | ❌&nbsp;No |  |
| Bypass/set-if-changed helpers | Fewer false positives | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Change source tracking | "Who changed it" | 🟡&nbsp;Partly. An optional feature of the build | ❌&nbsp;No |  |
| Spawn tick / spawned filter | Detect new entities | ✅&nbsp;Yes. Since 0.17 | ❌&nbsp;No |  |
| Parent/child components kept in sync | Hierarchy | ❌&nbsp;No. In another crate of the same project, which the engine does not use | ✅&nbsp;Yes. `Parent` and `Children` of the engine, and the id forms |  |
| General relationship + target collection | Any one-to-many graph | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No |  |
| First-class pairs in archetype | Indexed graph queries | ❌&nbsp;No | ❌&nbsp;No |  |
| Cleanup policies (remove/cascade/forbid) | Referential integrity | 🟡&nbsp;Partly. Since 0.16: removing the target removes what points to it, where a relationship asks for it | ❌&nbsp;No |  |
| Ordered children | UI, determinism | ❌&nbsp;No. With the hierarchy crate | 🟡&nbsp;Partly. The order of the list, not kept by any rule |  |
| Transform propagation (parallel, skip static) | Scales to large static scenes | ❌&nbsp;No | 🟡&nbsp;Partly. One system in the phase `Derive`, on one thread, that computes only what changed; the renderer reads its result (REQ-CORE-016) | A large scene that mostly stands still |
| Component propagation down a hierarchy | Inherited settings | ✅&nbsp;Yes. Since 0.17 | ❌&nbsp;No |  |
| A scene that takes its data from another (is-a) | Shared data across instances | ❌&nbsp;No | ❌&nbsp;No |  |
| Many-to-many | General graphs | ❌&nbsp;No | ❌&nbsp;No |  |
| Systems with declared access | Basis for scheduling and tools | ✅&nbsp;Yes | ✅&nbsp;Yes |  |
| Automatic parallel execution | Multi-core use | 🟡&nbsp;Partly. The feature `multi_threaded`; it is off in the build of the engine | ❌&nbsp;No | More than one core |
| Ordering constraints, sets, phases | Explicit order | ✅&nbsp;Yes | ✅&nbsp;Yes. Six phases, and `before`, `after`, `chain` and groups of `SystemOrder` (REQ-CORE-010, REQ-CORE-011, REQ-CORE-015) |  |
| Weak (conflict-only) ordering | Order without lost parallelism | ✅&nbsp;Yes. Since 0.20 | ❌&nbsp;No |  |
| Run conditions | Skip work | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Fixed-timestep schedule | Stable physics, determinism | ❌&nbsp;No. In another crate of the same project | ✅&nbsp;Yes. The phase `FixedStep` of the engine, with its own rate (REQ-CORE-002); physics runs in it (REQ-PHYS-003) |  |
| Exclusive systems | Whole-world operations | ✅&nbsp;Yes | ✅&nbsp;Yes. Loading the scene, the fly camera |  |
| One-shot systems | Callbacks with ECS access | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Work-stealing job pool | Load balancing | ❌&nbsp;No | ❌&nbsp;No |  |
| Chunk-level parallel for-each | Data parallelism | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Main-thread pinning | Platform handles | ✅&nbsp;Yes. Data that is not `Send` | ❌&nbsp;No |  |
| Ambiguity detection | Finds order bugs | ✅&nbsp;Yes | ✅&nbsp;Yes. `App::check_order` and `App::unordered_systems`; a test keeps the systems of the engine free of them |  |
| Deterministic/single-thread executor; seeded shuffle | Reproducibility, tests | ✅&nbsp;Yes. A single-thread executor; a seeded shuffle since 0.20 | ✅&nbsp;Yes. One thread; the order comes from the stated orders, not from the order of adding |  |
| Add/remove systems at run time | Plugins, hot reload | ✅&nbsp;Yes. Since 0.18 | ❌&nbsp;No |  |
| States and state-scoped entities | Game-mode structure | ❌&nbsp;No. In another crate of the same project | ❌&nbsp;No |  |
| Resources (singletons) | Global data with access tracking | ✅&nbsp;Yes | ✅&nbsp;Yes. 27 resource types |  |
| Resources stored as entities | Uniform hooks/reflection | ✅&nbsp;Yes. Since 0.19 | ❌&nbsp;No. The world of the engine keeps these entities out of the queries and out of the count of entities |  |
| Buffered messages (double buffer) | Batched, cheap | ✅&nbsp;Yes | ✅&nbsp;Yes. `App::add_event` (REQ-CORE-012); `WindowReport`, and the collision events of physics (REQ-PHYS-014) |  |
| Observers / triggers | Immediate, targeted reactions | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Event propagation (bubbling) | UI/picking | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Component hooks | Invariants, indexes | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Required components | Fewer incomplete entities | ✅&nbsp;Yes | ❌&nbsp;No |  |
| Bundles/templates | Spawn ergonomics | ✅&nbsp;Yes | 🟡&nbsp;Partly. Tuples; no named bundle |  |
| Error handling in systems (fallible) | No panics for missing data | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No |  |
| Type registry (auto-registration) | Scenes, tools, scripts | 🟡&nbsp;Partly. The reflection crate is compiled in; registration is by hand | 🟡&nbsp;Partly. The component registry of the scene crate, by name, with `serde` |  |
| Reflective world serialisation | Version-tolerant scenes | ❌&nbsp;No. In another crate of the same project | 🟡&nbsp;Partly. Scenes are written from documents, not from the world |  |
| Binary chunk serialisation | Fast, off-thread loads | ❌&nbsp;No | ❌&nbsp;No | The runtime form of scenes (step 2 of ADR-0011) |
| Entity reference remapping | Correct load/clone/merge | ✅&nbsp;Yes | ✅&nbsp;Yes, when a scene is spawned: `parent`, and a field of the type `EntityRef` of `vibe-scene` (REQ-SCENE-022). No copy or merge of a running world | REQ-SCENE-022 |
| Entity cloning with policies | Many copies of one scene, duplication | ✅&nbsp;Yes. Since 0.16 | 🟡&nbsp;Partly. A scene is spawned any number of times as an instance (`SceneSpawner::spawn_instance`). No copy of an entity of a running world | REQ-SCENE-024 |
| World clone/snapshot | Rollback, play mode | ❌&nbsp;No | ❌&nbsp;No | Play mode in the editor, rollback |
| World diff/patch | Live link, undo, net deltas | ❌&nbsp;No | ❌&nbsp;No | Undo, live editing |
| Changes of an instance of a scene, also nested | Editor workflows | ❌&nbsp;No | ✅&nbsp;Yes, in the scene format: `overrides` of an instance (REQ-SCENE-018, REQ-SCENE-020). The editor does not edit them | REQ-SCENE-018, REQ-SCENE-020 |
| Hot reload of systems | Iteration speed | 🟡&nbsp;Partly. Since 0.17, behind a feature of the library that the build does not turn on | ❌&nbsp;No |  |
| Multiple worlds | Isolation | ✅&nbsp;Yes | 🟡&nbsp;Partly. Tests make worlds; a game has one |  |
| Extraction to a render world (retained) | Parallel sim/render, O(changed) sync | ❌&nbsp;No. In the render crate of the same project | ❌&nbsp;No. The renderer reads the one world in a callback after the systems | Rendering while the next frame is simulated |
| Off-thread staging world + chunk move | Stall-free streaming | ❌&nbsp;No | ❌&nbsp;No | Loading a cell without stopping the frame |
| Bulk unload by shared cell key | Cheap unload | ❌&nbsp;No | ❌&nbsp;No | Removing a cell |
| Simulation LOD / time-slicing | Bounded cost per frame | ❌&nbsp;No | ❌&nbsp;No | A large world with a bounded cost in a frame |
| Disabled entities | Sleep, pooling, templates kept in the world | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No. A scene entity has `enabled`; nothing reads it as a rule of queries | Far cells, sleeping bodies |
| Large-world coordinates | Precision | ❌&nbsp;No | ❌&nbsp;No. `f32`; its own decision in ADR-0011 | A world larger than some kilometres |
| Replicated-component snapshots + deltas | State sync | ❌&nbsp;No | ❌&nbsp;No |  |
| Predicted-state history + re-simulation | Rollback | ❌&nbsp;No | ❌&nbsp;No |  |
| Deterministic iteration and playback | Lockstep, replays | ❌&nbsp;No | ❌&nbsp;No |  |
| Inspector, statistics, schedule graph | Debuggability | ❌&nbsp;No | ❌&nbsp;No | The editor and debugging |
| Query explain | Diagnose non-matches | ❌&nbsp;No | ❌&nbsp;No |  |
| Remote protocol | Out-of-process tools | ❌&nbsp;No. In another crate of the same project | ❌&nbsp;No |  |
| Profiling spans per system | Performance work | ❌&nbsp;No | ❌&nbsp;No |  |
| Derive macros with overridable crate path | Re-export under another name | ❌&nbsp;No. The path is read from the `Cargo.toml` of the game; see the study | ❌&nbsp;No | A game that does not name the library (ADR-0012) |
| C ABI / untyped access | Bindings, plugins | ❌&nbsp;No | ❌&nbsp;No |  |
| `no_std` / embeddable core | Use outside the engine | ✅&nbsp;Yes. Since 0.16 | ❌&nbsp;No |  |

## Count

| | ✅&nbsp;Yes | 🟡&nbsp;Partly | ❌&nbsp;No |
|---|---|---|---|
| The library, 0.20.1 | 59 | 7 | 53 |
| The engine | 19 | 10 | 90 |

Of 119 features. A feature that the library has and the engine does not use costs nothing to start using. A feature that the library does not have is built in the engine, comes with a later version of the library, or is left out.
