# Study: The File Formats of the Engine

| Field | Value |
|---|---|
| Issue | #463 |
| Date | 2026-12-11 |
| State | Written. The maintainer answered on 2026-12-12; the decision is in [ADR-0017](../../docs/decisions/ADR-0017-file-formats.md) |

## Question

The maintainer asked on 2026-12-11 for one look at all file formats: those that the engine reads and those that it writes.

1. What does it mean to read models in other formats than glTF, such as FBX and USD?
2. The text files of a project are JSON and TOML. Should that change? Should the format be our own?
3. Should our files have endings of our own, and not a general one such as `.json`?
4. What do other engines do?

Question 4 is not answered here. A document in this repository does not name other engines. That part belongs in the private repository of comparisons, with a written plan that the maintainer accepts first.

## Today

Read from the code on `develop` at `06958f6`.

### Every file that is read or written

| File | Ending | Format | Written by | Read by |
|---|---|---|---|---|
| Scene | `.scene.json` | JSON, indented | The editor, `SceneDocument::save` | The engine, the editor |
| Autosave of a scene | `.<name>.scene.json.autosave` | JSON | The editor | The editor |
| Project | `vibe.project.toml` (the whole name is fixed) | TOML | The editor | The editor |
| Metadata of an asset | `.vmeta`, next to the asset | TOML | The editor, when it scans the folders of a project | The editor |
| Table of assets | `.vibe/AssetDb/registry.bin` | Ours, binary; the entries inside are JSON | The editor, after a scan | The editor |
| Pack of assets | `.vpack` | Ours, binary: chunks, compressed | The build step (`build_asset_pack_files`) | A game that is given a pack |
| Index of a pack | `.vidx` | Ours, binary | The same | The same |
| Model | `.gltf`, `.glb`, with `.bin` and pictures next to it | glTF 2.0 | Tools outside the engine | The engine at run time, the editor |
| Picture | `.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp`, `.tga` | By the `image` crate, from the bytes | Tools outside | The engine at run time, the editor |
| Picture of the sky | `.hdr` | Radiance HDR | Tools outside | The engine at run time |
| Texture for the GPU | `.ktx2`, in `.vibe/Cache/textures` | KTX 2.0 | The engine, once for each picture | The engine |
| Font | `.ttf`, `.otf` | OpenType | Tools outside | The game gives the bytes |
| Shader | `.wgsl` | WGSL | Us | Compiled into the program; not read at run time |
| Picture of a frame | `.png` | PNG | The engine, when asked | Tests and people |
| Settings of the editor | `preferences.json`, `recent_projects.json` | JSON | The editor | The editor |
| Sound | none | none | | `vibe-audio` plays nothing yet |

### What does not fit together

- **Two syntaxes for text.** A scene is JSON. The project and the metadata of an asset are TOML. The settings of the editor are JSON.
- **The game does not read the metadata.** The editor writes a `.vmeta` with a GUID for each asset. A game names an asset by its path, and the build step derives the GUID of a pack from the name (`guid_of_name`). REQ-ASSET-014 is the open requirement that joins the two.
- **The type of a scene file is not seen from its ending.** `AssetType::from_extension` takes the text after the last dot. For `level.scene.json` that is `json`, which is `Unknown`. The same function knows `scene`, `scn`, `mat`, `material` and `rhai`, and nothing writes a file with those endings.
- **The editor has its own code for the double ending** (`crates/vibe-editor/src/scene/file_name.rs`, and two places in `open_scene.rs` that cut `.json` and then `.scene`).
- **The type of a model is named after its format.** A model in memory is a `GltfScene`, with `GltfNode`, `GltfMesh`, `GltfMaterial` and `GltfTexture`. 28 source files name it. The glTF file is parsed at run time, in the game.
- **The model is not processed in the build step.** A pack carries the glTF file as it is, and the game parses it at load. Pictures are different: they are turned into GPU textures once and kept as `.ktx2`.

## Part 1: the syntax of the text files

### What a text file is for

A text file of a project is read by a person in a review and merged by git. The game does not read it when it ships: ADR-0011 decided that the text is the source and a binary form is built from it. So speed of reading matters little for the text form. What matters:

1. A change by a person gives a small diff that can be read.
2. Two changes to one file merge.
3. Saving a file that was not changed gives the same bytes.
4. A tool outside the engine can read and write it.
5. We can keep the parser and the writer correct with the people we have.

### The candidates

The study of scenes compared them for scene files ([section 2.3](study-scenes-and-large-worlds.md)). The table here says the same in short, for all text files of a project.

| Candidate | For | Against |
|---|---|---|
| JSON | Tools in every language. A schema can be made from the types. One value on a line when indented | No comments. No comma after the last element, so adding an element changes two lines |
| TOML | Comments. Good for a short file that a person writes | Data that is nested deeply becomes long. A scene is nested deeply |
| RON | Comments. Writes Rust enums directly | Slower. Few tools outside Rust. Limits with some `serde` attributes |
| YAML | Comments | Meaning depends on indentation. The Rust crates changed hands |
| A text format of our own | The best diff: one property on a line, in a fixed order. Comments if we want them | A parser, a writer, their tests and their documentation are ours to keep. No tool outside the engine reads it |

### Options

**A. Keep both: JSON for what a program writes, TOML for what a person writes.** A scene and the settings of the editor are written by the editor: JSON. The project file is short and a person edits it: TOML. The metadata of an asset is written by a program and sometimes edited by a person: it can be either. This is today, with the rule said aloud.

**B. One syntax: JSON everywhere.** One parser, one way to write, one way to make a schema. The project file loses comments.

**C. One syntax: a format of our own.** The best diff. The cost is permanent, and it starts before the first file is written: the parser has to give errors with line and column, the writer has to give the same bytes for the same data, and both need tests of the size of a small crate. Every outside tool (a script of a studio, a converter, a checker in CI) needs our library.

**D. JSON with small additions**, such as comments and a comma after the last element (the family of JSON5 and JSONC). The diff gets a little better. Tools that expect strict JSON no longer read the file, so most of the reason for JSON is lost.

### What the requirements already ask of the scene file

Some of what a format of our own would give is already asked for, in JSON:

- A fixed order of entities, components and fields, so that the same scene gives the same bytes (REQ-SCENE-017, and the measurement in the study of scenes).
- One value on a line, because the file is written with indentation.
- A number of the format version in the file (`SCENE_FORMAT_VERSION`).

What JSON cannot give: comments, and a diff of one line when an element is added at the end of a list.

## Part 2: endings of our own

A file ending is separate from the syntax inside. The file can stay JSON and end in something else.

| | A general ending (`.scene.json`) | An ending of our own |
|---|---|---|
| A text editor colours the syntax | Yes, with no setting | After one line of setting in the editor, or a line in `.gitattributes` for the web view |
| The operating system opens the file with our editor | No: it is a JSON file like any other | Yes |
| Rules in git for the type (`.gitattributes`: merge, diff, line endings) | Possible with `*.scene.json` | Possible |
| A general tool that formats or checks every `*.json` of a repository changes our file | Yes. A formatter can change the order or the indentation, and the file no longer has the bytes that the engine writes | No |
| `AssetType::from_extension` sees the type | No, the ending is `json` | Yes |
| The code needs special handling for two dots | Yes, in three places today | No |

The cost of a change: every scene file of every project is renamed once. The reader can take both endings for a time and the editor can write the new one. Today there are two scene files in this repository and no game outside it that we know of, so the cost is as low as it will ever be.

Which endings is a choice of names, and names are the maintainer's. The pack already uses the pattern of a `v` and a short word: `.vpack`, `.vidx`, `.vmeta`. Following it, a scene would be `.vscene` and a project `.vproject`. The fixed name `vibe.project.toml` allows one project in a folder and gives the file the same name in every project; an ending allows `mygame.vproject`.

## Part 3: models in other formats than glTF

### What it means

Reading a second format is not a second loader next to the first. Three things come first:

1. **A type for a model that is not named after a format.** Today every user of a model reads `GltfScene`. A second format either produces a `GltfScene`, which is then a wrong name, or every user learns a second type.
2. **Reading at build time, not in the game.** A reader of FBX or USD is large, and some are in C or C++. It does not belong in a shipped game, and not in a browser. The build step reads the source file and writes the model in one form of ours into the pack. The game reads only that form. glTF then goes the same way.
3. **Rules for what does not fit.** Each format has things that the engine has no place for. The importer has to say what it dropped, as warnings that are values.

This is the same shape as pictures today: many source formats, one form for the game (`.ktx2`), made once.

### What glTF gives that the others do not

glTF 2.0 was made for delivery to a renderer: one meaning for each field, metres, Y up, right-handed, and a material model that is the one of the renderer (metallic and roughness). The engine reads it with the `gltf` crate (MIT or Apache-2.0, Rust).

### FBX

- **What it is.** A format of one company, without a public specification. Binary and text variants, many versions. It is what many tools for models and animation export, and what many bought assets come in.
- **The official library** is closed. Its licence is an agreement with the company, not an open-source licence; the summaries that were found say that it is not transferable and that a project with open source links to the download and does not ship the library. The licence text itself was not read for this study. It does not fit an MIT engine.
- **`ufbx`**: a reader in one C file, MIT or public domain. There are Rust bindings (`ufbx` on crates.io, 0.11.7, MIT or Unlicense). It reads; it does not write. It is C, so the build needs a C compiler. That is acceptable for a tool of the build step and not wanted in the game.
- **`fbxcel-dom`**: Rust, MIT or Apache-2.0, version 0.0.10. Its version number says that it is not finished.
- **What does not fit.** Units and the up axis differ from file to file and have to be converted. Materials are of older models (Phong, Lambert) and are translated to metallic and roughness by guessing. Animation is in curves on separate properties. Some exporters add helper nodes for pivots.

### USD

- **What it is.** Three file kinds: `.usda` (text), `.usdc` (binary), `.usdz` (an archive of the two with pictures). USD is more than a format for a model: a scene is composed from layers, references, variants and overrides, and the result is only known after composition.
- **The reference library** is large C++ with many dependencies.
- **`tinyusdz`**: C++14 with no dependencies outside the standard library. Its own description says that loading of `.usda` and `.usdc` works. How much of composition it does, and its licence, were not checked in this study.
- **`openusd`**: Rust with no C++, MIT, version 0.9.0, reads and writes the three kinds. Its own text says that the interface is not stable before 1.0. It asks for Rust 1.96.
- **Two possible scopes.** (a) Read the geometry and the preview material (`UsdPreviewSurface`, which is metallic and roughness) of a file that is already flattened: comparable to FBX in size. (b) Read composed scenes with layers and variants: this is a second scene system, and it overlaps with our own scenes (instances and overrides, ADR-0011). Scope (b) is a decision about what a scene is, not about a file format.

### Other formats

OBJ is geometry with simple materials, no hierarchy and no animation; a small reader exists in Rust. It is useful for test data and little else.

### Size of the work, in order

1. A type for a model that is not named after glTF, and the build step writes it into the pack. No new format yet. This is the large part, and glTF alone already gains from it: the game no longer parses JSON and decodes buffers at load.
2. FBX through `ufbx`, in the build step only: geometry, hierarchy, materials by translation, then skins and animation when the engine has them.
3. USD scope (a), after a decision that scope (b) is not wanted.

Nothing of this was built or measured for the study. The statements about the libraries are from their own pages and from crates.io on 2026-12-11.

## What I recommend

These are my proposals. None is decided.

1. **Text syntax: option A, said as a rule.** JSON for files that a program writes (scenes, metadata, settings). TOML for the one file that a person writes (the project). Not a format of our own: REQ-SCENE-017 already gives most of the diff quality, and the permanent cost of a parser is not paid back while the engine has no users with large scenes.
2. **Endings of our own, now**, while two scene files exist: one ending for a scene and one for a project. The reader takes the old ending for a time.
3. **Models: step 1 of the list above before any new format**, as a requirement of the asset area. FBX after it. USD only in scope (a), and only when someone needs it.
4. **Correct `AssetType::from_extension`** together with the endings: it names endings that nothing writes and does not see a scene.

## For the maintainer to decide

1. Text syntax: A, B, C or D.
2. Endings of our own: yes or no; if yes, the names.
3. Whether the model work (a type of our own, written by the build step) becomes requirements now, and where it stands in the order next to step 2 of ADR-0011.
4. Whether the comparison with other engines is wanted. If yes, the next step is a plan in the private repository.

## Sources

- The code of this repository at `06958f6`.
- [Study of scenes and very large worlds](study-scenes-and-large-worlds.md), sections 2.1 to 2.3, and [ADR-0011](../../docs/decisions/ADR-0011-scenes-and-worlds.md).
- crates.io, read on 2026-12-11: `gltf` 1.4.1, `ufbx` 0.11.7, `fbxcel-dom` 0.0.10, `openusd` 0.9.0.
- The pages of the projects: <https://github.com/ufbx/ufbx>, <https://github.com/ufbx/ufbx-rust>, <https://github.com/lighttransport/tinyusdz>, <https://github.com/mxpv/openusd>.
- Summaries of the licence of the official FBX library on the forum of its company (<https://forums.autodesk.com/t5/fbx-forum/about-fbx-sdk-2020-license/td-p/11655924>). The licence text was not read.
