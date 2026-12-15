# ADR-0120: An edit of the scene is a list of the parts of each entity that changed, enabled is an entity added or removed, and a Play in the Viewport keeps a history of its own

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | Issue #920, step 1 of [ADR-0115](ADR-0115-changes-to-a-scene-reach-the-running-game.md); REQ-SCENE-046, REQ-SCENE-047, REQ-CORE-021, REQ-EDITOR-261, REQ-EDITOR-262. Issue #921, step 2: REQ-SCENE-048, REQ-CORE-022, REQ-EDITOR-264 ("Step 2: entities added and removed") |
| Follows | [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md) and [ADR-0112](ADR-0112-frames-as-iosurfaces-on-macos.md): version 3 of the channel, and version 4 with step 2 |

## Context

ADR-0115 decided that an edit of the scene during Play reaches the game in the Viewport as the values that changed (option 1.1), found by the id of the scene (option 2.1), and that the edit wins for the values that it changes and the game keeps the rest (option 3.1); Stop keeps the edits (option 4.1), with a step that takes them back and a preference that turns this off. It left the form of the message, and three things that the code shows, to this step. Checked on `develop` at 2c335c48:

- **A disabled entity is not spawned.** The spawner leaves out an entity that is not enabled, with its descendants (REQ-SCENE-005, `spawned_entities` in `crates/vibe-scene/src/validate.rs`), and the engine has no component that hides an entity. In the running game, enabling an entity spawns it, and disabling it removes it: the work of step 2 (#921), not a value to set.
- **The registry can read a component back from the world**, through the serializer that `ComponentRegistry::register` makes and that nothing called (`ComponentInfo::serializer`), but cannot remove a component by name, and a type registered with `register_spawner` has neither.
- **The undo history** is a list of commands, which cannot be copied (`crates/vibe-editor/src/commands/history.rs`). Play kept a copy of the scene and refused every change, so the history did not change during Play; with edits during Play it does, and Stop with the preference off has to give back the history of before Play (REQ-EDITOR-045, criterion 5).
- **The game spawns its scene in its first frame** (`load_initial_scene`, a system before the startup systems), and Play writes the scene for the game before it builds it, which can take seconds (ADR-0115, "Measurements of the build").

## Options considered

### The form of the edit

1. **The parts of each entity that changed** (`vibe_scene::SceneEdit`): the scene's id and, for each changed entity, its id and the parts that changed, each optional: `name`, `parent` (`null` for none), `tags`, `position`, `rotation`, `scale`, `set` (by component name, a JSON merge patch of RFC 7386 from the data before to the data after; a new component whole) and `remove` (names). One type in the scene crate, used by the editor to compare and by the game to apply.
2. **A list of operations** (set the field `intensity` of `PointLight` of entity X to 4). Finer, but a type of its own for paths into the data, and a merge patch is that already for objects.
3. **JSON Patch (RFC 6902)**: operations with paths, also into arrays. The data of the components is small; an array that changes is sent whole by a merge patch, which costs a few bytes more and needs no paths.

### Enabled

1. **An entity enabled or disabled is an entity added or removed** for the game, as the spawner sees it: the comparison gives it in `added` and `removed`, which step 2 sends.
2. **A part `enabled`** that the game applies by removing the entity and its descendants, and by spawning them when it is enabled again. Spawning them is step 2's message, with the entities' data; a part that can remove but not put back would leave the game without the entity after a toggle.
3. **A component that hides an entity**, which every system would have to respect: renderer, physics, audio, the game's own systems. A change of the engine much larger than this step.

### A component that the game cannot merge

The game reads the component of the world back through the registry, patches it, and reads it again. A type registered with `register_spawner` cannot be read back:

1. **A warning**, and the component stays: the rest of the edit applies.
2. **The editor sends the whole component too**, and the game puts it whole when it cannot merge: twice the data for every edit, for types that only tests register.

### Edits before the game listens

1. **The editor writes the scene again when it starts the game**, if the scene changed since Play; edits after that and before the game's hello wait in the editor; edits after the hello and before the game's first frame wait in the game.
2. **Edits are refused until the game shows its first frame.** The scene would be locked for the seconds of a build.

### The history at Stop

1. **A Play in the Viewport gets a history of its own.** Play puts the history of before aside and gives the scene an empty one; Undo during Play takes back the steps of the Play only. Stop puts the steps of the Play on top of the history of before when it keeps the edits, and the history of before back in place when it does not.
2. **One history, and Stop undoes the steps of the Play** with the preference off. The steps cannot be counted when the user undid steps of before Play during Play and made new ones, which drops the redo steps.

## Decision

Option 1 in each.

- **`ToGame::Edit(SceneEdit)`**, version 3 of the channel (`CHANNEL_VERSION`). A game of version 2 is refused by its hello, as a game of version 1 was by ADR-0112; Play builds the game with the engine of the editor, which makes it version 3.

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"Edit":{"scene":"…","changed":[{"id":"…","position":[1.0,0.0,2.0],"set":{"PointLight":{"intensity":8.0}}}]}}` | the changes of one undo step, an undo, a redo, or a frame of a gizmo drag |

- **The comparison** is `SceneEdit::between(before, after)` in the scene crate (named `SceneChanges::between` in step 1, which gave the added and removed entities beside the edit): the entities that the spawner spawns of each, by id. An entity spawned in both gives an `EntityEdit` of the parts that differ (`EntityEdit::between`); one spawned only after is `added`, only before `removed`; an instance of another scene file is both. `EntityEdit::of_transform` gives the edit of a frame of a drag, for the dragged entities only. The editor's Viewport (`SceneRenderer::show`) uses the same comparison for its moves.
- **The application** is `SceneSpawner::apply_edit`, through the registry of the world: an entity by its id in `EntityIdMap`, an entity of an instance by its derived id; the name, the tags, the parent (with `ParentId` and `ChildrenIds` as the spawner links them), each part of the transform, and each component: its data in the world, as its type writes it, patched and read again with `ComponentRegistry::spawn_reporting`, with the `EntityIdMap` of the world for its `EntityRef`s; a removal by `ComponentRegistry::remove_component`. `ComponentRegistry::component_value` and `ComponentRegistry::is_writable` are new. What cannot be applied is an `EditWarning` and the rest applies: an entity that is not in the world (once per entity in the game's output), a parent that is not, an unknown component, data that the type cannot read, a field that it does not have, a setting of the scene (step 3), and a type that cannot be read back.
- **A field whose value after is `null` inside an object** is removed by a merge patch (RFC 7386, section 1); the type then reads it as a field that is left out, which for an `Option` is `None`. The components of the engine write no `null` but for an `Option` that is `None`.
- **Entities added, removed, enabled and disabled** were not sent in step 1, and the editor said in the Console that the running game shows them from the next Play. Step 2 sends them: see "Step 2: entities added and removed".
- **The editor** compares the scene before and after each change that goes through `EditorSession::execute_command`, `undo` and `redo`, while the game plays in the Viewport, and sends the edit; a gizmo drag sends the transforms of the dragged entities at each frame of the drag, and its end records one undo step, which sends nothing more. The game applies an `Edit` between two frames, as it applies `Size`.
- **Where the game plays is decided when Play starts**: in the Viewport when the project names a program and "Play in a Window" is off. The scene is editable during Play only then (`EditorSession::scene_editable`); with the game in its own window, or without a program, it is refused as before, and the notice and the tab of the frame of play mode say why.
- **Stop** keeps the edits when `play.keep_edits` is on (the default): the steps of the Play are on top of the history of before, the selection of the Play stays, and Edit > Undo Changes Made During Play puts the scene of before Play in place as one step (`ReplaceSceneCommand`), until the scene changes again. With the preference off, Stop puts back the scene, its history, its selection and its unsaved state.

## Consequences

- A change of a light, a material, a component of the game or a transform is in the game's next frame; what the game changed elsewhere stays.
- Undo during Play goes back to the start of the Play, not further; after Stop, Undo goes on into the steps of before Play.
- Enabling or disabling an entity, adding, removing, duplicating and pasting reach the game since step 2.
- The gizmo is not drawn over the game in the Viewport (REQ-EDITOR-250, criterion 3), so during Play an entity is moved with the fields of the Inspector, whose drag sends at each frame as a gizmo drag does. A gizmo over the game would need the game's camera in the editor.
- The settings of the scene (ambient light, fog) are warnings in the game until step 3.
- `ToGame` has a variant more; a change of `SceneEdit` changes `CHANNEL_VERSION`.

## Step 2: entities added and removed

Issue #921. Checked on `develop` at ed75a622. What the code gives:

- **`SceneChanges::between` compared the entities of the document**, an instance as one entity: the entities that an instance puts in (`SceneDocument::without_instances`, ids by `derived_id`) are not in the document, and a change of the changes of an instance to its source (REQ-SCENE-020) was no change.
- **The spawner can spawn entities into a spawn that exists**, for the layers of a world (`spawn_entities_of_part`, REQ-SCENE-037), with parents among the entities of the world. Removing a spawn (`SceneSpawner::despawn`) leaves the entities of others under it in place; `World::despawn` takes every entity under an entity.
- **The game's scene of Play** is the first request of `Scenes` (`Scenes::initial`); a game can change to another scene, which removes it.

### Options considered

**Where the entities of an added instance are put in.**

1. **In the editor**, which compares the scenes with their instances put in from the project's files (`SceneEdit::between_with_instances`): the message carries the instance and its entities, by their derived ids, and the game spawns what it gets. The editor's Viewport reads the same files.
2. **In the game**, from its own files: a smaller message, but the game reads files in the middle of a frame, and what it puts in can differ from what the editor shows when the files differ.

**What the comparison compares.**

1. **The scenes with their instances put in**, for every change while the game plays in the Viewport: an added instance is its entity and its entities; a removed one takes them along; a change of an instance's changes to its source is a change of the entities that it puts in, which reaches the game value by value; an instance whose scene changed keeps its entity and swaps the entities under it. The editor reads the scenes of the instances at each change of a scene that has instances; a scene without one costs nothing more.
2. **The documents**, and the instances added and removed are put in afterwards: the changes of the changes of an instance still do not reach the game, and an instance whose scene changed is removed and added whole, with what the user put under it.

**What a removed entity takes with it.**

1. **Every entity under it, but the entities of scenes whose ids are not removed.** An entity that the game made in code under it goes, as removing a parent does. An entity of a scene under it that the scene keeps (one that the game put there, or one under an instance whose scene changed, when the documents are compared) stays, under no parent, and goes back under its parent of the scene when the edit has added that again.
2. **Every entity under it**, as `World::despawn` does: an entity of the scene that the game put under it would be gone from the game while the scene keeps it.
3. **Only the entities of the edit**, as `SceneSpawner::despawn` leaves the entities of others: an entity that the game made under a deleted lamp, such as a flame, would stay in the air.

**The version of the channel.** The fields are new and a reader that does not know them leaves them out (`serde` without `deny_unknown_fields`), so a game of version 3 reads the new message; but it leaves out the entities without a word while the editor no longer warns. So the version is 4, and the editor refuses a game of version 3, which Play builds anew with the engine of the editor.

### Decision

Option 1 in each.

- **`SceneEdit`** has `removed` (ids) and `added` (`EntityData`, with its parent, a parent before the entities under it), both left out of the JSON when empty, before `changed`; the game applies them in that order:

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"Edit":{"scene":"…","removed":["…"],"added":[{"id":"…","name":"Crate","parent":"…","transform":{…},"components":{…}}],"changed":[…]}}` | entities removed, entities added, then values changed |

- **`SceneSpawner::apply_edit(world, edit, into)`** removes, then spawns the added entities into the spawn `into` with `spawn_entities_of_part`, so that removing that spawn takes them too, then puts the kept entities of scenes back under their parents, then changes. An id that is removed and added in the same edit is spawned anew. The warnings are new problems of `EditProblem`: `InWorld` (an added id that the world has), `ParentNotInWorld` (the entity and those under it are not added) and `SceneNotInWorld` (no spawn to add to). A removed id that the world does not have is passed over.
- **The game** adds into the spawn of the scene of Play, `Scenes::initial` while it is loaded; after the game removed that scene, an added entity is a warning.
- **The editor** compares with `SceneEdit::between_with_instances`, reading the scenes of instances as the Viewport does (`AssetRoot::file_of` of the project's folder); when one cannot be read it compares the documents and logs why. Undo and Redo go through the same comparison, so they send the reverse. The warning about the next Play is gone.
- **`CHANNEL_VERSION` is 4.**

### Consequences

- Creating, duplicating, pasting, deleting, dropping a model, enabling and disabling reach the game's next frame; an added entity starts with the values of the scene, and physics, the renderer and the game's systems see a new entity, as when a scene is loaded during the game.
- A change of the changes that an instance makes to its source now reaches the game too, value by value.
- A game that changed to another scene no longer gets added entities; their warning says why.
- Edits of a scene file that the game put in as an instance, which would reach every instance, remain a study of ADR-0115.
