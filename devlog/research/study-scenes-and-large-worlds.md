# Study: Scenes, Very Large Worlds and the Format of Scene Files

| Field | Value |
|---|---|
| Issue | #230 |
| Date | 2026-12-06 |
| State | Written; the decision is [ADR-0011](../../docs/decisions/ADR-0011-scenes-and-worlds.md), accepted on 2026-12-05 |

## Question

Before the proposed scene requirements are implemented: does the scene system need a different architecture, so that a game can have a very large world? And is a scene file text, binary, or both?

The maintainer asked for this on 2026-12-06. If a large change is needed, it is to be made now, before the implementation goes on.

## Today

Read from the code on `develop` at `0e6ceb3`.

### What a scene is

- A scene is one `SceneDocument` (`crates/vibe-scene/src/document.rs`): an id, a name and one list of entities. It has no number that says which version of the format it is.
- An entity (`EntityData`) has a UUID, a name, an optional parent UUID, a transform, an `enabled` flag, tags, and components. The components are a map from the name of a component to a JSON value; nothing checks them until the spawner reads them.
- A transform is three `f32` vectors and a quaternion. Positions are 32-bit floats everywhere, in the file and in the world.
- A scene cannot refer to another scene. There is no prefab, no instance of a scene inside a scene, and no override.
- An entity cannot refer to another entity from a component in a way that the spawner resolves. The parent is the only reference.

### The file

- One file, JSON, written with indentation (`SceneDocument::save`). The same data model is the only one: the editor, the scene builder and a game read and write it.
- The components of an entity are kept in a hash map, so their order in the file changes from one save to the next. Saving a scene that was not changed gives a different file, and a diff in git shows lines that moved for no reason.
- Reading is `read_to_string` and then `serde_json::from_str`: the whole file is in memory as text, then the whole document is in memory as values.

### In a game

- A game has one initial scene, from a file, from text built into the program, or from a document made in code (`crates/vibe-engine/src/game.rs`). On the web the text is built into the program.
- `SceneSpawner::spawn` creates every entity of the document in one call, in one frame, on the main thread. A second pass sets the parents.
- There is no call that loads a second scene, removes a scene, or loads part of one. `SceneSpawner::despawn` removes what one spawn created.
- The spawner knows seven component types by name in a fixed `match`. `ComponentRegistry` exists and nothing uses it (REQ-SCENE-006).
- The document stays in the world as a resource after the spawn, next to the entities made from it.

### Asset packs

The asset system has a binary pack (`.vpack`: chunks, aligned, compressed with zstd or LZ4, with an index sorted by GUID) and a type id for scenes. No code puts a scene into a pack or reads one from it.

### Measured

A scene of cubes, each with a `Mesh` and a `Material`, built with the scene builder. Release build, one run, on the development machine (Ryzen, 64 GB). Only the scene code: nothing is drawn.

| Entities | File, indented | File, compact | Write | Read | Spawn | Memory of the document | One `get_entity` |
|---|---|---|---|---|---|---|---|
| 10 000 | 8.5 MB | 3.7 MB | 23 ms | 35 ms | 10 ms | 29 MB | 5.5 µs |
| 100 000 | 84.7 MB | 36.7 MB | 181 ms | 256 ms | 120 ms | 235 MB | 63 µs |
| 1 000 000 | 847.7 MB | 368.0 MB | 1.89 s | 2.91 s | 1.27 s | 2 581 MB | 1.97 ms |

- About 850 bytes of file and 2.6 kB of memory for one entity with two small components.
- Reading runs at about 290 MB of text per second. A world of a million entities takes more than four seconds to read and spawn, during which the game shows nothing, and holds 2.6 GB for the document alone.
- `get_entity` walks the list. The editor calls it for most operations, so an operation on many entities grows with the square of the scene.
- Saved twice, the same document gave two different files in every row.

### What follows from it

The system fits a scene of some thousands of entities that is loaded once. Four things stop it long before a very large world:

1. **All or nothing.** A scene is loaded whole, at once, on the main thread.
2. **One file.** Two people cannot work on one scene without a conflict, and the file of a large scene cannot be reviewed.
3. **Positions in `f32`.** Far from the origin an `f32` cannot hold a position finely enough.
4. **No reuse.** Without instances of a scene inside a scene, a thing that appears a thousand times is written a thousand times.

## 1. What a very large world asks of a scene system

Collected from published talks and papers, which are listed under [Sources](#sources), and from the documentation of engines. This repository does not name other engines: a claim marked **[E]** comes from such documentation, and the page it comes from is in the private repository of comparisons, with what each engine does. A claim that was not verified is marked so.

### 1.1 Loading a part of the world

Only the content near a **streaming source** (the camera, a player, a place the game asks for) is in memory. The rest is loaded and removed in the background.

| Choice | Variants |
|---|---|
| Unit that is loaded | A cell of a fixed grid; a cell of a grid with levels, where each level has cells twice as large; a volume or a named group that the game turns on |
| Which cell an entity is in | By the centre of its bounds. In a grid with levels, the level is the lowest whose cell is at least as large as the entity, so that large things are in coarse cells and load from further away |
| What is never unloaded | Content marked as not spatial: managers, game logic, the sky |
| What the game can override | Named layers ("the village after the fire") that are on or off whatever the distance |
| When it is decided | The cell of an entity is computed by a build step, not written by a person |

What makes it work without a pause:

- **A header that is read alone.** For each cell: bounds, size of its data, what it depends on. The world is known without reading any cell [E].
- **Work off the main thread.** Reading, decompressing and preparing data run on other threads at low priority; the main thread only makes a prepared cell active. No work of a frame waits for streaming (Vale, 2017; Tremblay, 2024, GDC).
- **A budget in each frame** for making loaded content active, so that a large cell is spread over frames. *Not verified from a primary source.*
- **Loaded data appears at one point of the frame**, and code cannot assume that an entity of another cell is there [E].

Pitfall: a hard reference between two entities forces them to load together. One reference to a far entity can pull a whole group into a coarse cell [E].

### 1.2 Far content: levels of detail for whole areas

A cell that is not loaded is not empty on screen. A build step makes a cheap stand-in for the cell (merged and simplified meshes with baked textures, or impostors), and the stand-ins are in a coarser grid of their own that loads from further away (Vale, 2017) [E]. They are derived data: when the source changes, they are built again.

### 1.3 Precision of positions

The step between two neighbouring `f32` values, by distance from the origin (IEEE 754):

| Distance from the origin | Step |
|---|---|
| 1 km | 0.06 mm |
| 10 km | 1 mm |
| 100 km | 7.8 mm |
| 1 000 km | 62.5 mm |

At some kilometres the picture starts to shake and physics becomes unstable; a first-person game shows it first.

| Technique | What it is | Cost |
|---|---|---|
| Floating origin | The origin of the world moves with the viewer; everything is shifted (Thorne, 2005, Cyberworlds) | Game logic, physics and networking have to take part in every shift |
| Camera-relative rendering | Positions are 64-bit or exact; the renderer subtracts the position of the camera before anything else, so the GPU works near zero | Solves only the picture. Shaders that use world positions have to be written for it |
| 64-bit positions | `f64` in the world, converted to camera-relative `f32` for the GPU | Memory and CPU time; every library that takes positions has to be 64-bit or be given local positions |
| Cell and offset | A position is the index of a cell (integers) and an `f32` offset inside it (Bilas, 2003, GDC; *read from a summary only*) | Every distance between two entities goes through a function; physics runs per cell or near one origin |

### 1.4 The same thing many times

- **Prefab and instance.** A scene is placed inside another scene; the instance stores only what it changes. Nested instances and variants follow from the same rule.
- **Instance buffers.** Scattered content (grass, rocks, trees) is not entities with names: it is a compact list of transforms with a little data each.
- **Placement at run time.** Rules and a seed are stored, not the result; placement is deterministic and each placed thing has a deterministic id (van Muijden, 2017, GDC: about 100 000 placed objects around the player from about 4 MB of source data per km²). The generator then is part of what a saved game depends on.

### 1.5 Identity and references

- A stable id written by the editor for each entity, apart from the handle of the entity in the running world.
- References between entities are fields of a declared type, so that a loader can find them and map them to handles.
- A rule for a reference whose target is not loaded: it is empty, or it is resolved later, or it forces both to load together.
- A saved game over a streamed world stores, by stable id, what changed in cells that are not loaded, and has its own range of ids for entities made at run time. *No primary source found.*

### 1.6 Several people on one world

- One file for each entity, or for each small group, in place of one file for the scene: two people who change two entities change two files [E].
- The files are text, written in a fixed order, so that a diff shows only what changed. *The claim about text is common practice, not verified from a primary source.*
- The split into files is for the editor only. A build puts the entities together again into the cells of the game [E].

### 1.7 Two forms of the same data

Every source that was read separates the data that people edit from the data that a game loads:

| | Authoring data | Runtime data |
|---|---|---|
| Made by | The editor | A build step ("cook", "bake") |
| Shape | Many small files, readable, stable in a diff | Few large files, binary, split into cells, compressed |
| Holds | What a person decided | Also what was computed: the cell of each entity, bounds, stand-ins for far cells, the resolved instances |
| When types change | Is migrated | Is built again |

The build is incremental and keeps its results in a cache keyed by what each result depends on. Every dependency that is not declared is a result that is out of date [E].

### 1.8 In an ECS

- The fastest known load does no work per entity: the runtime file holds the component data of a cell in the layout of the ECS storage, is read on a worker thread, and entity references in it are patched through a table [E].
- It asks that components are plain data with no pointers, that entity references are declared, and that the layout of each type has a version.
- Removing a cell removes everything that carries its mark, also what was created from it at run time [E].

### 1.9 How large

Figures that were published, for scale:

| What | Figure | Source |
|---|---|---|
| Static instances in a typical view of an open-world game | 500 000 to 1 500 000 | Vale, 2017 |
| Objects placed by rules around the player | about 100 000 | van Muijden, 2017, GDC |
| Area of the map of open-world games of 2015 to 2018 | 64 to 100 km² | Talk abstracts and press reports |
| A common default for a streaming cell | 128 m, loaded within 256 m | [E] |

### 1.10 What the data model must be able to say

1. A stable id for each entity, apart from the runtime handle.
2. Bounds for each entity, known without loading it.
3. For each entity: spatial, always loaded, or in a named layer.
4. The cell of each entity, as a result of the build.
5. A header for each cell that is read alone: bounds, size, dependencies.
6. References to entities as typed fields that can be found and remapped.
7. A rule for a reference whose target is not loaded.
8. Positions as 64-bit values, or as a cell and an offset. Never a bare global `f32`.
9. An instance of another scene, with the changes of that instance.
10. Compact buffers of instances for scattered content.
11. Rules with a seed for placed content, with deterministic ids.
12. Stand-ins for far cells, and which cells each one replaces.
13. Authoring files as small as one entity, text, written in a fixed order.
14. Runtime files apart from authoring files, built from them, with declared dependencies.
15. Component types that are plain data with a version.
16. For saved games: changes by stable id, and a range of ids for entities made at run time.

## 2. Text or binary

### 2.1 What each is good at

| | Text | Binary |
|---|---|---|
| A person can read a change in a review | Yes | No |
| Two changes to one file can be merged | Yes, when the order of the file is fixed | No: one person at a time |
| A type gets a new field | Old files still load, the field takes its default | Positional encodings break; the file is built again or migrated |
| Size and time to load | Large and slow | Small and fast |
| Load a part of a file | The whole file is parsed | An index gives the place of each part |

Neither does both jobs. Every engine that was read, and that has large worlds, keeps both: the form that people edit, and a form that is built from it for the game (section 1.7).

### 2.2 Measured: the same scene in seven encodings

A throwaway program, not engine code: a scene with typed entities (id, name, transform, a mesh and a material), encoded and decoded with each crate. Release build, one run, the development machine, one thread. Decompression is one call on the whole buffer.

1 000 000 entities:

| Encoding | Size | Decode | With zstd | Unpack zstd | With LZ4 | Unpack LZ4 |
|---|---|---|---|---|---|---|
| JSON, compact, into untyped values (what `ComponentData` holds today) | 418 MB | 3 674 ms | | | | |
| JSON, indented, into types | 999 MB | 1 715 ms | 62 MB | 598 ms | 88 MB | 312 ms |
| JSON, compact, into types | 418 MB | 1 376 ms | 47 MB | 286 ms | 74 MB | 160 ms |
| MessagePack with field names (`rmp-serde`) | 322 MB | 884 ms | 38 MB | 202 ms | 48 MB | 106 ms |
| `postcard` | 112 MB | 208 ms | 32 MB | 76 ms | 36 MB | 44 ms |
| `bitcode` | 103 MB | 210 ms | 25 MB | 69 ms | 30 MB | 56 ms |
| `rkyv`, checked, read in place | 164 MB | 18 ms | 35 MB | 110 ms | 52 MB | 83 ms |
| `rkyv`, checked and turned into owned types | 164 MB | 102 ms | | | | |
| Transforms alone as one plain array | 38 MB | 11 ms (a copy) | 11 MB | 32 ms | 14 MB | 17 ms |

With 100 000 entities every figure is a tenth of these.

What it shows:

- Reading JSON into untyped values, as today, costs more than twice reading it into types. This part of the cost comes from the data model, not from the text.
- A compact binary encoding decodes 7 to 8 times faster than JSON into types and, compressed, is half the size. Read in place, it is about 90 times faster.
- Compression takes most of the size out of every encoding: JSON falls from 999 MB to 62 MB. So text costs time more than it costs disk.
- Five million random `f32` values were written as JSON text and read back: every one came back with the same bits. Text does not lose precision.

### 2.3 Candidates for the text form

| Candidate | For | Against |
|---|---|---|
| JSON (today) | Read at about 300 MB/s; tools in every language; a schema can be made from the types (`schemars`); one value on a line when indented | No comments. No comma after the last element, so that adding an element changes two lines |
| RON | Comments; writes Rust enums directly | 3 to 5 times slower to read than JSON in the public benchmark; few tools outside Rust; limits with some `serde` attributes |
| YAML | Comments; several documents in a file | The maintained Rust crates changed hands and one has a security advisory; meaning depends on indentation |
| TOML, KDL | Comments | Deeply nested data becomes long; small ecosystems |
| A text format of our own, one property on a line | The best diff | A parser, a writer, their tests and their documentation are ours to keep |

### 2.4 Candidates for the binary form

| Candidate | For | Against |
|---|---|---|
| A compact `serde` encoding (`postcard`, or `bitcode`) | Uses the `serde` derives that component types already have, also the types of a game; small; fast | Fields are by position: a changed type needs the file built again. Not read in place |
| `rkyv` | Read in place after a check; the fastest | A second set of derives on every component type, also on the types of a game. Alignment rules. No reading in place of a compressed chunk, and no memory mapping in a browser |
| Schema languages (FlatBuffers, Cap'n Proto, Protocol Buffers) | Rules for adding fields; read in place | A second description of every type, outside Rust, with generated code |
| Self-describing binary (MessagePack with names, CBOR) | A changed type still loads | Only 1.5 to 2 times faster than JSON |
| Plain arrays for uniform components (`bytemuck`) | A copy, or nothing | Only for types that are plain data; one more path |
| `bincode` | | Reported as no longer maintained (RUSTSEC-2025-0141); *to be checked when a crate is chosen* |

One fact decides most of it: **the binary form is built from the text form, so it never has to be migrated and its encoding can be replaced later** without touching a scene that a person wrote. The choice of the binary encoding is cheap to change. The choice of the text form is not.

## 3. Candidates for the architecture

### A. Keep one JSON file for each scene, and make it faster

A faster parser, typed components, and a game that splits its world into several scenes by hand.

- For: no build step, one code path.
- Against: a file is still loaded whole; the measurements give about 1.4 s for a million entities before anything is spawned; two people still cannot work on one scene; nothing computed by a build has a place to be stored.

### B. Binary only

The editor writes the binary form, as some engines do with one file for each entity and exclusive check-out.

- For: one form.
- Against: no review of a change, no merge, and every change of a component type needs a migration of every file. It asks for a version control system with locks; this project and its users work with git.

### C. Two forms and a build step

Text scenes are the source. A build step ("cook") makes binary runtime data from them: it resolves instances, computes bounds and cells, and writes one chunk for each cell into an asset pack, with a header. A game loads the header and then cells, on worker threads. During development a game can still load a text scene directly.

- For: each form does the job it is good at; computed data has a place; the pack with chunks, compression and an index exists already (`.vpack`); the binary encoding can change freely.
- Against: a build step with a cache that must be correct; two ways to load, which must give the same world, so they need a test that compares them.

### Result

**C.** It is what the sources agree on for large worlds, and A and B each fail at one of the two jobs. The cost of C is paid in steps (section 5), and the first steps are useful for small scenes too.

## 4. What changes in the design

Each item says whether it has to be settled **now**, before more of the scene system is implemented, or can wait.

| # | Change | When | Why then |
|---|---|---|---|
| 1 | **The scene file has a format version** and is written in a fixed order (components sorted by name) | Now | Every file written without them has to be guessed at later. It is a small change |
| 2 | **Components go only through the registry.** The fixed list in the spawner goes away (REQ-SCENE-006), and the registry later gets the binary encoding of each type | Now | It is the border that the build step, the editor and a game all use. REQ-SCENE-003 is the same work |
| 3 | **A scene can be placed inside a scene**, with the changes of that instance. The id of an entity of an instance is derived from the id of the instance and the id of the source entity, so that it is stable and the map from ids to entities keeps its shape | Design now, implement next | It changes what an id means. It serves prefabs, the split of a world into files that several people edit, and reuse, with one mechanism |
| 4 | **Several scenes live in one world**: spawning returns a handle, every entity carries the instance it came from, and an instance can be removed | Design now, implement next | The API of the spawner changes; streaming is built on it |
| 5 | **A build step writes runtime scenes** into asset packs, and a game loads them | Later | Nothing before it depends on it |
| 6 | **A world**: bounds, cells computed by the build, a header, streaming sources, loading on worker threads with a budget in each frame | Later | Needs 3, 4 and 5 |
| 7 | **Precision of positions** | Its own decision, soon | See below |
| 8 | Stand-ins for far cells, instance buffers, placement by rules, saved games | Later | Need 6. The first is work of the renderer |

Not changed: JSON as the text form. Its weak points (no comments, the last comma) do not outweigh the tools, the speed and the fact that every scene and every test of the project uses it. A scene stays one file; a large world is many scenes placed in each other, so no file has to be large. One file for each entity is not needed for that, and can be added later without a change of the data model, because an entity has a stable id and the order of a file is fixed.

### The one decision that becomes dearer with time

Positions are `f32` in `Transform`, in the renderer and in physics. A world larger than some kilometres needs one of the techniques of section 1.3, and each touches `vibe-core` and the renderer. Every system written until then assumes a global `f32` position.

The file format does not stand in the way: a number in JSON has no width, and the runtime form is built again. So this study does not decide it. It proposes a separate study and decision, together with the session that works on the renderer, because camera-relative rendering is part of every candidate.

### What the proposed requirements become

| Requirement | Effect |
|---|---|
| REQ-SCENE-001 (validate first) | Stays. Proposed addition: two entities with the same id are an error |
| REQ-SCENE-002, 008 (initial scene) | Stay |
| REQ-SCENE-003, 006 (registry, physics) | Stay, and come first among the larger pieces, because of change 2 |
| REQ-SCENE-004 (disabled entities) | Stays |
| REQ-SCENE-005 (tags) | Stays |
| REQ-SCENE-007 (UUID hierarchy) | Stays |

Nothing that is planned in #229 is undone by the later steps: validation, disabled entities, tags and the hierarchy by id are needed in every candidate.

### New requirements that would be written

| Proposed title | Step |
|---|---|
| A scene file names the version of its format, and a file of a newer version is refused with an error that says so | 0 |
| Saving a scene that was not changed writes the same bytes | 0 |
| A scene of an older format version is read and brought to the current one | 0 |
| An entity of a scene can be an instance of another scene, with changes | 1 |
| A scene that contains itself, directly or through others, is an error | 1 |
| Several scenes can be spawned into one world, and each can be removed without touching the others | 1 |
| The id of an entity of an instance is the same every time the scene is loaded | 1 |
| A build step writes a runtime scene, and a game that loads it has the same world as one that loads the text scene | 2 |
| The build step builds again only what changed | 2 |
| A world loads the cells near its streaming sources and removes the others | 3 |
| Loading a cell does not make a frame longer than a stated limit | 3 |
| The memory of a world depends on what is loaded, not on the size of the world | 3 |

The limits (how many entities, how long a frame, how much memory) are not proposed here. They are the maintainer's to set, from measurements of this engine.

## 5. Order of work

| Step | What | Issues |
|---|---|---|
| 0 | The spawner as planned (#229); format version and fixed order; components through the registry; the initial scene | #229, then three more |
| 1 | Scene in scene, several scenes in a world | New |
| 2 | Build step and runtime scenes in packs | New |
| 3 | Worlds and streaming | New |
| Apart | Precision of positions, with the renderer | New study |

Each step leaves the engine working and is useful alone: step 0 for every scene, step 1 for prefabs, step 2 for start time and for the web, where a scene is built into the program as text today.

## 6. Not done in this study

- Nothing was measured in a browser.
- No encoding was measured inside the engine, with real component types and the ECS; the figures of section 2.2 are from a model.
- Loading on worker threads was not tried. In a browser without threads, the same work has to be cut into pieces on the main thread.
- The cost of a build cache that is wrong, and how to test it, was not studied.
- How the editor shows and edits a world that is not loaded whole was not studied.

## Sources

Papers and talks, by author, year and venue:

- Thorne, 2005, Cyberworlds: the floating origin. Abstract only.
- Bilas, 2003, GDC: positions as a node and an offset. Read from a summary, not the paper.
- van Muijden, 2017, GDC: placement by rules at run time.
- Vale, 2017: visibility and static instances in an open world.
- Tremblay, 2024, GDC: streaming jobs in a frame.

Libraries and formats:

- The public benchmark of Rust serialization crates, `djkoloski/rust_serialization_benchmark`, run of 2026-11-05.
- Documentation of `serde_json`, `postcard`, `bitcode`, `rkyv`, `rmp-serde`, FlatBuffers, Cap'n Proto, Apache Arrow, LZ4 and zstd.
- IEEE 754, for the steps of `f32`.

Documentation of engines, marked **[E]**: listed in the private repository of comparisons.
