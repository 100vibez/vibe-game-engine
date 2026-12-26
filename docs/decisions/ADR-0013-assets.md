# ADR-0013: A game names an asset by text, the engine derives a handle, and loading is a system

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-10: the pull request that added this record (#347) was merged, which this record named as the maintainer's acceptance. Amended on 2026-12-26 (issue #1286): the store notes the data that leaves it or is replaced; see the amendment at the end |
| Date | 2026-12-10 |
| Serves | REQ-ASSET-001 to REQ-ASSET-011, REQ-ASSET-030 |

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

## Amendment of 2026-12-26 (issue #1286): the store notes the data that leaves it or is replaced

Decision 5 says that the renderer keeps its copies by handle and builds them from the store. It did not say how the renderer learns that the store changed. The engine told it of its own removals (decision 12) and of files read again (REQ-ASSET-029) with counts of its own, and nothing told it when a game changed the store itself: `Assets::remove`, `insert_with_id` over an asset, `get_mut` and `clear` are public. A model that a game took out stayed on the GPU and in the scene for rays, and a mesh that a game shaped in place was drawn as it was first. REQ-ASSET-030 states what is wanted.

**Decision.** The store notes it, and whoever keeps a copy asks the store.

- `Assets::outdated()` is a count that goes up when data leaves the store, is replaced, or is given out to be changed: `remove`, `discard`, `clear` of a store that is not empty, a change of the state away from "loaded", `insert_with_id` over an asset that has data, and `get_mut`. Data under a handle that had none does not count.
- Each asset in the store keeps the count at which its data was last put in or given out. `Assets::is_outdated(id, seen)` answers whether the data of `id` is gone, or is newer than the count `seen` that the asker read before it made its copy.
- These two methods are the new public interface of `vibe-assets`. The engine's own count of removals is gone: its removal goes through the same store. The reading of a changed file (REQ-ASSET-029) still has a way of its own beside it (`AssetReloads`, `Stores::reloads`), which drops the copies at once, so a model or picture whose file is read again is missing until its new copy arrives; to give it the way of a game's change and take its own out is work of its own (finding #1433).
- The counts of all stores go on from one number of the process. A game can put a new store in the place of another (`insert_resource`) and fill the same handles again; its count starts above every number that a reader has seen, so the data in it counts as new. A store that was filled before the reader last looked, and is put in the place later, has numbers below what the reader saw. Therefore `outdated()` answers a `StoreVersion`: the count, and the number that the store was made with, which no other store has. A copy whose `seen` names another store is out of date (since #1435; before, the answer was the count alone, and such a store was not seen).

**Why the store and not the engine.** Only the store sees every change: a game needs nothing of the engine to call `get_mut`. A note kept beside the store would have to be told by each caller, which is the fault of the issue. The other choices were to take the methods from the public interface, which takes from a game the way to make and shape its own meshes and pictures, and to compare the data in each frame, which costs the size of the data.

**What is drawn meanwhile.** The renderer's copies of models and pictures are made on threads, and no frame waits for them (decision 9, REQ-ASSET-009). So between the change and the arrival of the new copy a frame is drawn, and there are two things it can draw the asset with: nothing, or the copy of before. Nothing is a model that blinks and a shadow that jumps twice, and for an asset that changes in every frame it is a model that is never drawn. The decision:

- An asset that has **no data** loses its copies at once, and a copy that threads are making of it is dropped when it arrives, also when the asset has data again by then.
- An asset that has **other data** keeps the copy of before, which is drawn in every frame until the copy of the new data is taken. Taking the asset out and putting data back before a frame is drawn counts as other data.
- A copy that arrives is taken also when the asset has changed again meanwhile: it is newer than what is drawn. One copy of an asset is on its way at a time, and the next is asked for when it is taken. So an asset that changes in every frame is drawn in every frame, some frames behind, and each copy that is made is shown.
- What is drawn of a model is one thing. A copy of a model keeps the data that its meshes were made from until its materials and textures are made from the same data, and the textures of the pictures inside the data belong to that copy, not to the handle. When the copy of before is drawn with the materials of its file, the new copy takes its place only when its textures are there too. How the textures of a picture are read (filter, edges) changes when the new textures are taken, not when they are asked for.
- The other choice was a frame that waits for the copy whenever an asset changed. It was rejected: the engine has no frame that waits, and a mesh that a game shapes in every frame would make every frame wait.

Where every frame waits for its copies (`HeadlessRenderer`, `SceneRenderer`), the new copy is there in the first frame after the change.

*How long.* A copy that is asked for in one frame is taken in the next at the earliest, so the second frame after the change is the first that can show the new data. In the test of frames that do not wait (`..._the_copy_of_before_is_drawn_until_the_copy_of_the_new_data_is_there`), which draws no picture and whose frames take about a millisecond, the new mesh of a model of two triangles and the new texture of a picture of 8 by 8 pixels were both drawn in the third frame, 3.5 to 4.3 ms after the change (four ways of changing the store, one run, an optimised test build on an Intel Core i7-9700K with an RTX 2080 SUPER; printed, not asserted). The time is that of the threads, not a number of frames: a large model or a large picture takes as long as when it was first shown. It was not measured in a game.

**A change in place.** Before, the renderer did nothing after `get_mut`: the copy of before stayed. Now the asset counts as changed whenever it is given out, whether the game writes to it or not, because the store cannot know. The store keeps a count and one number for each asset, not a list of the assets that changed, so no number of changes in a frame can make it forget one.

**The cost.**

- *Looking.* In a frame before which a store noted a change, the renderer looks at each of its copies once. One such look after 10,000 models were taken out in one frame, 100 of them with a copy, took 0.09 ms in one run and 0.11 ms in another (the call of `free_copies` alone, in an optimised test build on an Intel Core i7-9700K; the test prints it and does not assert it). It follows the number of copies that the renderer holds, not the number of changes.
- *The table of objects.* It is made again, over all entities, in a frame in which a copy was freed or an asset was found changed, and in a frame that takes a copy. For an asset that changes in every frame that is each frame in which a copy arrives. This cost was not measured.
- *The copy itself.* The meshes of the model are prepared again on threads. A model with pictures inside its data has all of them decoded, made smaller and compressed again with every new copy, because they are part of that data; this cost was not measured either. A game that shapes a mesh in every frame should keep the pictures of that model in files of their own, which are copied once.
- *Memory.* While the copy of the new data is made, the renderer holds both copies. The store shares its data with the thread that makes a copy and with the copy until its materials are made, so a `get_mut` in that time copies the data of the asset once (`Arc::make_mut`). A model that is drawn only by entities with a `Material` of their own never has the materials of its file made, so its copy shares the data for as long as it is shown: the first `get_mut` after each copy, and `Assets::remove`, copy the data of the model.
- *Another asset's copy.* A model asks for some textures itself: that of its glass, and a roughness that is combined with a picture inside the model. When the picture file of such a texture changes, the model is made again as a whole, its meshes and the pictures inside its data included. A material of an entity, or a texture of one picture file, costs only that texture.
- *The pictures of a model's file.* Once a model was drawn with the materials of its file, every later copy waits for the textures of those materials and makes those inside its data again, also when only entities with a `Material` of their own still draw it.

**The order in a frame.** The game changes the store in its systems. The renderer looks at the stores before it takes or makes a copy for the frame: it frees the copies of assets without data, takes the copies that threads have finished, and makes the table of objects, which asks for the copies that are missing or out of date. A copy that is asked for in one frame is therefore taken in the next at the earliest. The scene for rays holds its meshes by weak references to the buffers of the renderer, so it gives a mesh up when the copy is freed and builds the new one when the copy is shown. The table of objects names the buffers that it draws, so new buffers are a change of the place for the kept shadow maps of lamps. The sky looks at its own picture before it is drawn, and the texts at their fonts; both make their copies in the frame itself.

**Other keepers of copies.** Sounds read the store when they start and keep nothing by handle; a sound that is playing keeps the data that it started with. The editor has no stores: its thumbnails and previews come from files and are kept by path. Two keepers do not follow a change of the data yet (finding #1431): the collider shapes that are cooked from a model are kept by its handle while the model is loaded, and the colliders of a tile layer are made again when the handle of the grid changes, not its data. The note of the picture files of a model, which the loader keeps beside the store, is now valid only while the model in the store names the same file, so a model that a game puts under the handle shows its own textures.

**Loading.** An asset with a file that a game takes out while something uses it is read again in the next frame, as one that is used again after its removal. Data that a game made under a name that is no file is looked for as a file then, and the asset becomes failed as for any missing file, until the game puts data under the handle again. A file that is still being read does not replace data that a game put under the handle after the reading began: what was read is dropped, because the game's data is the newer statement.

**Limits.**

- A sound that is playing, also a looped one, goes on with the data of before.
- Colliders made from a model or from a tile layer keep the shape of the data of before (finding #1431).
- Data that a game puts under a handle that is failed is drawn only when something else makes the table of objects again (finding #1432; older than this amendment).
- A model whose texture a game points at another picture file, by changing the path in place, gets no texture for it: the engine does not load the newly named file.
- One asset is one thing; two assets are not. When a game changes two assets in the same frame, each is shown when its own copy is ready, so a material whose colour picture and normal map are both replaced can show the new one with the other of before for some frames. The same holds for a model and a picture file that it names, and for a sheet and its picture.
- A text makes the glyphs of all its fonts again when one font changes. A font changes seldom.
- A new copy of a model that waits for its textures moves on only when an entity draws the model. If the last such entity goes while it waits, both copies stay until the asset leaves its store or is drawn again (finding #1434).
- When the copy of the new data cannot be made, the copy of before is not drawn on. A texture that cannot be decoded or does not fit into the memory of the GPU is missing, as on a first load: the material shows the default texture, and a picture of one file that cannot be decoded becomes failed. A model without triangles is not drawn.

