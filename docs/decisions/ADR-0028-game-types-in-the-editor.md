# ADR-0028: The game writes a description of its components for the editor, and play mode starts the game

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#580) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-EDITOR-073 to REQ-EDITOR-077. Issue #573, lines G7 and G8 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558) |

## Context

A game registers its own components (`Game::register_component`, `crates/vibe-engine/src/game.rs`), and the levels of the demo are built from them: `Pickup`, `PressurePlate`, `Door`, `LevelExit` and others. The editor cannot add them. Checked on `develop` at 2455b9b:

- Add Component offers nine built-in components, from a list in the editor (`crates/vibe-editor/src/session/components.rs`). The text components `TextOnScreen` and `TextInWorld`, which the scene crate registers, are not in it.
- A component that is in a file already is kept, and the Inspector changes its flags, numbers, texts and lists of numbers, by what the JSON value is. Anything else is shown as text.
- The tags of an entity are kept and not shown.
- The editor is one program. It links `vibe-engine` for its viewport (ADR-0018), and so it knows the types of the engine. It does not know the code of a game.

The editor has to learn two things about a type of a game: its name and the data of a new component, and what each field holds. JSON does not say the second. An `EntityRef` is written as a text, the id of an entity (`crates/vibe-scene/src/entity_ref.rs`); a colour, a position and a list of numbers are all lists of numbers; a variant of an enum is a text; the path of an asset is a text. An `Option` that is `None` is `null`.

Play mode (G8) depends on the same choice. To run the systems of a game, play mode needs the code of the game, and the way the editor learns the types decides where that code is. This record decides both; the issue builds only the types.

### How shipped engines do it

Five shipped engines were looked at. Two of them are written in Rust, and one of those two has no editor. What each of them does, with the sources, is kept outside this repository.

- **How the editor gets the code of a game.** In three of the four with an editor, the editor loads the code of the game as a library: compiled scripts in one, a module of native code in another, a shared library of native code in the third. In the fourth, written in Rust, a project has crates for the game, for the editor and for the programs that run the game; the game is a plugin that the editor crate links, so the editor knows its types.
- **How the editor learns the fields.** One shows a field that is public or marked for it, and has a type that the engine can write. One runs a tool of its own over the headers before the compiler, which writes the code of the reflection for each marked class and property; a property marked for editing is shown. In one, the classes of the library tell the engine their properties when they are registered, and a script marks the properties that are saved with the scene and edited. In the engine without an editor, a type with a derive macro is in a registry of types at run time, registered by itself in the newer versions, and scenes are read through it.
- **When the code changes.** One compiles the changed scripts, writes its objects out, unloads the old code, loads the new and reads its objects back. One can patch the code of the running editor; without making its objects again, large changes usually crash it. One runs a script in the editor when the script asks for it, with no safeguard against breaking the editor. In the Rust engine with an editor, reloading the game as a library while the editor runs needs `-C prefer-dynamic=yes`, and its book calls it new and experimental.
- **Where the game runs in play mode.** Two run it in the editor. One of them no longer reloads the code on entering play mode by default, and says that its coming runtime has no such reload; the other can also start the game outside the editor. Two run it in a separate process. One of them does so also when the window of the game is shown inside the editor, so that a game that crashes does not take the editor down; it shows the window inside the editor in its newer versions, on Linux, Windows and Android first and on macOS one version later. The other, in Rust, builds the game with Cargo and then runs it.
- **What the editor sees of the running game.** One shows and changes the objects of the running game in a panel of the editor. The engine without an editor has a protocol by which a tool talks to a running app with JSON-RPC over HTTP; one of its methods gives a description of each registered type with its fields. The prototypes of an editor for that engine, archived in 2026, planned an editor that is a program of its own and does not inspect the running process, and left open how it learns the types of a game.

Rust has no stable ABI: the layout of a type can change with each compilation ([type layout](https://doc.rust-lang.org/reference/type-layout.html)), and the project does not plan to promise one ([safe linking](https://goals.rust-lang.org/2025h1/safe-linking.html)). A library of Rust types loaded by another program has to be built by the same compiler with the same settings, or go through C types or a crate such as `abi_stable` ([abi_stable](https://docs.rs/abi_stable/latest/abi_stable/)).

## Options considered

### 1. How the editor learns the types of a game

1. **The game writes a description, and the editor reads it.** The game describes each type in its registry, and writes the descriptions into a file of the project; the editor reads the file. The editor stays one program that runs no code of the game. A description can be out of date when the game has changed and not written it again.
2. **The game is built into the editor.** Each game builds an editor of its own: a program that links `vibe-editor` and the crate of the game. The editor then has the Rust types. Every game has to make that program, every change of the game links the whole editor again, and the editor that a user starts is not the one in the repository.
3. **The editor loads the game as a library.** Two of the engines that were looked at do this with C++. Rust has no stable ABI: the game would have to be built by the same compiler with the same features, or pass its types through C, or through `abi_stable`, a new dependency. A crash of the game is a crash of the editor. Unloading a Rust library that has made threads or statics is not safe.
4. **The editor reads the source of the game.** It parses the Rust code, as the tool of one engine does with the headers of C++. It does not see what a macro makes or what `serde` attributes change, and would have its own rules for what a type is written as.
5. **The editor asks the running game.** The editor starts the game and asks it over a socket. A protocol, a server in every game, and a running game to add one component.

### 2. What a description says

1. **The data of a new component and the kind of each field that the data does not show**: a choice and its texts, a vector, a colour, the path of an asset and its endings, a list of numbers, an entity. The rest is told by the value: `true` is a flag, `1.5` a number, a text a text.
2. **The whole type**, every field with its kind, made by a derive macro from the Rust type. A new crate for the macro, and a model of every Rust type that `serde` can write.
3. **Only the data of a new component.** The editor guesses everything else. An `EntityRef`, a colour or a choice cannot be told from a text or a list.

### 3. Where the description is kept

1. **In the project, as a file kept in git**, `Components.vtypes` in the folder of the project. The editor works on a project that is checked out, with no Rust tool and no build. A change of the types of the game is seen in the diff of the file. The file can be out of date, and a test of the game can check that it is not.
2. **In `.vibe/` of the project, not kept in git**, written again by the editor whenever it opens the project. Never kept in git, so never out of date in a commit, but the editor has to build and run the game before it can show a component of it.

### 4. How play mode runs the game (G8)

1. **In the editor's process.** It needs the code of the game in the editor: options 1.2 or 1.3. The world of the editor and the world of the game are one; a crash of the game is a crash of the editor.
2. **In the process of the game.** The editor writes the scene as it is, saved or not, into a file, and starts the program of the game on it; Stop ends the program. The scene of the editor is not touched, so it is as it was after Stop. The game shows itself in a window of its own at first.

## Decision

Option 1 for how the editor learns the types, option 1 for what a description says, option 1 for where it is kept, and option 2 for play mode. The choices go together: the editor runs no code of a game, for the types and for play.

- **`ComponentType`** (in `vibe-scene`) is the description of one type: its name, `default`, the data of a new component, and `fields`, the kinds of the fields that the data does not show, by their path (`opened_by`, or `look.color` for a field of a field). **`FieldKind`** is one of `Number`, `WholeNumber`, `Flag`, `Text`, `Choice` with its texts, `Vector`, `Colour`, `Asset` with the endings of its files, `Numbers` and `Entity`. `ComponentType::of::<T>()` takes the data from `T::default()`.
- **The registry describes**: `ComponentRegistry::describe`, and `component_types()` gives the descriptions of the registered types. `register_with_defaults` describes its type from `T::default()`. The scene crate describes the built-in components of the engine, with the colours of the lights and the material, the directions of the lights, the pictures of the material and the sky, and the places, the alignment and the font of the text components.
- **A game describes** with `Game::describe_component`, and writes the file with `Game::write_component_types(path)`. **`Game::run`** writes it into the file that the environment variable `VIBE_WRITE_COMPONENT_TYPES` names, and returns at once without a window. A variable and not an argument, because the arguments belong to the game (the demo takes the folder of its project, ADR-0023).
- **The file** is `Components.vtypes` in the folder of the project (`COMPONENT_TYPES_FILE`): JSON written by a program, with an ending of our own (ADR-0017), with `version` 1 and the types sorted by name. It holds the types of the engine too, so it is all that the game reads. It is kept in git.
- **The editor** knows the types of the engine from its own registry (`vibe_engine::component_registry`), and reads the file of a project when it opens the project. A type of the file with the name of a type of the engine is left out. Add Component offers the built-in components, now with `TextInWorld` and `TextOnScreen`, then the described types of the game. The Inspector shows each field of a described component with the field of its kind, and a field that the data leaves out with its default. A file that cannot be read is a warning in the Console; the editor goes on with the types of the engine.
- **Play mode** (G8) will start the program of the game on the scene: the editor writes the open scene into a file under `.vibe/`, and starts the game with that file as its first scene; Stop ends the program. The program is named in the project file, in a section that G8 adds. The same program, run with `VIBE_WRITE_COMPONENT_TYPES`, writes the types; so G8 also lets the editor write the file again before it plays, and when the user asks.

The public names are for the maintainer to choose: `ComponentType` with `of`, `new`, `field` and `kind_of`; `ComponentTypes` with `new`, `get`, `and_missing_from`, `read`, `write`, `to_text` and `from_text`; `FieldKind` with `choice_of` and `asset`; `ComponentTypesError`; `COMPONENT_TYPES_FILE`; `COMPONENT_TYPES_VERSION`; `ComponentRegistry::describe`, `description` and `component_types`; `Game::describe_component`, `component_types` and `write_component_types`; `WRITE_COMPONENT_TYPES`; and in the editor `EditorSession::component_types`, `component_type`, `set_game_component_types`, `addable_game_components`, `add_game_component`, `project_assets`, `add_entity_tag` and `remove_entity_tag`.

## Consequences

- A game describes a type once more than it registers it. A type with `Default` is described in one line; a field that the editor cannot tell from its value needs one call of `field`. A type that is registered and not described is not offered; one that is in a file is still shown, by its values, as before.
- The file is out of date after a change of the types until the game writes it again. Until G8 the user does that with `VIBE_WRITE_COMPONENT_TYPES=<project>/Components.vtypes cargo run -p <game>`, and opens the project again. The demo will check its file in a test, as soon as it has components.
- A type whose `Deserialize` asks for every field cannot read a component that the scene writes without some of them. The editor writes only what the user changes, so such a type is registered with `register_with_defaults`, or has `#[serde(default)]`.
- The editor never runs the code of a game. A game that crashes in play mode does not end the editor, and the editor needs no build of the game to open its project. In exchange, play mode shows the game in its own window, and values that change while it plays are not seen in the editor until a protocol for that exists.
- Starting play mode costs the time to build the game, when it has changed, and to start it: seconds, where a play mode in the process starts at once.
- The kinds are what the editor needs today. A range for a number, a text over several lines, a list of entities or of vectors, and an enum with data are not kinds yet; such a field is shown by its value, and as text when it is not a flag, a number, a text or a list of numbers.
- The editor's viewport and the game read the same built-in descriptions, because both take them from the registry of the engine.

## Not decided here

- How the editor starts the game, and where the project file names the program (G8): decided in [ADR-0033](ADR-0033-play-starts-the-program-of-the-game.md). Whether the window of the game is later shown inside the editor.
- A derive macro that writes the description from the Rust type.
- Whether the editor sees the values of the running game.
- Checking the version of the engine that wrote the file.
