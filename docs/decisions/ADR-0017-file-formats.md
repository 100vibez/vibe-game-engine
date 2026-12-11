# ADR-0017: File formats: the syntax of text files, endings of our own, and models from other formats

| Field | Value |
|---|---|
| Status | Proposed. The maintainer chose the options below on 2026-12-12 (issue #463). Merging the pull request that adds this record is the maintainer's acceptance of how it is written |
| Date | 2026-12-12 |
| Serves | Issue #468. New requirements: REQ-SCENE-032, REQ-ASSET-015 to 018 |

## Context

The maintainer asked for one look at every file that the engine reads and writes. The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-file-formats.md) has the table of those files and found:

- **Two syntaxes for text, with no rule.** A scene and the settings of the editor are JSON. The project file and the metadata of an asset (`.vmeta`) are TOML.
- **A scene file ends in `.scene.json`.** Every tool takes it for general JSON. The code that finds the type of a file from its ending sees `json` and does not know a scene. The editor has its own code for the two dots, in three places.
- **The project file has one fixed name,** `vibe.project.toml`, the same in every project.
- **A model in memory is named after glTF** (`GltfScene` and four more types), in 28 source files and in the public API. The game parses the glTF file when it loads, also from a pack. Pictures are different: they are processed once into a form for the GPU.

## Options considered

The study describes them. In short:

**Syntax of text files.** A: JSON for what a program writes and TOML for what a person writes, said as a rule. B: JSON everywhere. C: a text format of our own. D: JSON with comments and trailing commas.

**Endings.** Keep the general endings, or endings of our own with the same syntax inside.

**Models.** Add a reader for each new format next to the glTF reader, in the game. Or: one type for a model that belongs to the engine, written into the pack by the build step, with the readers of source formats in the build step only.

## Decision

### 1. The syntax of a text file follows who writes it

- **A file that a program writes is JSON.** It is strict JSON, with no comments, written with indentation, with a fixed order of its fields, so that the same data gives the same bytes (REQ-SCENE-017 for scenes).
- **A file that a person writes is TOML.** Today that is one file: the project file.
- **No text format of our own.** A parser, a writer and their tests would be ours to keep, and no tool outside the engine would read the files.

| File | Written by | Syntax |
|---|---|---|
| Scene | The editor and code | JSON, as today |
| Settings of the editor | The editor | JSON, as today |
| Metadata of an asset (`.vmeta`) | The editor | JSON. It is TOML today and changes, with no reading of the old form (REQ-ASSET-016) |
| Project | A person, and the editor when it makes a project | TOML, as today |

A new text file takes its syntax by this rule.

### 2. Files of the engine have endings of our own

- A scene file ends in **`.vscene`** (REQ-SCENE-032).
- A project file ends in **`.vproject`**, with a name that the project chooses, such as `mygame.vproject` (REQ-ASSET-015).
- The syntax inside does not change with the ending.
- **The form of an ending:** a `v` and one short word, with no second dot. The pack (`.vpack`), its index (`.vidx`) and the metadata of an asset (`.vmeta`) have it already.
- **The old names are not read.** The change that brings an ending renames the files of this repository, and from then on only the new name is a scene or a project. Nothing is kept for files of before: the engine is in heavy development and no game has to keep working across the change (the maintainer, in pull request #469). The same holds for `.vmeta`: after its change, a file in TOML is not read.
- The code that finds the type of a file from its ending knows the endings that the engine writes, and names none that nothing writes.

### 3. A model has a type of the engine, and the build step writes it

1. **A model in memory has a type that is not named after a file format** (REQ-ASSET-017). The glTF reader produces it. Nothing outside the reader names glTF.
2. **The build step writes a model into the pack in a form of the engine** (REQ-ASSET-018). A game that is given a pack loads that form and does not parse the source format. A game without a pack reads the glTF file, as today. The two ways have to give the same model, and a test compares them, as for scenes (REQ-SCENE-028).
3. **A reader of another source format runs in the build step and in the editor, never in a game.** The first one, when it is wanted, is FBX through the `ufbx` library (MIT or public domain), which is C.
4. **USD** is read only as a flattened file: geometry and the preview material. A scene that is composed from USD layers, references and variants is not planned: scenes with instances and changes are our own (ADR-0011).

### 4. No comparison with other engines

The maintainer decided that it is not needed now. If it is wanted later, it starts with a plan in the private repository of comparisons.

## Order

| # | Work | Touches | Requirements |
|---|---|---|---|
| 1 | The ending `.vscene`, and the type of a file from its ending | `vibe-scene`, `vibe-assets`, `vibe-editor`, the examples, the docs | REQ-SCENE-032 |
| 2 | The ending `.vproject` | `vibe-assets`, `vibe-editor` | REQ-ASSET-015 |
| 3 | `.vmeta` in JSON | `vibe-assets` | REQ-ASSET-016 |
| 4 | A type for a model that is not named after a format | `vibe-assets`, `vibe-engine`, the renderer | REQ-ASSET-017 |
| 5 | The build step writes a model into the pack | `vibe-assets`, `vibe-engine` | REQ-ASSET-018 |
| 6 | A reader of FBX in the build step | The build step | Written when it is wanted |

- Lines 1 to 3 are small and do not depend on each other.
- Lines 4 and 5 start after step 2 of ADR-0011 is built (REQ-SCENE-026 to 031), as the maintainer decided. Line 5 needs line 4.
- Line 4 changes files of the rendering area. It starts when no open pull request of the rendering work changes the same files, as lines 3 to 5 of ADR-0013 did.
- Line 3 goes well together with the names with a GUID (REQ-ASSET-014), which read the same file.

## Consequences

- Every scene file is renamed once. Today that is two files in this repository. A project outside it renames its scene files and its project file by hand, and lets the editor write its `.vmeta` files again.
- A formatter or a checker for every `*.json` of a repository no longer changes a scene file.
- A text editor colours a `.vscene` file as JSON only after it is told to. The documentation says how, for the common editors and for the web view of git (`.gitattributes`).
- There is one name for each kind of file, and no code for an older one.
- After line 5 there are two ways to load a model, from a file and from a pack, and a test that they agree. The same is true of scenes after step 2 of ADR-0011.
- A game that runs only from a pack no longer needs the parser of a source format. Leaving the parser out of such a program is a later choice; it would make the download of a game on the web smaller.
- A new source format for models costs a reader in the build step, and nothing in the game.

## Not decided here

- The form of a model in the pack. It is designed with REQ-ASSET-018.
- The form of a picture in the pack (the note of REQ-ASSET-012).
- The names of the types of a model. They are choices for the maintainer in the pull request of REQ-ASSET-017.
- Formats of sound. `vibe-audio` plays nothing yet.
- Whether the operating system opens a `.vscene` or a `.vproject` with the editor. That is a matter of installing the editor.
