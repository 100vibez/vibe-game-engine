# ADR-0013: A game names an asset by text, the engine derives a handle, and loading is a system

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-10: the pull request that added this record (#347) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-10 |
| Serves | REQ-ASSET-001 to REQ-ASSET-011 |

## Context

ADR-0012 gives rules for every part of the engine and an order of work. Line 6 of that order is the assets. The study `devlog/research/study-assets.md` looked at them and found this:

- **A game names a file by text.** `Mesh`, `Material` and `Skybox` hold paths. The engine reads a path against the working directory of the process.
- **Loading is a side effect of drawing.** The renderer reads, decodes and uploads a file the first time an entity that names it is drawn, inside the system of the phase `Draw`. The frame waits.
- **Only the renderer knows what is loaded.** The loaded data is in maps of the renderer, with the path text as key. A game cannot ask whether an asset is loaded or failed. Physics cannot use the mesh of a model.
- **Nothing is freed** while the program runs.
- **One file can be read twice**: a model that is used with and without a `Material`, a picture that a model and a `Material` both name, and one path in two spellings.
- **Finished parts are not used.** `vibe-assets` has handles, a store with load states, packs, GUIDs and a registry. `vibe-renderer` has a second set of handle types. Nothing uses them at run time.

Three plans wait for this step: scenes that load without stopping the frame (ADR-0011, step 3), a running game that removes scenes and gets memory back (REQ-SCENE-025), and colliders made from the mesh of a model.

The study asked four questions. On 2026-12-09 the maintainer left them to the session that wrote the study, and accepted its answers by merging the study (#327). Decisions 1, 3, 9 and the rule under the order of work are those answers.

## Decision

### Names

1. **A game names an asset by text, in the component that it writes.** `Mesh`, `Material` and `Skybox` keep their fields. The text form of a component does not change, so scene files and the way from the world back to a document (step 7 of ADR-0012) do not change.

2. **One name is one asset.** A name is brought to one spelling. One table maps each name to a handle. The same table later takes names with a GUID, so that packs need no second mechanism.

3. **A name is read against the asset root.** The root is a folder that the game names when it starts. When the game names none, the root is the working directory, as today. A tool that opens a project sets the root to the folder of the project.

### Handles and data

4. **The engine derives a handle component.** For each component that names assets, a system writes a second component with the handles, when the first is added or changed. This is the pattern of `Transform` and `GlobalTransform`. A handle is a small value that can be copied.

5. **One store for each kind of asset holds the loaded data and its state.** The store is a resource. The renderer keeps its copies on the GPU by handle, and builds them from the store. Physics and audio read the same store.

6. **A file is read once**, whatever uses it.

### Loading

7. **Loading is a system in a phase**, not a part of drawing.

8. **Reading and decoding run off the main thread.** Finished assets enter the store at one point of the frame, within a budget of time.

9. **An asset may appear later than the entity that names it.** There is no setting that makes the engine wait. A game that wants to wait reads the state. A setting is added only when a game needs one.

### State

10. **The state of an asset is data.** The store answers for a handle: loading, loaded or failed. An event says when an asset becomes loaded or fails. A derived component marks each entity that still waits for an asset, and another marks each entity with an asset that failed.

### Removal

11. **A system counts the uses of an asset.** The count follows the components as they come and go. A handle does not count.

12. **An asset without a use is removed after a wait, in a batch.** A game can keep an asset loaded without an entity.

### What is removed

13. **The items that nothing uses leave the engine**: `RenderWorld`, `MeshHandle`, `TextureHandle` and `Renderable` of `vibe-renderer`, `AssetManager`, and `Mesh::gpu_mesh_id`. For `Handle<T>`, `Assets<T>` and `LoadState` the first line of the order says whether each is used as it is.

## Options considered

The study holds the tables with what speaks for and against each option. In short:

| Question | Options | Chosen |
|---|---|---|
| What a component holds | A: text, as today. B: only a handle. C: text, and a handle in a derived component | C. Only C leaves the text form of a component whole |
| Where the state is | A: a resource for each kind. B: each asset is an entity. C: A, and a mark on each entity that waits | C. A system can ask about an asset and about an entity |
| When an asset is removed | A: never. B: the handle counts its copies. C: a system counts uses, and removes in batches after a wait | C. B goes around the schedule, against rule 3 of ADR-0012 |

## Order of work

| # | Work | Touches | Changes behaviour | Requirements |
|---|---|---|---|---|
| 1 | Remove the items of decision 13 | `vibe-assets`, `vibe-renderer`, the prelude | No | None |
| 2 | The asset root, one spelling of a name, the table from name to handle | `vibe-assets`, `vibe-engine` | Paths are read against the root | REQ-ASSET-001, 002 |
| 3 | Derived handle components; the copies of the renderer by handle; one way to load a model | `vibe-engine/src/render` | No, except that a file is read once | REQ-ASSET-003, 004 |
| 4 | Loading as a system in its phase; the store with states; events; the marks on entities | `vibe-engine`, `vibe-assets` | A game can ask. The frame still waits for the file | REQ-ASSET-005 to 008 |
| 5 | Loading off the main thread, within a budget | `vibe-engine` | Assets appear later than their entity | REQ-ASSET-009 |
| 6 | Counting uses and removing in batches | `vibe-engine` | Memory is given back | REQ-ASSET-010, 011 |
| 7 | Names with a GUID, and loading from packs | `vibe-assets`, the build step | With step 2 of ADR-0011 | Written with that step |

Each line is its own issue and leaves the engine working.

Lines 3 to 5 change files under `vibe-engine/src/render`, which the rendering work also changes. The work on assets does these lines. A line starts only when no open pull request of the rendering work changes the same files, and its pull request lists the renderer files that it changed.

## Consequences

- A game is written as today. A game that is started from another folder than its project works once it names its root.
- After line 5, a model is not in the picture in the frame in which its entity is spawned. A game that shows a loading screen has the data to do it. A game that assumed the old behaviour sees entities appear one after another.
- Each entity that names an asset has one more component. A query for it is how a system gets a handle.
- The prelude loses the names of decision 13. No game in the repository uses them.
- The engine gets its first work off the main thread that the schedule does not run. Line 5 has to choose the threads, together with the loading of cells of ADR-0011.
- Physics can make a collider from the mesh of a model once line 4 is done. That is its own requirement.

## Not decided here

- **The names** of the handle components, the marks, the events and the resources. Each pull request lists them as choices for the maintainer (decision 13 of ADR-0012).
- **The phase** in which loading runs, and whether the engine gets a new phase for it.
- **Loading a changed file again** while the game runs. The table of names and the states make it possible later.
- **Packs at run time.** `AssetStore` stays as it is until the build step of ADR-0011 exists.
- **Other kinds of asset**: sound, fonts, scenes. The store is generic; each kind is added when its part of the engine needs it.
- **The numbers**: the budget of a frame and the wait before removal. Each is a setting with a default that is chosen from a measurement when its line is done.
