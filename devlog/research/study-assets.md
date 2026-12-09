# Study: assets as handles in components, with the loading state as data

| Field | Value |
|---|---|
| Date | 2026-12-09 |
| Issue | #324 |
| Rule | [ADR-0012](../../docs/decisions/ADR-0012-ecs-border.md), step 6 of its order |
| Result | A proposal, accepted with the answers of section 6. The decision record is [ADR-0013](../../docs/decisions/ADR-0013-assets.md), and the requirements are REQ-ASSET-001 to 011 |

## Question

How does an entity name the model, the texture or the sky picture it uses, where does the loaded data live, and how does a system learn that it is loaded, so that the assets meet the rules of ADR-0012 and a scene can load without stopping the frame?

## Today

Every fact below was read in the code of `develop` at commit `f914967`.

### What a game writes

Three components name files, and each names them with text:

| Component | Field | Crate |
|---|---|---|
| `Mesh` | `source: MeshSource::Asset(String)` | `vibe-renderer` |
| `Material` | five `Option<String>` texture paths | `vibe-renderer` |
| `Skybox` | `picture: Option<String>` | `vibe-renderer` |

The text is a path. The engine gives it to the file system as it is, so it is read against the working directory of the process. The editor writes paths against the project folder (REQ-SCENE-011). The two agree only when the game is started from the project folder.

A scene file holds the same text, because a scene stores the serde form of each component. The spawner copies it into the component and checks nothing.

### What the engine does with it

- **Loading happens while drawing.** The renderer is one system in the phase `Draw`. It loads a file the first time an entity that names it is drawn.
- **The frame waits.** The file is read, decoded, compressed and uploaded before the system returns. A model uses worker threads for its pictures, and the system waits for all of them.
- **The loaded data is kept in the renderer**, in maps whose key is the path text: `mesh_cache`, `model_cache`, the textures, the bind groups of materials. All are fields of `RenderState`.
- **Nothing is ever freed.** No map loses an entry while the program runs. The sky is the exception: it keeps only the last picture.
- **A failure is written to the log once** and remembered, so the file is not tried again. The entity is not drawn, or gets the default texture.
- **The game cannot ask.** No component, resource or event says that an asset is loading, loaded or failed.
- **No file is watched.** A changed file is not loaded again.

### One file, two copies

- A model that one entity uses with a `Material` and another without one is read and uploaded twice: once merged into one mesh, once split by the materials of the file. The two results are in two maps.
- A picture that a model file names and that a `Material` also names is uploaded twice, under two different keys.
- Two spellings of one path (`a/b.glb` and `./a/b.glb`) are two keys.

### What exists and is not used

| Item | Where | State |
|---|---|---|
| `Handle<T>`, `HandleUntyped`, `AssetId` | `vibe-assets` | Used only by their own tests. `Handle` is in the prelude of `vibe-engine` |
| `Assets<T>`, a resource with a load state for each asset | `vibe-assets` | Never put into a world |
| `LoadState` | `vibe-assets` | Used only by `Assets<T>`. In the prelude |
| `AssetManager` | `vibe-assets` | An empty placeholder |
| `RenderWorld`, `MeshHandle`, `TextureHandle`, `Renderable` | `vibe-renderer` | Used nowhere. In the prelude |
| `Mesh::gpu_mesh_id` | `vibe-renderer` | Never set |
| `AssetStore`, `Packer`, the pack and index formats | `vibe-assets` | Work and are tested. The engine and the editor do not load from a pack |
| `AssetUri` (`asset://guid/…`, `asset://path/…`) | `vibe-assets` | Parsed and tested. Nothing names an asset this way |
| `AssetRegistry`, `.vmeta` files, GUIDs | `vibe-assets` | The editor builds and saves the registry and writes a `.vmeta` beside each file. Nothing reads a GUID |
| The phase `Collect` | `vibe-core` | No system of the engine is in it. The copy for the renderer runs inside `Draw` |

So the engine has two finished halves that do not meet. One half is identity and packing: GUIDs, a registry, packs with an index. The other is what runs: text paths, loaded on first draw. The handle types sit between them, unused.

### Not measured

How long a frame waits for a model was not measured. The repository holds no model file; the reference scene of issue #92 is the place for that number.

## 1. What the rules ask

The rules are those of ADR-0012. For assets they say:

| Rule | What it means here | Today |
|---|---|---|
| 2. The world is the truth; other parts hold copies that systems fill | Which assets a game uses, and their state, can be read from the world. The GPU holds a copy | The renderer alone knows what is loaded |
| 3. Work is systems in a schedule | Loading is a system in a named phase | Loading is a side effect of drawing |
| 4. Parts meet through data | The renderer, physics and audio learn of an asset through data, not by calling a loader | Each would open the file itself. Physics cannot use the mesh of a model for a collider at all |
| 5. A reader reads what changed | Work follows the assets that changed state, not all assets | The renderer compares lists by pointer in every frame |
| 6. Loading and removing is done in batches | Loaded data enters the world at one point of the frame, within a budget | It enters in the middle of drawing, with no limit |

ADR-0012 also says what the rules do not ask: the bytes of an asset keep a structure of their own. A mesh is not made of entities.

The plans that wait for this step:

- **Scenes that load without stopping the frame** (ADR-0011, step 3). A cell of a world cannot appear in one frame if its models block the frame when first drawn.
- **A running game that loads and removes scenes** (REQ-SCENE-025). Removing a scene should give memory back.
- **Colliders from the mesh of a model.** Physics needs the loaded mesh as data.
- **The build step and packs** (ADR-0011, step 2). A built game names assets by GUID, not by a path on the developer's disk.

## 2. Three questions and their options

### 2.1 What does a component hold?

| | Option | For | Against |
|---|---|---|---|
| A | **Text, as today.** State is added beside it, keyed by the text | Nothing changes for games and scene files | Every use hashes and compares text. Spellings stay different keys. Nothing counts who uses an asset |
| B | **Only a handle.** `Mesh` holds a `Handle`, and text exists only in files | One small value. No second component | A component can no longer be written or read as text by itself: the scene registry, and the way from the world back to a document (step 7), need a table to translate. A game must ask a resource for a handle before it can build a component |
| C | **Text in the component the game writes, a handle in a component the engine derives.** A system resolves the name when the component is added or changed | Scene files, the registry and step 7 keep working as they are. A game writes `Mesh::asset("models/hero.glb")` and needs no resource. The same pattern as `Transform` and `GlobalTransform` | Two components for one fact. The handle exists only after the system that derives it has run. The name costs memory in each entity; shared text (`Arc<str>`) keeps that small |

**Proposed: C.** The engine already works this way for transforms: the game writes one component and the engine derives another. It is the only option that leaves the text form of a component whole, which ADR-0011 needs (scenes are text that people edit) and step 7 needs (world to document).

### 2.2 Where is the state of an asset?

| | Option | For | Against |
|---|---|---|---|
| A | **In a resource for each kind**: `Assets<T>` holds the data and a `LoadState` for each handle. Events say when a state changes | The types exist. A handle is an index into it | A system that asks about an entity makes two steps: entity to handle, handle to state |
| B | **Each asset is an entity** with a state component. A component refers to it by `Entity` | State is read with an ordinary query | Assets and game entities share one world: saving the world, counting entities and tools must tell them apart everywhere. The reference still needs translating at the border to files |
| C | **A, and a mark on the entity that waits.** A system keeps a component on every entity whose assets are not all loaded, and another on one whose asset failed | A game writes `Without<…>` in a query. The study of the ECS named exactly this gap: a system cannot ask it *about an entity* | One more derived component to keep right |

**Proposed: C.** It answers both kinds of question with data: "is this model loaded" through the resource, "is this entity ready to be shown" through a query.

### 2.3 When is an asset removed?

| | Option | For | Against |
|---|---|---|---|
| A | **Never**, as today | Simple | A game that changes scenes grows until it stops |
| B | **Counted by the handle.** A handle counts its copies and the asset goes when the last one is dropped | No system needed | A handle is no longer a plain copyable value. The count changes on any thread, inside any code. It goes around the schedule |
| C | **Counted by a system.** The system that derives the handle components adds and removes uses as components come and go. An asset without a use is removed after a wait, in a batch. A game can hold an asset by name without an entity | Follows rules 3, 5 and 6. A handle stays a small copyable value. The wait avoids loading again what a scene change removes and adds | An asset can be removed only at one point of the frame. That is what rule 6 wants |

**Proposed: C.**

## 3. Proposal

In one sentence: a game names an asset by text in the component it writes, the engine derives a handle from it, and one resource for each kind holds the loaded data and its state; loading is a system that runs off the main thread and hands over finished assets at one point of the frame.

### The parts

1. **One name for one asset.** A name is resolved against a stated root, not against the working directory, and brought to one spelling. A resource maps each name to a handle. Later the same table takes `asset://guid/…` names, so that packs need no second mechanism.
2. **Handle components, derived.** For `Mesh`, `Material` and `Skybox` a system writes a derived component with the handles, when the component is added or changed. It also keeps the count of uses.
3. **One store for each kind**, the `Assets<T>` that exists: data and state. The renderer keeps its GPU copies by handle, not by text, and builds them from the store. One model is read once, whatever uses it.
4. **Loading is a system in a phase**, not a side effect of drawing. First it may still wait for the file, so that this step can be done alone. Then it reads and prepares on worker threads and takes finished assets within a budget in each frame.
5. **State as data.** The store answers for a handle. An event is sent when an asset becomes loaded or fails. A derived component marks each entity that still waits, and each entity whose asset failed.
6. **Removal by count**, in batches, after a wait.

### What a game sees

- `Mesh`, `Material` and `Skybox` are written as today, and scene files do not change.
- A path is read against the asset root. A game that is started from another folder than its project works.
- A model appears some frames after its entity, not in the same frame, once loading no longer waits. A game that needs everything before it starts asks the state, or waits for the mark to go.
- The dead exports leave the prelude: `RenderWorld`, `MeshHandle`, `TextureHandle`, `Renderable`, `AssetManager`, `Mesh::gpu_mesh_id`.

### What it does not decide

- **Hot reload.** The table of names and the states make it possible later: a file that changes sets its asset to loading again. It is not part of this step.
- **Packs at run time.** `AssetStore` stays as it is until the build step of ADR-0011 exists. The name table is made so that a GUID can be a name.
- **Assets of other kinds**: sound, fonts, scenes as assets. The store is generic; each kind is added when its part of the engine needs it.
- **Which worker threads.** The engine has no shared pool of threads yet. The step that moves loading off the main thread has to choose one, together with the loading of cells in ADR-0011.

## 4. Order of work

Each line is its own issue with its requirements, and leaves the engine working.

| # | Work | Touches | Changes behaviour |
|---|---|---|---|
| 1 | Remove the items that nothing uses. Decide for each of `Handle<T>`, `Assets<T>` and `LoadState` whether step 3 uses it as it is | `vibe-assets`, `vibe-renderer`, the prelude | No |
| 2 | The asset root, one spelling of a name, the table from name to handle | `vibe-assets`, `vibe-engine` | Paths are read against the root |
| 3 | Derived handle components; the caches of the renderer keyed by handle; one way to load a model | `vibe-engine/src/render` | No, except that a file is read once |
| 4 | Loading as a system in its phase; the store with states; events; the marks on entities | `vibe-engine`, `vibe-assets` | A game can ask. Still waits for the file |
| 5 | Loading off the main thread, within a budget | `vibe-engine` | Assets appear later than their entity |
| 6 | Counting uses and removing in batches | `vibe-engine` | Memory is given back |
| 7 | GUID names and loading from packs | `vibe-assets`, the build step | With step 2 of ADR-0011 |

Lines 3 to 5 change files under `vibe-engine/src/render`, which the rendering work also changes. Section 6 says how the two do not collide. They fit together with step 5 of ADR-0012 (the copy for the renderer as a phase), because both move work out of the `Draw` system.

## 5. Requirements that would follow

A new area, `ASSET`. Titles only; the text is written when the direction is accepted.

| Draft | Title | Line |
|---|---|---|
| 1 | A path of an asset is read against the asset root | 2 |
| 2 | Two spellings of one path are one asset | 2 |
| 3 | An entity that names an asset gets its handle | 3 |
| 4 | A file is read once, whatever uses it | 3 |
| 5 | A system can ask whether an asset is loading, loaded or failed | 4 |
| 6 | An event says when an asset is loaded or failed | 4 |
| 7 | An entity whose assets are not all loaded is marked | 4 |
| 8 | An asset that fails is reported once, with its name and the reason | 4 |
| 9 | Loading an asset does not make a frame longer than a stated budget | 5 |
| 10 | An asset that nothing uses is removed after a stated wait | 6 |
| 11 | A game can keep an asset loaded without an entity | 6 |

## 6. Answers to the open questions

The study asked four questions. On 2026-12-09 the maintainer left them to the session that wrote the study. The answers below are that session's choices. Merging the study accepts them. The decision record and the requirements are written from them.

1. **Text and a derived handle (2.1 C).** A component in a file stays what it is today, so scene files and step 7 do not change. The cost is a second component on each entity that names an asset.
2. **The asset root is a folder that the game names when it starts.** When the game names none, the root is the working directory, as today, so no game breaks. A tool that opens a project sets the root to the folder of the project.
3. **A model may appear later than its entity.** There is no setting for the old behaviour. A game that wants to wait reads the marks on the entities (draft 7) and shows its world when none is left. A setting is added only when a game needs one.
4. **This stream of work does lines 3 to 5.** Each line is its own issue, claimed as every issue is. A line starts only when no open pull request of the rendering work changes the same files. Its pull request lists the renderer files that it changed.

## Sources

No outside source was read. The study is drawn from the code and the documents of the engine: `study-ecs.md` (sections 2.3 and 2.5), `study-scenes-and-large-worlds.md` (section 1.1), ADR-0011 and ADR-0012. Comparisons with other engines are not kept in this repository.
