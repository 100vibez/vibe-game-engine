# ADR-0120: An edit of the scene is a list of the parts of each entity that changed, enabled is an entity added or removed, and a Play in the Viewport keeps a history of its own

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | Issue #920, step 1 of [ADR-0115](ADR-0115-changes-to-a-scene-reach-the-running-game.md); REQ-SCENE-046, REQ-SCENE-047, REQ-CORE-021, REQ-EDITOR-261, REQ-EDITOR-262 |
| Follows | [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md) and [ADR-0112](ADR-0112-frames-as-iosurfaces-on-macos.md): version 3 of the channel |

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

- **The comparison** is `SceneChanges::between(before, after)` in the scene crate: the entities that the spawner spawns of each, by id. An entity spawned in both gives an `EntityEdit` of the parts that differ (`EntityEdit::between`); one spawned only after is `added`, only before `removed`; an instance of another scene file is both. `EntityEdit::of_transform` gives the edit of a frame of a drag, for the dragged entities only. The editor's Viewport (`SceneRenderer::show`) uses the same comparison for its moves.
- **The application** is `SceneSpawner::apply_edit`, through the registry of the world: an entity by its id in `EntityIdMap`, an entity of an instance by its derived id; the name, the tags, the parent (with `ParentId` and `ChildrenIds` as the spawner links them), each part of the transform, and each component: its data in the world, as its type writes it, patched and read again with `ComponentRegistry::spawn_reporting`, with the `EntityIdMap` of the world for its `EntityRef`s; a removal by `ComponentRegistry::remove_component`. `ComponentRegistry::component_value` and `ComponentRegistry::is_writable` are new. What cannot be applied is an `EditWarning` and the rest applies: an entity that is not in the world (once per entity in the game's output), a parent that is not, an unknown component, data that the type cannot read, a field that it does not have, a setting of the scene (step 3), and a type that cannot be read back.
- **A field whose value after is `null` inside an object** is removed by a merge patch (RFC 7386, section 1); the type then reads it as a field that is left out, which for an `Option` is `None`. The components of the engine write no `null` but for an `Option` that is `None`.
- **Entities added, removed, enabled and disabled** stay in the scene and are not sent; the editor says in the Console that the running game shows them from the next Play. Step 2 sends `SceneChanges::added` and `SceneChanges::removed`.
- **The editor** compares the scene before and after each change that goes through `EditorSession::execute_command`, `undo` and `redo`, while the game plays in the Viewport, and sends the edit; a gizmo drag sends the transforms of the dragged entities at each frame of the drag, and its end records one undo step, which sends nothing more. The game applies an `Edit` between two frames, as it applies `Size`.
- **Where the game plays is decided when Play starts**: in the Viewport when the project names a program and "Play in a Window" is off. The scene is editable during Play only then (`EditorSession::scene_editable`); with the game in its own window, or without a program, it is refused as before, and the notice and the tab of the frame of play mode say why.
- **Stop** keeps the edits when `play.keep_edits` is on (the default): the steps of the Play are on top of the history of before, the selection of the Play stays, and Edit > Undo Changes Made During Play puts the scene of before Play in place as one step (`ReplaceSceneCommand`), until the scene changes again. With the preference off, Stop puts back the scene, its history, its selection and its unsaved state.

## Consequences

- A change of a light, a material, a component of the game or a transform is in the game's next frame; what the game changed elsewhere stays.
- Undo during Play goes back to the start of the Play, not further; after Stop, Undo goes on into the steps of before Play.
- Enabling or disabling an entity, adding, removing, duplicating and pasting change the scene during Play and reach the game only at the next Play, until step 2.
- The gizmo is not drawn over the game in the Viewport (REQ-EDITOR-250, criterion 3), so during Play an entity is moved with the fields of the Inspector, whose drag sends at each frame as a gizmo drag does. A gizmo over the game would need the game's camera in the editor.
- The settings of the scene (ambient light, fog) are warnings in the game until step 3.
- `ToGame` has a variant more; a change of `SceneEdit` changes `CHANNEL_VERSION`.
