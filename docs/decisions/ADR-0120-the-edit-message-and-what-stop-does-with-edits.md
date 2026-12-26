# ADR-0120: An edit of the scene is a list of the parts of each entity that changed, enabled is an entity added or removed, and a Play in the Viewport keeps a history of its own

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#949) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | Issue #920, step 1 of [ADR-0115](ADR-0115-changes-to-a-scene-reach-the-running-game.md); REQ-SCENE-046, REQ-SCENE-047, REQ-CORE-021, REQ-EDITOR-261, REQ-EDITOR-262. Issue #921, step 2: REQ-SCENE-048, REQ-CORE-022, REQ-EDITOR-264 ("Step 2: entities added and removed"). Issue #922, step 3: REQ-SCENE-049, REQ-CORE-023, REQ-EDITOR-267 ("Step 3: the settings of the scene and the render settings of the project"). Issue #923, step 4: REQ-CORE-025, REQ-EDITOR-268 ("Step 4: Restart Scene"). Issue #924, step 5: REQ-ASSET-029, REQ-CORE-026, REQ-EDITOR-269 ("Step 5: assets read again") |
| Follows | [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md) and [ADR-0137](ADR-0137-frames-as-iosurfaces-on-macos.md): version 3 of the channel, version 4 with step 2, version 5 with step 3, version 6 with step 4, and version 7 with step 5 |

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

- **`ToGame::Edit(SceneEdit)`**, version 3 of the channel (`CHANNEL_VERSION`). A game of version 2 is refused by its hello, as a game of version 1 was by ADR-0137; Play builds the game with the engine of the editor, which makes it version 3.

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"Edit":{"scene":"…","changed":[{"id":"…","position":[1.0,0.0,2.0],"set":{"PointLight":{"intensity":8.0}}}]}}` | the changes of one undo step, an undo, a redo, or a frame of a gizmo drag |

- **The comparison** is `SceneEdit::between(before, after)` in the scene crate (named `SceneChanges::between` in step 1, which gave the added and removed entities beside the edit): the entities that the spawner spawns of each, by id. An entity spawned in both gives an `EntityEdit` of the parts that differ (`EntityEdit::between`); one spawned only after is `added`, only before `removed`; an instance of another scene file is both. `EntityEdit::of_transform` gives the edit of a frame of a drag, for the dragged entities only. The editor's Viewport (`SceneRenderer::show`) uses the same comparison for its moves.
- **The application** is `SceneSpawner::apply_edit`, through the registry of the world: an entity by its id in `EntityIdMap`, an entity of an instance by its derived id; the name, the tags, the parent (with `ParentId` and `ChildrenIds` as the spawner links them), each part of the transform, and each component: its data in the world, as its type writes it, patched and read again with `ComponentRegistry::spawn_reporting`, with the `EntityIdMap` of the world for its `EntityRef`s; a removal by `ComponentRegistry::remove_component`. `ComponentRegistry::component_value` and `ComponentRegistry::is_writable` are new. What cannot be applied is an `EditWarning` and the rest applies: an entity that is not in the world (once per entity in the game's output), a parent that is not, an unknown component, data that the type cannot read, a field that it does not have, a setting of the scene named as a component (since step 3 the settings that the engine reads travel apart, see "Step 3"), and a type that cannot be read back.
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
- The settings of the scene (ambient light, fog) were warnings in the game until step 3, which sends them in the edit's `settings`.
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

## Step 3: the settings of the scene and the render settings of the project

Issue #922. Checked on `feat/921-live-add-remove` at 40f8595a (pull request #962, step 2, not yet merged), on top of `develop` at ed75a622. What the code gives:

- **The settings of a scene are components of an entity in the file, and resources in the game.** The built-in registry names `AmbientLight` and `FogSettings` as settings (`register_setting`); the spawner leaves them out of the entity, and the game puts each into a resource of its world from the first spawned entity of the scene's own entities on which it reads (`insert_scene_settings`, `crates/vibe-engine/src/scene_settings.rs`; the same for a runtime scene). No other name is a setting of the engine. A game may register a setting of its own, which its own code reads.
- **Step 1 compared a setting as a component of its entity**, and the game answered with `EditProblem::Setting`: "a change of it reaches the game at the next Play". Removing or disabling the entity that carries the settings left the resources as they were.
- **The renderer reads the resources at each frame** (`extract_scene_data`): no ambient light without the resource, and the fog's settings when it is there.
- **The render settings of the project** are `RenderChoices` in `Config/Rendering.json` (ADR-0045). A game puts them into the slots of the configuration of its code with `RenderChoices::apply_to` when it starts (`Game::take_render_config`), which keeps the game's features, the output and the debug settings. The game draws with `RenderConfigResource`, and builds its frame again at the next frame when it changed (`render_frame`). The Project Settings write the file at each change (`EditorSession::set_render_choices`), and the editor's Viewport draws with the defaults and a note when the renderer refuses the choices (`RenderConfig::validate`).

### Options considered

**How a setting of the scene travels.**

1. **Whole, in a field `settings` of the edit**: for each setting of the scene that differs, its data after the change as the scene gives it (the first spawned entity of the scene's own that has it), `null` when the scene has none. The comparison takes the settings out of the changes of the entities. The game reads each by the rules of the spawn and puts it into its resource, or removes the resource for `null`.
2. **As a merge patch in the change of its entity**, as step 1 had it, merged into the resource by the game. The game would have to know which entity gives the resource; when that entity is removed or disabled, the setting of the next one is data that the game does not have.
3. **A message of its own** (`ToGame::Settings`). ADR-0115 decided that the settings travel in `Edit`; and a deleted entity with the settings, or its Undo, would be two messages for one step.

**Which settings.**

1. **Those that the engine reads**, `SCENE_SETTINGS` of the scene crate, which the built-in registry registers as settings. A setting that a game registered stays a change of its entity, and the game warns that it reaches it at the next Play, as in step 1: its code read it when it spawned the scene, and the engine cannot put it anywhere.
2. **Every setting of the registry of the game.** The editor does not have it: it knows the game's components from `Components.vtypes` (ADR-0028), which does not say which names are settings, and the engine could not apply them.

**How the render settings travel.**

1. **`ToGame::RenderChoices` with the choices whole**, which the game puts into the slots of its `RenderConfigResource` with `apply_to`, as it does with the file when it starts. Choices that the renderer refuses are a warning, and the game draws as before.
2. **A message that tells the game to read the file again.** The game reads a file between two frames; a game started without the project's folder, or with the editor's choices not yet written, would read other choices.
3. **The whole `RenderConfig`.** The editor does not know the features that the game added in code, nor its output; they would be lost.

**Choices that the renderer refuses.** The editor's Viewport draws them with the engine's defaults and says so; the game keeps what it draws with and writes a warning, which the Console shows: a running game whose frame changes to the defaults would show a frame that the user did not choose.

**A game in a window of its own** has no channel. A change of the render settings is written to the file, and a notice says that the game gets it at the next Play.

**The version of the channel.** A game of version 4 reads an edit with `settings` and leaves them out without a word, while the editor no longer warns about it; and it cannot read `RenderChoices`, which it writes to its log as a line that is not a message. So the version is 5, and the editor refuses a game of version 4, which Play builds anew.

### Decision

Option 1 in each.

- **`SceneEdit::settings`**, a map from the name of a setting to its data whole or `null`, left out of the JSON when empty, after `changed`; the game applies it after the entities:

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"Edit":{"scene":"…","settings":{"FogSettings":{"enabled":true,"density":0.05},"AmbientLight":null}}}` | the settings of the scene that a change changed |
  | `{"RenderChoices":{"surface":"Deferred",…,"bloom":false,…}}` | the render settings of the project, whole |

- **The comparison**: `SceneEdit::between` and `between_with_instances` take the names of `SCENE_SETTINGS` out of `set` and `remove` of each changed entity, leave out an entity that changed nothing else, and compare `scene_settings` of the documents before and after (their own entities, not those of instances). An added entity keeps its data whole, settings among them, as the spawner leaves them out.
- **The game**: `Edits::apply` puts the edit on the world, then the settings (`apply_edited_settings`): `read_edited_setting` reads each with the rules of `read_setting`; a field that the type does not have, data that it cannot read and a name that the engine does not know are each a `SettingWarning`, written as "An edit of the scene: …". `ToGame::RenderChoices` goes through `RenderConfigResource::apply_choices`, which validates the configuration before it takes it.
- **The editor**: `EditorSession::set_render_choices` sends the choices to the game in the Viewport, or keeps the last until the game's hello; with the game in its own window it gives the notice.
- **`CHANNEL_VERSION` is 5.**

### Consequences

- The fog, the ambient light and the frame of the renderer (bloom, shadows, smoothing, exposure, tonemapping) can be tuned in the game's picture during Play; a change is in the next frame, with no build.
- Deleting or disabling the entity that carries the settings takes them from the game, as a Play would.
- A setting that a game registered still reaches the game at the next Play.
- Render settings that the renderer refuses are drawn differently in the editor's Viewport (the defaults) and in the game (as before); both say so.
- The Inspector has no way to add the fog or the ambient light to an entity of a scene that has neither (they are settings, not components that the Add Component menu offers); a scene file that has them can be changed. That is outside this step.

## Step 4: Restart Scene

Issue #923. Checked on `develop` at 543a8d74. What the code gives:

- **The spawn of the scene of Play** is the request `Scenes::initial`, `Loaded` with the handle of its spawn; the entities that edits added are in it (step 2). `SceneSpawner::despawn` removes the entities of a spawn and their entries in `EntityIdMap`, and leaves an entity of another spawn, or one that the game made in code, that is under one of them, without a parent (`crates/vibe-scene/src/spawned.rs`).
- **Spawning a text scene** (`spawn_document`) spawns the entities, puts the settings of the scene into their resources, and keeps the document as a resource. Physics makes the bodies of new entities, and removes those of removed ones, at its next step (REQ-PHYS-004). The handles of assets that the scene names are those that the game has, so nothing is read again.
- **The editor knows the scene of Play as it is**, with the changes made during Play: they are changes of the scene (option 4.1 of ADR-0115).
- **The play controls** are Play (F5), Pause (F6) and Stop (Shift+F5), a group of three buttons in the top bar (REQ-EDITOR-101); the editor has no Play menu.

### Options considered

**What the message carries.**

1. **The scene whole**, `ToGame::Restart(SceneDocument)`: the game spawns what the editor has, with the changes of the Play, and does not read a file. The Courtyard is 0.24 MB of JSON on one line, on the loopback connection.
2. **Nothing**, and the game spawns again the scene that it was started with, which it reads again from `.vibe/Play/`: the editor would have to write the file again before each restart, and a restart would drop the changes made during Play, which Stop keeps.

**What the game removes.**

1. **The spawn of the scene of Play only**, with `SceneSpawner::despawn`: the entities of the scene and those that edits added. The game's resources, the scenes that it loaded itself and the entities that it made in code stay; an entity that it made under an entity of the scene stays under no parent.
2. **Every scene that the game loaded**, as `Scenes::change_to` does: a game that loaded a part of its level beside the scene of Play would lose it, although it is the game's state, not the scene's.
3. **The whole world**, and the game started again in its process: the startup systems would run again over resources that are there, and what a game keeps of its own (a score, a save) would go; that is what a new Play is for.

**A game that changed to another scene.** Its scene of Play is `Removed`. A restart spawns the scene of Play again, as the new state of the request; the other scene stays. Removing it too would guess what the game's scene changes mean.

**A scene that cannot be spawned.** The scene is checked (`SceneSpawner::check`) before the spawn is removed, so a scene that the game cannot read leaves the world as it was, with a warning.

**Where the command is.** A fourth button of the play group, after Stop, and the debugger's key for a restart, Ctrl+Shift+F5, beside F5 and Shift+F5 (REQ-EDITOR-050). It acts while the game plays in the Viewport; a game in its own window has no channel, and its restart is Stop and Play.

**The version of the channel.** A game of version 5 cannot read `Restart`; it writes the line to its log as not a message, and nothing happens. So the version is 6, and the editor refuses a game of version 5.

### Decision

Option 1 in each.

- **`ToGame::Restart(Box<SceneDocument>)`**, the active scene of the editor as it is:

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"Restart":{"format_version":…,"id":"…","name":"Courtyard","entities":[…]}}` | the scene of Play, whole, to spawn in place of the spawn of the scene of Play |

- **The game** (`Edits::restart`, `restart_initial_scene` in `crates/vibe-engine/src/scenes.rs`) checks the scene, removes the spawn of `Scenes::initial` when it is loaded, spawns the scene with `spawn_document`, and notes the new handle as the state of the request. It writes how long that took to its log, which the editor's Console shows: "Restarted the scene 'Courtyard': 327 entities in 3.9 ms" (the demo's game, as Play builds it). A restart before the game's first frame waits for it, in place of the edits that came before it. The entities that were told missing are forgotten.
- **The editor**: `EditorSession::restart_scene`, enabled while the game plays in the Viewport (`can_restart_scene`), sends the scene; before the game's hello it waits, in place of the edits before it. The scene, its history and its unsaved state do not change. The button "Restart Scene" (icon `arrow-counter-clockwise`) follows Stop in the play group, and Ctrl+Shift+F5 (Cmd+Shift+F5 on macOS) is its key.
- **`CHANNEL_VERSION` is 6.**

### Consequences

- A level is tried again from its start in milliseconds, in place of the second of a new Play and its build; the changes made during Play are in it.
- What the game keeps outside the scene stays through a restart. A game whose systems keep an entity of the scene in a resource finds that entity gone, as when it changes scenes; the demo finds its player again by its component.
- The play group has four buttons.

## Step 5: assets read again

Issue #924. Checked on `feat/923-restart-scene` at c3601a07 (pull request #993, step 4, not yet merged), on top of `develop` at 608e39f4. What the code gives:

- **Loading** (`crates/vibe-engine/src/asset_loading.rs`, `asset_loader.rs`) gives the file of each asset that is new to its store to threads (`read`: read and decode), and puts what they read into the store (`Loader::finish`). A model becomes loaded after the pictures that its file names as files of their own (`ModelImages`). An asset that is loaded or failed is never read again. The names of the assets are their paths in the project's folder (`AssetNames`, `AssetRoot`), such as `Content/Fetched/Materials/…/plastered_wall_diff_1k.jpg`.
- **The renderer keeps copies by handle**: the meshes of each model (`RenderState::models`), the textures of each picture (`Textures`, by `TextureId`, which names picture files and models), the bind groups of materials that show them, the pictures of sprites, and the maps of the sky picture (`SceneSky`). It frees them when an asset is removed (`free_copies`, REQ-ASSET-010; at the time of this record it looked at a count of removals of the engine, `AssetUses::removals`, and since REQ-ASSET-030 it asks the stores, `Stores::outdated`), and it makes the table of objects again only when an entity changed or a copy that it waited for is there.
- **The watch of the build in the background** (`session/background_build/watch.rs`, ADR-0114) is a thread that lists the files of the sources with their sizes and times twice a second, and compares each list with the one before (`Snapshot`, `changed_files`). No crate that asks the system for changes is in `Cargo.lock`.

### Options considered

**Where the file is read.**

1. **On a thread of the game**, as loading reads (REQ-ASSET-009), and the result is put into the stores between two frames. A large picture is decoded in tens of milliseconds, which would otherwise stop the game.
2. **Between two frames**, in the loop of the channel: simpler, but each changed picture stops the game for its decoding.
3. **By loading itself**: the asset is set to not loaded, and loading reads it as a new one. The asset is gone from the game while its file is read, and gone for good when the file cannot be read.

**What a file that cannot be read does.** It keeps the asset as it was, with a warning: a file that a tool wrote wrong, or that is being written, must not take away what the game shows. An asset that had failed is loaded when its file is mended.

**How the renderer learns of it.** A count of the reloads, beside that of the removals, with the handles of the last 256 assets read again (`AssetReloads`): the renderer drops its copies of each handle once, and makes the table of objects again, which asks for new copies from the stores. A change of the handle would need a change of every entity that names the asset, in the world and in the scene.

**Which kinds.** Models, pictures (of materials and of sprites), sky pictures and sounds, whose users read the store again: the renderer through the copies that it drops, a sound when it starts. Not fonts, whose glyphs the text keeps, nor sheets and tiles of tile maps, whose layers keep what they made of them: each would need its own way to drop what it keeps, and they change less often while playing.

**When the editor tells the game.** At the first look that finds the file as the look before did: a file that a program is still writing is not read half written. A change is told within a second. The import settings beside a file (`.vmeta`) tell the file that they are the settings of.

**What is looked at.** The project's content folders (`ProjectPaths::content_dirs`, `Content` by default), without hidden files and folders: not `.vibe/`, where Play writes, nor the sources, which the build in the background looks at.

**The version of the channel.** A game of version 6 cannot read `AssetChanged`; it writes the line to its log as not a message. So the version is 7.

### Decision

Option 1 in each.

- **`ToGame::AssetChanged { path }`**, the name of the file as the game names its assets:

  | From the editor (`ToGame`) | |
  |---|---|
  | `{"AssetChanged":{"path":"Content/Textures/wall.png"}}` | a file of the project's content changed |

- **The game** (`crates/vibe-engine/src/asset_reload.rs`): `rereading` finds the assets of the name that are loaded or failed; a thread reads them again with the reading code of loading (`reread`); between two frames `put_reread` puts each into its store through `Loader::finish`, keeps the asset when it cannot be read and warns, and notes the handles in `AssetReloads`. A model loads the pictures that its new file names and that are not loaded, and moves its uses from the pictures of before to them. The loop of the channel (`Rereads`) asks for what the threads read without waiting.
- **The renderer** (`drop_reloaded` in `render/state/scene_objects/freeing.rs`) drops the meshes of a reloaded model, the textures that show a reloaded picture or model and the bind groups that show them, the pictures of sprites and the maps of a reloaded sky, and makes the table of objects again.
- **The editor** (`session/content_watch.rs`): while the game plays in the Viewport, a thread looks at the content folders twice a second, with `Snapshot` and `changed_files` of the build in the background, and the session sends each settled change.
- **`CHANNEL_VERSION` is 7.**

### Consequences

- A texture or a model saved by another program is in the running game within about a second, with no Stop and Play. The game draws on while the file is read.
- A file that is broken keeps what the game showed, and the Console says why.
- Fonts, sheets and the tiles of tile maps that change reach the game at the next Play.
- The editor's own Viewport is not changed by this step: it keeps what it read of the files. The game in a window of its own, and a shipped game, are not told.

## Amendment of 2026-12-26 (issue #1421)

**Status of this amendment.** Proposed. Merging the pull request that adds it is the maintainer's acceptance.

Step 3 removes the resource of a setting for `null`, and a change of scene left the resources of the scene before. So a scene without fog had the fog of whichever scene came before it. A scene has the same settings whichever scene came before it now ([REQ-SCENE-025](../requirements/scene/REQ-SCENE-025.md), criterion 8), and an edit follows the same rule.

**Decision.** The engine notes beside each setting which scene or open world it is of, those that set it before and are still there, each with its value, and the value of the program: the one that was there when nobody held the setting (`crates/vibe-engine/src/scene_settings/held.rs`). A setting that is put is in force, whoever puts it. The engine settles the rest once, after the requests of a frame for scenes and worlds:

1. *What a game writes over the setting of a scene goes with that scene.* The value of the program is the one that is in the world when a scene or a world puts a setting that nobody holds: what `Game::resource` set, or what a system wrote while no scene had the setting. The engine cannot tell a fog that a system thickens for this scene from one that it means for all.
2. *A setting whose scene or world has left goes to the latest that stays and has it, in the same step.* The value that comes back is the one that was in the world when it was replaced, so as the game left it, and not the one of the file. When none has it, it stays until a scene is loaded or the header of a world, and goes back to the value of the program then. A cell or a layer of a world is not such a load. A game may remove a scene in one frame and load the next in another; the default would be seen in between.
3. *An open world keeps its settings* through a change of scene, until it is closed. From the frame in which it is asked to close it does not count as open, also while its parts are still being removed. The same holds for a scene from the frame in which it is asked to go gradually (`Scenes::remove_gradually`): how many frames its units take depends on the clock, and the settings do not.
4. *`null` in an edit* takes the setting of the scene of Play back at once, as when the scene never had it: the setting of another that stays, that of the program, or none. An edit with a value puts it in force, also over a scene that was loaded later, because the person who edits looks at it. While the scene of Play is not loaded, an edit of a setting is a warning: there is no scene whose setting it could be.

**Consequences.** A resource of a setting can go away at a change of scene, which it did not before. A system of a game that reads one takes `OptionalRes`. There is one list of the settings that can go back, filled by the function that puts them, so a new setting that is put in this way needs no entry elsewhere; a test checks it against `SCENE_SETTINGS`.
