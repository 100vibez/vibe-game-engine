# ADR-0011: Scenes are text that people edit, and a game loads runtime data that is built from them

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-05: the pull request that added this record (#234) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-06 |
| Serves | REQ-SCENE-001 to REQ-SCENE-008, and the requirements that this record asks for |

## Context

A scene is one JSON file that is loaded whole, in one frame, on the main thread. A scene of a million entities is a file of 848 MB that takes 2.9 s to read and 1.3 s to spawn, and its document holds 2.6 GB. A scene cannot contain another scene, positions are `f32`, the file has no version, and saving a scene that was not changed writes a different file.

The maintainer asked, before the proposed scene requirements are implemented, whether the architecture has to change for very large worlds, and whether a scene file is text, binary or both.

The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-scenes-and-large-worlds.md) has what the system does today, the techniques, the measurements and the candidates.

## Options considered

### Form of the files

1. **Text only.** One code path and no build step. A file is loaded whole, and decoding is 7 to 90 times slower than binary in the measurement of the study.
2. **Binary only.** One form, fast. No review of a change, no merge, and a migration of every file when a component type changes.
3. **Both: text is the source, binary is built from it.** Each does the job it is good at. Costs a build step, and two ways to load that must agree.

### Text form

JSON (today), RON, YAML, TOML, KDL, or a format of our own. The study compares them.

### Binary encoding

A compact `serde` encoding, `rkyv`, a schema language, a self-describing binary, or plain arrays. The study measures five of them.

### Unit that people edit

1. One file for each scene, and a large world is one large file.
2. One file for each entity.
3. One file for each scene, and a scene can be placed inside a scene.

## Decision

1. **Two forms.** A scene that people edit is text. A game loads runtime data that a build step makes from it. During development a game can load a text scene directly, and both ways give the same world.

2. **The text form stays JSON**, and gets what it lacks:
   - a format version in every file; a newer version is refused with an error, an older one is brought up to date when read;
   - a fixed order, so that saving a scene that was not changed writes the same bytes.

3. **The runtime form is binary, in the asset packs that exist** (`.vpack`): chunks with an index, compressed. It is never migrated: when a type or the encoding changes, it is built again. For that reason this record does not fix the encoding. The first one is a compact `serde` encoding, because component types, also those of a game, have `serde` derives already. It is replaced if a measurement in the engine asks for it.

4. **Components go only through the component registry.** The spawner has no list of names of its own. The registry is the one place that knows how a type is read from text, written, encoded and put on an entity.

5. **A scene can be placed inside a scene**, with the changes of that instance. This one mechanism gives parts that are used many times, and the split of a world into files that several people edit. The id of an entity of an instance is derived from the id of the instance and the id of the entity in the source scene, so it is the same every time.

6. **Several scenes live in one world.** Spawning returns a handle; every entity carries the instance it came from; an instance is removed without touching the others.

7. **A world is loaded in parts.** The build step computes bounds and a cell for each entity and writes one chunk for each cell and a header that is read alone. A game loads the cells near its load points on worker threads and removes the others, within a budget in each frame.

8. **The precision of positions is decided apart**, in its own study with the work on the renderer. Neither form of the files stands in its way.

## Order

| Step | What | Depends on |
|---|---|---|
| 0 | The proposed requirements REQ-SCENE-001 to 008; format version and fixed order; the registry as the only path | |
| 1 | Scene in scene; several scenes in a world | 0 |
| 2 | The build step and runtime scenes in packs | 1 |
| 3 | Worlds: cells, header, streaming | 2 |
| Apart | Precision of positions | |

Each step is its own issues and requirements. This record does not accept their limits: how many entities, how long a frame and how much memory are set in the requirements, from measurements of this engine.

## Consequences

- The work planned in #229 goes on as it is. Nothing in it is undone later.
- REQ-SCENE-006 and REQ-SCENE-003 become the base of the build step, not only a convenience for games.
- The engine gets a build step for scenes, with a cache. A cache that is wrong shows an old world; the requirement for the build step has to say how that is tested.
- Two ways to load a scene exist. A test loads the same scene both ways and compares the worlds.
- `SceneSpawner` changes its API in step 1: a handle for each spawned scene. Games and the editor that call it change with it.
- The id of an entity is no longer always the id written in one file: for an entity of an instance it is derived. Code that looks an entity up by id is not affected; code that assumes one file is.
- Scene files written before step 0 have no version. They are read as version 1.
- A world larger than some kilometres still waits for the decision on precision.
- Not decided here: one file for each entity, stand-ins for far cells, instance buffers for scattered content, placement by rules, and saved games over a world that is loaded in parts. The data model of this record does not prevent them.


## Amendment (ADR-0165)

Under the maintainer's #673 decision, a reader accepts only its current scene format version. ADR-0165 advances the format to 3 and records the local collider pose and the migration of the repository scenes. Versionless and earlier text scenes must have their format header updated before reading. This supersedes the older-version reading rule in step 0.
