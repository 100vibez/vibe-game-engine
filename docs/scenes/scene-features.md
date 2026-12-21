# Scene Features

All features and techniques of a scene system that we know of, from a single small scene to a very large world, and how far Vibe is with each.

The list was made for the [study of scenes and large worlds](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-scenes-and-large-worlds.md), from published talks, papers and documentation. It shows **what exists**. What Vibe builds, and in which order, is decided in [ADR-0011](../decisions/ADR-0011-scenes-and-worlds.md).

Last compared with the code: 2026-12-06.

## How to read it

| Sign | Meaning |
|---|---|
| ✅&nbsp;Yes | Works in a game |
| 🟡&nbsp;Partly | Works with a limit that matters |
| ❌&nbsp;No | Missing, or the data is there and has no effect |

**Step** is the step of ADR-0011 in which the feature is planned. "Later" means that the decision names it and does not plan it. A requirement is named where one is written.

## The scene file

| Feature | Vibe | Today | Step |
|---|---|---|---|
| A text form that people can read and review | ✅&nbsp;Yes | JSON, indented | |
| The same file for the editor, for code and for a game | ✅&nbsp;Yes | One data model, `SceneDocument` | |
| A version of the format in the file | ✅&nbsp;Yes | The field `format_version`, now 2; a newer file is refused, an older one is read ([REQ-SCENE-016](../requirements/scene/REQ-SCENE-016.md)) | |
| A file of an older version is brought up to date when read | ❌&nbsp;No | There is one version | With the first change of the format |
| Saving without a change writes the same bytes | ✅&nbsp;Yes | Components and metadata are sorted by name ([REQ-SCENE-017](../requirements/scene/REQ-SCENE-017.md)) | |
| A field that a type does not have is reported | ✅&nbsp;Yes | A warning that names entity, component and field ([REQ-SCENE-014](../requirements/scene/REQ-SCENE-014.md)) | |
| A component that is not known is reported | ✅&nbsp;Yes | A warning that names entity and component ([REQ-SCENE-006](../requirements/scene/REQ-SCENE-006.md)) | |
| A scene with a broken hierarchy is refused whole | ✅&nbsp;Yes | A missing parent, a cycle of parents or an id used twice is an error that names the entity; nothing is spawned ([REQ-SCENE-001](../requirements/scene/REQ-SCENE-001.md)) | |
| A schema of the file for other tools | ❌&nbsp;No | | Later |
| Comments in the file | ❌&nbsp;No | JSON has none | Not planned |

## Entities and components

| Feature | Vibe | Today | Step |
|---|---|---|---|
| A stable id for each entity, apart from the handle in the world | ✅&nbsp;Yes | A UUID, and `EntityIdMap` | |
| Parents and children | ✅&nbsp;Yes | | |
| The hierarchy by id on the spawned entities | ✅&nbsp;Yes | `ParentId` and `ChildrenIds` ([REQ-SCENE-007](../requirements/scene/REQ-SCENE-007.md)) | |
| Disabled entities | 🟡&nbsp;Partly | Not spawned, with their descendants ([REQ-SCENE-004](../requirements/scene/REQ-SCENE-004.md)). A game cannot switch one on while it runs | |
| Tags that systems can query | ✅&nbsp;Yes | The `Tags` component ([REQ-SCENE-005](../requirements/scene/REQ-SCENE-005.md)) | |
| Built-in components from a scene | ✅&nbsp;Yes | Seven rendering types, and the rigid body and the collider of physics ([REQ-SCENE-003](../requirements/scene/REQ-SCENE-003.md)) | |
| Component types of the game from a scene | ✅&nbsp;Yes | `Game::register_component`; the spawner resolves every name through the registry ([REQ-SCENE-006](../requirements/scene/REQ-SCENE-006.md)) | |
| A component that refers to another entity, resolved when spawned | ✅&nbsp;Yes | A field of the type `EntityRef` is written as an id and holds the entity after the spawn, also inside an instance ([REQ-SCENE-022](../requirements/scene/REQ-SCENE-022.md)). No built-in component has such a field | |
| Settings of the whole scene (ambient light, fog) | 🟡&nbsp;Partly | Written as components of any entity, read as resources | |

## Putting scenes together

| Feature | Vibe | Today | Step |
|---|---|---|---|
| A scene placed inside a scene, as an instance | ✅&nbsp;Yes | The field `instance` of an entity ([REQ-SCENE-018](../requirements/scene/REQ-SCENE-018.md)). The editor keeps it and does not show the source | |
| Changes of one instance, stored as differences | ✅&nbsp;Yes | The list `overrides` of an instance: name, transform, `enabled`, fields of components, components added and removed ([REQ-SCENE-020](../requirements/scene/REQ-SCENE-020.md)). Not: removing an entity, adding a child, changing a parent or tags | |
| Instances inside instances | ✅&nbsp;Yes | To any depth ([REQ-SCENE-018](../requirements/scene/REQ-SCENE-018.md)) | |
| Variants: a scene that is another scene with changes | ✅&nbsp;Yes | A scene with one instance and its `overrides` ([REQ-SCENE-018](../requirements/scene/REQ-SCENE-018.md), [REQ-SCENE-020](../requirements/scene/REQ-SCENE-020.md)) | |
| Stable ids for the entities of an instance | ✅&nbsp;Yes | UUID of version 5 of the instance id and the source id; `derived_id` ([REQ-SCENE-019](../requirements/scene/REQ-SCENE-019.md)) | |
| A scene that contains itself is refused | ✅&nbsp;Yes | `SceneError::SceneInItself` names the chain ([REQ-SCENE-021](../requirements/scene/REQ-SCENE-021.md)) | |

## Scenes in a running game

| Feature | Vibe | Today | Step |
|---|---|---|---|
| An initial scene from a file, from text in the program or from code | ✅&nbsp;Yes | `Game::scene`, `scene_embedded`, `scene_document` | |
| The initial scene exists before the first system runs | ✅&nbsp;Yes | Loaded before the startup systems ([REQ-SCENE-008](../requirements/scene/REQ-SCENE-008.md)) | |
| A failed load is reported once, as a value | ✅&nbsp;Yes | The state of the request in `Scenes`, and the resource `InitialSceneError` for the first scene ([REQ-SCENE-002](../requirements/scene/REQ-SCENE-002.md), [REQ-SCENE-025](../requirements/scene/REQ-SCENE-025.md)) | |
| Several scenes in one world | ✅&nbsp;Yes | Each spawn has a `SceneHandle`; one `EntityIdMap` for all ([REQ-SCENE-023](../requirements/scene/REQ-SCENE-023.md)) | |
| Removing one scene and keeping the others | ✅&nbsp;Yes | `SceneSpawner::despawn` with the handle; every entity carries its spawn in `InScene` ([REQ-SCENE-023](../requirements/scene/REQ-SCENE-023.md)) | |
| A scene spawned from code any number of times | ✅&nbsp;Yes | `SceneSpawner::spawn_instance` with an instance id and a transform, and `spawn_new_instance` with a new id each time ([REQ-SCENE-024](../requirements/scene/REQ-SCENE-024.md)). `spawn_runtime_instance` and `spawn_new_runtime_instance` do the same with a runtime scene ([REQ-SCENE-028](../requirements/scene/REQ-SCENE-028.md)) | |
| Loading, removing and changing scenes while the game runs | ✅&nbsp;Yes | The resource `Scenes`: `load`, `remove`, `change_to`, `state` ([REQ-SCENE-025](../requirements/scene/REQ-SCENE-025.md)) | |
| Loading without stopping the frame | 🟡&nbsp;Partly | `Scenes::load_in_background` reads a scene of a pack on another thread and puts it into the world unit by unit, within a budget of time for each frame. `Scenes::change_to_in_background` is a change that loads in that way, and removes the scenes that were there when the new one is whole. `Scenes::load`, `Scenes::change_to` and the first scene of a game read and spawn a scene whole on the main thread, as does every scene of a game without a pack | 3 ([REQ-SCENE-044](../requirements/scene/REQ-SCENE-044.md), [REQ-SCENE-045](../requirements/scene/REQ-SCENE-045.md)) |

## Runtime data

| Feature | Vibe | Today | Step |
|---|---|---|---|
| A binary form that is built from the text form | ✅&nbsp;Yes | A runtime scene is built from a text scene, written as bytes, and spawned into a world; tests compare that world with the one of the text scene. A runtime scene is also spawned as an instance from code, any number of times. A game loads runtime scenes from a pack. The pack is built by a function, with the component types of the game, or by the program `vibe-scene-pack`, with those of the engine | 2 ([REQ-SCENE-026](../requirements/scene/REQ-SCENE-026.md), [REQ-SCENE-027](../requirements/scene/REQ-SCENE-027.md), [REQ-SCENE-028](../requirements/scene/REQ-SCENE-028.md)) |
| Scenes inside asset packs | 🟡&nbsp;Partly | The build step writes runtime scenes into a pack of scenes, and a game that is given the pack loads its first scene and every scene that it asks for from it, by the same paths. Scenes and other assets are two packs | 2 ([REQ-SCENE-026](../requirements/scene/REQ-SCENE-026.md), [REQ-SCENE-031](../requirements/scene/REQ-SCENE-031.md)) |
| Compressed chunks with an index | 🟡&nbsp;Partly | The pack has them. A runtime scene is one compressed chunk of a pack, and a game loads it from there. The chunk is read and expanded whole: on the main thread, or on another thread when the game asks for the scene in the background ([REQ-SCENE-044](../requirements/scene/REQ-SCENE-044.md)) | 2 |
| A build that makes again only what changed | ✅&nbsp;Yes | With a folder for what it keeps, the build step builds a scene again only when its text, a source that it uses, a component type that it uses or the build step changed. A test compares the pack with a build from nothing after each change of a list. A change of a type that keeps the names of its fields is not seen | 2 ([REQ-SCENE-030](../requirements/scene/REQ-SCENE-030.md)) |
| Both forms give the same world, checked by a test | ✅&nbsp;Yes | A test spawns each scene from its text and from its runtime form, as it is and as an instance from code, and compares the two worlds: every scene file of the repository and test scenes | 2 ([REQ-SCENE-028](../requirements/scene/REQ-SCENE-028.md)) |
| A runtime scene that does not fit the types of the program is refused | ✅&nbsp;Yes | A pack of scenes carries a stamp: the version of the form, the encoding, and the names of the fields of each component type that a scene uses. `ScenePack` checks it against the registry of the program and refuses the whole pack. A field that keeps its name and changes its type is not seen | 2 ([REQ-SCENE-029](../requirements/scene/REQ-SCENE-029.md)) |
| Component data in the layout of the ECS storage, loaded without work for each entity | ❌&nbsp;No | | Later |

## Very large worlds

| Feature | Vibe | Today | Step |
|---|---|---|---|
| Bounds for each entity, known without loading it | ⚠️&nbsp;Partly | The build step computes a box around each entity of a world. The header of the world has the box around the content of each cell, not of each entity, and a game loads cells by it | 3 ([REQ-SCENE-033](../requirements/scene/REQ-SCENE-033.md); the header has a box for each cell, [REQ-SCENE-036](../requirements/scene/REQ-SCENE-036.md)) |
| Cells of a grid, computed by the build | ✅&nbsp;Yes | The build step divides a world into units that are loaded as one, each in a cell, and writes each cell as an entry of the pack. A game loads a cell as one spawn | 3 ([REQ-SCENE-034](../requirements/scene/REQ-SCENE-034.md)) |
| A grid with levels, so that large things load from further away | ✅&nbsp;Yes | The same function puts a unit into the lowest level whose cells are as long as the unit. A cell of each level is loaded from twice the distance of the level under it | 3 ([REQ-SCENE-034](../requirements/scene/REQ-SCENE-034.md)) |
| A header of the world that is read alone | ✅&nbsp;Yes | The pack has it. A game opens a world by reading the header and the always loaded part, and no cell | 3 ([REQ-SCENE-036](../requirements/scene/REQ-SCENE-036.md)) |
| Load points: load near them, remove far from them | ✅&nbsp;Yes | A game opens a world (`Worlds`) and marks entities as load points (`LoadPoint`). A cell is loaded inside the load distance and removed outside the remove distance, the nearest first. A system reads the state of each cell, and whether every wanted cell is loaded (`Worlds::is_ready`) | 3 ([REQ-SCENE-037](../requirements/scene/REQ-SCENE-037.md)) |
| Content that is always loaded | ✅&nbsp;Yes | An entity with the component `AlwaysLoaded` is in the always loaded part of its world, with every entity under it. So is an entity with a `DirectionalLight`, a `Skybox` or a type of the game that says so in its registration, and, alone, an entity that carries a setting of the scene. The report of the build has the reason for each | 3 ([REQ-SCENE-035](../requirements/scene/REQ-SCENE-035.md)) |
| Named layers that the game turns on and off | ✅&nbsp;Yes | An entity names a layer with the component `InLayer`, for itself and every entity under it. The build step keeps the content of each layer apart: the header of the world has the names of the layers, and the pack has an entry for what each layer has in a cell. A layer is off until a system turns it on (`Worlds::turn_layer_on`, `turn_layer_off`), or the request for the world names it. While it is on, its content is loaded and removed with the cells | 3 ([REQ-SCENE-035](../requirements/scene/REQ-SCENE-035.md), [REQ-SCENE-038](../requirements/scene/REQ-SCENE-038.md)) |
| Loading on worker threads | ⚠️&nbsp;Partly | Assets are read and decoded on threads. The always loaded part of a world and each of its cells are read, expanded, checked and decoded on one thread of their own. A scene that is not a world is read on that thread when the game asks for it in the background, and on the main thread otherwise | 3 ([REQ-SCENE-039](../requirements/scene/REQ-SCENE-039.md), [REQ-SCENE-044](../requirements/scene/REQ-SCENE-044.md)) |
| A budget in each frame for making loaded content active | ⚠️&nbsp;Partly | Assets have one. The units of a part of a world are put into the running world within a budget of time for each frame (`WorldLoadSettings::budget`), at least one unit of work in a frame. Background loads, distant cells, closing packed worlds and opt-in scene removal share that budget ([REQ-SCENE-054](../requirements/scene/REQ-SCENE-054.md)). Ordinary scene loads and removals take one frame | 3 ([REQ-SCENE-039](../requirements/scene/REQ-SCENE-039.md), [REQ-SCENE-044](../requirements/scene/REQ-SCENE-044.md)) |
| A rule for a reference to an entity that is not loaded | ✅&nbsp;Yes | The build step puts two entities of a world into one unit when a component of the one names the other, so a loaded entity names only loaded entities. A unit that grows too large for the grid is always loaded, and the report of the build names each reference that did it. A reference between an entity of a layer and an entity that is not of that layer stops the build, unless the entity that is named is always loaded | 3 ([REQ-SCENE-040](../requirements/scene/REQ-SCENE-040.md)) |
| Memory that depends on what is loaded, not on the size of the world | ✅&nbsp;Yes | A world from a pack leaves no document, a cell reads only its own entry, and a pack file is read entry by entry: 2.6 MB in use for a world of a million entities with the cells around one load point, and 3.0 GB for the same world from its text scene. The storage of a removed cell stays reserved for the next one. A scene that is not a world still leaves its document | 3 ([REQ-SCENE-041](../requirements/scene/REQ-SCENE-041.md)) |
| Stand-ins for far cells (merged and simplified meshes, impostors) | ❌&nbsp;No | | Later, with the renderer |
| Compact buffers of instances for scattered content | ❌&nbsp;No | | Later |
| Placement by rules and a seed at run time | ❌&nbsp;No | | Later |
| Positions that stay exact far from the origin | ❌&nbsp;No | `f32` everywhere | Its own decision |
| Rendering relative to the camera | ❌&nbsp;No | | Its own decision |
| Saved games over a world that is loaded in parts | ❌&nbsp;No | | Later |

## Working on one world together

| Feature | Vibe | Today | Step |
|---|---|---|---|
| A change shows in a diff as what changed, and nothing else | ✅&nbsp;Yes | The file has a fixed order ([REQ-SCENE-017](../requirements/scene/REQ-SCENE-017.md)) | |
| A world split into files that different people edit | ⚠️&nbsp;Partly | A scene whose entities are instances of other files ([REQ-SCENE-018](../requirements/scene/REQ-SCENE-018.md)). The editor does not show or edit the sources | |
| One file for each entity | ❌&nbsp;No | | Later, if a team needs it |
| A tool that merges two versions of a scene by its meaning | ❌&nbsp;No | | Later |

## Keeping it up to date

A pull request that adds, changes or removes a feature of the scene system changes its row here. A study that finds a feature or a technique that is missing from the list adds a row.
