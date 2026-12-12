# REQ-SCENE-030: The build step builds again only what changed

| Field | Value |
|---|---|
| ID | REQ-SCENE-030 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

The build step SHALL build a runtime scene again only when something that it is made from has changed, and the result SHALL be the same as a build from nothing.

## Rationale

A game with many scenes is built many times a day. Building every scene each time makes the step slow, and a slow step is skipped. A build that keeps too much is worse: it shows an old world, and nobody sees why. ADR-0011 asks the requirement to say how that is tested.

## Acceptance criteria

1. A second build with nothing changed builds no scene and leaves the pack with the same bytes. The build step returns, for each scene, whether it was built or kept.
2. A scene is built again when any of these changed: its text, the text of a source that it uses directly or through other scenes, the stamp of its component types (REQ-SCENE-029), or the version of the build step.
3. A scene is kept when only a scene that it does not use changed.
4. A change is a change of content. A file with a new time and the same bytes is not a change.
5. After any sequence of changes and builds, the pack has the same bytes as a build from nothing of the same inputs.
6. A scene that is no longer in the list of names is no longer in the pack.
7. A setting of the build step builds every scene.
8. What the build step keeps between two builds is in one folder that can be deleted. Deleting it costs time and changes no result.

## Verification

Tests named `req_scene_030_*`: for each cause of criterion 2 a test changes that one thing and reads which scenes were built; a test for criteria 3 and 4; a test that makes a list of changes, builds after each, and compares the bytes with a build from nothing (criterion 5).

## Notes

Criterion 5 is the test of a wrong cache: whatever is kept, the bytes have to be those of a full build.

Assets that a scene names are not inputs of the scene: the runtime scene has their names, not their data (REQ-SCENE-026).

### As built (issue #529)

All eight criteria are built, so the status is `Verified`. One limit of REQ-SCENE-029 weighs more here, and is written under "What the build step does not see".

**The folder (criterion 8)** is a setting of the build step: `ScenePackSettings::kept_in`. Without it every scene is built every time, as before. For each scene the folder has two files, named by a hash of the name of the scene: the bytes of the runtime scene, and a record in JSON of what the scene was made from. `KeptScenes` in `crates/vibe-scene/src/runtime/kept.rs` reads and writes them. Nothing else is kept, and nothing is kept outside the folder.

**The record** has the version of the build step (`SCENE_BUILD_VERSION`), the version of the runtime form and the encoding, a hash of the content of each text that the build read (the scene and every source, directly or through other scenes), and for each component name of the scene with its instances put in what the registry had under it: whether it is a setting, whether a type is registered, whether the type has a binary encoding, and the names of its fields. It also has the warnings of the scene and the components that are carried as text, so a build that keeps a scene returns them again, and a hash of the bytes.

**When a scene is kept (criteria 2 and 3).** A scene is kept when everything in its record is the same now, and the bytes have the hash of the record and are read as a runtime scene. Otherwise it is built, and the folder is written. The record names every text that the build read. So when none of them changed, a build would read the same texts and ask the registry for the same names, and the record is the whole of what the scene is made from. Each text is read once in a build, also when several scenes use it.

**The component types.** This is more than the stamp of REQ-SCENE-029, which has only the components that are in the runtime scene. A name that had no type, or data that the type could not read, is left out of the runtime scene with a warning; the record has that name too, so the scene is built again when the name gets a type.

**Content (criterion 4).** The hash is of the scene as it is read, not of the bytes of the file. A file with a new time is not a change. Neither is a file that is written in another layout and is the same scene.

**The pack (criteria 1, 5 and 6)** is written again in every build, from the bytes that were built or kept, by the same function as before. The same bytes give the same pack. A scene that is not named is not given to that function, so it is not in the pack; its two files stay in the folder until the folder is deleted.

**The report (criterion 1).** `BuiltSceneReport::built` says whether the scene was built in this build.

**Every scene (criterion 7).** `ScenePackSettings::build_every_scene` builds every scene and writes the folder again.

**A folder that is damaged.** A file that is missing, is cut short, is not a record, or has the bytes of another scene makes that scene be built again. A folder that cannot be written is an error of the build.

**What the build step does not see.** A change of a component type that the stamp does not see (REQ-SCENE-029: a field that keeps its name and changes its type, a type that is not a struct with named fields, a change inside the type of a field) does not build the scene again. Before this requirement, building the scenes again was the cure for such a change. With a folder, the cure is to build every scene (criterion 7) or to delete the folder. The same holds for a change of the code that reads or writes a type. Which of the two ways of REQ-SCENE-029 closes this is the maintainer's to decide.

**Measured** (release build, one scene file of 2,000 entities with two components each, read from the disk, built and written into a pack in memory; the middle of 5 runs, 3 times, on a machine with a load average of about 6): without a folder 13.9 to 14.9 ms, built and kept 16.5 to 17.1 ms, kept 6.3 to 6.5 ms. A kept scene is still read and parsed, to hash its content; reading the bytes of the files in place of that was not tried.

Not in this requirement: the same for the assets of a pack (REQ-ASSET-012, criterion 6).

Tests: `req_scene_030_*` in `crates/vibe-engine/tests/scene_build_kept.rs`.
