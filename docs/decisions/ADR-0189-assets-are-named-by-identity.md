# ADR-0189: Assets are named by identity

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1472 on 2026-12-26 |
| Status of the [amendment on copies](#amendment-the-editor-gives-a-copy-its-own-identity) | Proposed on 26 December 2026 with #1503; merging its pull request accepts it |
| Date | 2026-12-26 |
| Serves | [REQ-ASSET-014](../requirements/assets/REQ-ASSET-014.md), issue #1465; [REQ-EDITOR-276](../requirements/editor/REQ-EDITOR-276.md), issue #1376 |
| Changes | [ADR-0142](ADR-0142-moving-an-asset-and-its-references.md), which is rewritten to its first option |

## Context

A component names an asset by its path. When the file moves, every scene, sheet and setting that names it has to change with it. ADR-0142 planned that rewrite: 25 kinds of data, locks between editors, a recovery after a crash. The demo alone has 3,531 such names.

Each asset has a GUID already, in the `.vmeta` file beside it (ADR-0017, REQ-ASSET-016). Nothing read it when an asset was loaded. A name of the form `asset://guid/<GUID>` was in the code, and no loader knew it.

## Decision

**A scene names an asset by its identity, the GUID in its `.vmeta`. A move changes the file and its `.vmeta`, and nothing that names it.** A path stays a valid name for good.

It comes in three steps, each good alone:

1. The engine finds an asset by its identity, from loose files and from a pack. Every asset has an identity, and the demo keeps its own in git. *This record's pull request.*
2. The editor writes identities, shows paths, and converts a project with one command. The table follows the disk while a game or the editor runs, and an asset that failed comes back when its `.vmeta` is there. A game can change to a scene, and open a world, by identity.
3. The editor moves and renames an asset (ADR-0142).

### The form of a name

```text
asset://guid/550e8400-e29b-41d4-a716-446655440000?path=models/white%20king.glb
```

- **The GUID is the reference.** Nothing else in the name is used to find the asset.
- **`?path=` is a hint for a person**: the path that the asset had when the name was written. A diff of a scene can be read with it, and an error can say what is missing. It can be left out.
- **`#` is kept for a part of an asset**, in a name with an identity only. In a path it is a character of a file name. A part is, for example, a node or a mesh of a model (#1275) or a frame of a sheet. A part will stand after the hint, as a fragment stands in every address: `asset://guid/<GUID>?path=models/king.glb#node=Crown`. No part is built. A name with one is an error today, and is not read as the whole asset.
- **Escaping.** In the hint, `%`, `#`, `?`, `&`, white space and control characters are written as `%` and two digits of base 16 for each byte. All other characters stand for themselves, so a name in another alphabet can be read. A file name may have any of these characters.
- A name with another word after `?` is an error too. So a later version can add one, and an older engine says that it does not know it.

There is one field for a name, as before: a component holds a text that is a path or this. Two fields, a GUID and a path, were considered. Every component, tool and reader would have had to know both, and which of them counts when they differ.

### Where a name is resolved

The asset root resolves (`AssetRoot::path_of`), and the table of names gives a path and an identity of one file the same handle. So the file is read once, and every loader, the sounds, the sheets, the instances of scenes and the build step use one resolver. A component keeps the text that it was given.

Errors, each on the asset that failed:

| Case | What the error says |
|---|---|
| No `.vmeta` has the GUID | The GUID, and the hint |
| Two assets have the GUID, as when a file is copied with its `.vmeta` | The GUID and both names. Neither is taken. The editor repairs it: see the [amendment](#amendment-the-editor-gives-a-copy-its-own-identity). |
| The `.vmeta` is there and its file is not, as with content that is fetched | That the file is missing, and its path |

### When the table is read

There is no file with a table. The `.vmeta` files are the truth, and the engine reads all of them under the asset root into memory, once.

**It does so on a thread of its own, from the start of the game.** The first update of the game makes the handles of the assets of its first scene. If one is named by identity, that update waits for the thread. No later frame waits. A game that sets another `AssetRoot` while it plays can make one frame wait: the first that resolves an identity against the new root. Set the root before the game starts. For a game that sets no root, nothing is read ahead: its root is the working directory, which can be the root of the disk. The first identity that it names reads the table then.

Hidden folders are left out, and so are folders that a program marked as its cache with a file `CACHEDIR.TAG`, as Cargo does: the folder of a project can have one with 100,000 files. The name of that file counts, not what is in it. When the asset root itself has one, a warning says that no asset has an identity. The amendment on the folders that are read has the rule for links.

Measured on an Apple M5, a program built without optimisation, with other programs at work (load 6 to 11): **10,000 `.vmeta` files in 100 folders take 0.17 to 0.20 s**. The files were in the memory of the system. Linux, and a first reading there, were measured later: the amendment on the first reading has the numbers. A slow disk and Windows (#1373) were not measured.

**A build has the table in its pack.** The program that packs a project resolves with the same resolver, and writes the GUID and the name of each packed asset that has an identity. The game reads that with the pack, and needs no `.vmeta`. A name that gives no asset, or two, stops the build.

**The table follows the disk while a game plays in the editor, and in the editor itself.** The root and all its copies share one table, and a new one takes its place as a whole. Reading it again goes on a thread, and nothing waits for it.

- The editor has one root for the open project. It reads the table again after an import, when the Assets pane is read again, when its window gets the focus, when a `.vmeta` changes while a game plays in the Viewport, and at a save that finds an asset whose identity the table does not have at its place. That last reading is on the thread of the interface.
- The game in the Viewport is told by the editor that a `.vmeta` changed (REQ-CORE-026). Its handles stay. An asset that failed for an unknown identity is loaded.
- A game in a window of its own, and a shipped game, read the table once.

A table as a file beside the project was considered. It would save the 0.2 s, and could be older than the files that it describes. It can be added later as a cache, without a change of a name. The amendment on the first reading measured what it would save, and decided against it.

### When the hint is old

After a move the hints in the scenes are old. That is expected, and nothing is wrong with the scenes.

- **The table wins, always**, also when another file has the old path now.
- The engine writes one message for each asset in a run, not one for each use. It is an information and no warning: the asset is found.
- The editor writes the hint anew when it saves a scene (step 2). It does not open and save scenes for it.
- The program that packs a project never changes the sources.

### Which files have an identity

Every kind that a component of the engine can name: models, pictures, sky pictures, sounds, scenes, fonts, sheets, tiles and surfaces. The editor makes the `.vmeta` when it opens a project and after an import. A buffer of a model has none: only its model names it, relative to itself. A kind of file that only a game knows has none yet and is named by its path.

The registry of the editor holds what is there: an entry goes with its file. Two assets with one GUID, or a `.vmeta` that cannot be read, are an error in the Console that names the files, and all other assets have their entries.

A `.vmeta` has no path of its asset. It had one, `source_path`, that nothing read and that a move would have made wrong. A file of before that has it is read, and the path is ignored.

**The `.vmeta` files belong in version control**, also those of content that a script fetches and that is not kept itself. Without them each computer would make other GUIDs, and the scenes of one would not find the assets of the other.

## Consequences

- A move is one step on the disk, and closed scenes, other people's branches and old recovery copies follow it.
- A `.vmeta` that is lost is worse than before: the asset gets a new GUID, and the scenes that name the old one do not find it. The error gives the path from the hint, so it can be found by hand.
- A scene is harder to write by hand with identities. Paths work, and the hint can be read.
- A copy of an asset outside the editor is best made without its `.vmeta`. The amendment says what the editor does with one that has it.
- **Fonts.** The order in which loaded fonts give a character that the asked font lacks (ADR-0029) is by the path of each font's file, as the table of names holds it, whether the font was named by that path or by its identity. Naming a font by its identity therefore does not change the order; moving or renaming the font file can.

## Limits

- **A game that the editor does not play in its Viewport reads the table once**, at its start. A `.vmeta` that is made, moved or removed while it runs is not seen.
- **What does not come back.** Fonts, sheets, tiles and surfaces are not read again while a game runs (REQ-ASSET-029). One that failed for an unknown identity stays failed until the next start.
- **Names that stay paths.** The scenes and assets that the code of a game names, `Game::scene` among them, `startup.default_scene` in the project file, and the names inside an asset file, such as the picture of a sprite sheet: the editor writes scenes only. When such a file moves, they have to be changed by hand. Step 3 changes `startup.default_scene` with a move in the editor. `Scenes`, a scene inside a scene and the cells of a world take an identity too.
- The case of letters counts, as with two paths. On a disk that ignores it, `Models/King.glb` by path and the identity of `models/king.glb` are two assets.
- A game with a reader of its own (`AssetReader::new`) finds identities by the `.vmeta` files on the disk under its asset root, not through its reader. From a pack it works as above.
- A game in a browser has no folder to look through. It finds identities from a pack, and loose files by path only.

## Amendment: the editor gives a copy its own identity

Added with #1503. A file that is copied together with its `.vmeta` made the original missing in every scene that names it, though nobody had touched the original.

**When the editor reads the content of a project and several files have one identity, one keeps it and the others get new ones.** It reads the content when a project opens, after an import or a move, and when it finds such an identity after its window got the focus or the Assets pane was read again.

1. The file that the open project already knew under the identity keeps it.
2. Or else the names in the scenes decide. Each has the path that the asset had when it was written. If they give the path of exactly one of the files, that file keeps the identity.
3. When neither decides, nothing is written, and the error names the files as before.

Only the GUID in the `.vmeta` of the copy changes, so its import settings stay. No scene changes. The Console names both files, and says which one keeps the identity and why.

**The engine stays strict.** A game and the program that packs a project take neither file and write nothing. The path in a name is still never used to find an asset: it only helps the editor to repair the files.

Options that were not taken:

- *The time of the files.* A copy can have the time of its original, and a checkout gives any time.
- *A question each time.* It stops the person where the answer is clear.
- *The engine takes the file at the path in the name.* A file that moved would then be found or not, depending on when a scene was saved.

Limits:

- The registry that the editor keeps in its cache is from an earlier time, so it does not decide when a project opens.
- Somebody who moves a file by a copy, comes back to the editor, and removes the first file only then has lost the identity: the copy has a new one. Scenes show the asset as missing, with its old path.

## Amendment of 2026-12-26: which folders are read (issue #1480)

Status: proposed. Merging the pull request that adds it accepts it.

The registry of the editor and the engine looked for the `.vmeta` files by different rules. The registry left out links and read the caches of other programs; the engine did the opposite. So a game could find an asset by its identity that the editor had no entry for. Both now use one walk through the folders (`crates/vibe-assets/src/asset_folders.rs`):

- Files and folders whose names begin with a dot are left out, and so is a folder with a `CACHEDIR.TAG`. When a content folder itself has one, the Console says so.
- **Links to files and folders are followed**, as the Assets pane shows them. Each folder is read once. It counts under its own path before that of a link to it, whatever their names are.
- **A link to a folder that holds the scanned one is not followed.** The registry writes a `.vmeta` beside each asset, and a link upwards would have it do so outside the project.
- **The registry names an asset against the folder of the project**, as the engine does: `Content/Textures/wood.png`. It named it against its content folder, and two content folders with a file at the same place had one entry by path. `AssetRegistry::scan_folders` takes the folder of the project for this.

It follows that the editor makes `.vmeta` files in a folder outside the project when the content links to it. The game finds an asset there by identity only with that file, and a second project that links to the same folder shares it.

**Not chosen:** to leave links out in the engine too. A content folder that is a link to a library of assets is in use for large files that are not kept with the project, and the pane and the paths of a game work with it.

## Amendment of 2026-12-26: the first reading on Linux, and no cache file (issue #1479)

**Measured:** 10,000 `.vmeta` files as the editor writes them, 218 bytes each, in 100 folders of 100. An Intel Core i7-9700K with a Samsung SSD 970 EVO Plus (NVMe, encrypted), Linux 7.2. Five runs of each; the load of the machine was 2 to 3.

| | btrfs, first reading | btrfs, again | ext4, first reading | ext4, again |
|---|---|---|---|---|
| The engine, built with optimisation | 0.15 to 0.16 s, once 0.23 | 0.044 to 0.047 s | 0.27 to 0.28 s, once 0.30 | 0.046 to 0.047 s |
| The engine, built without | 0.18 to 0.19 s | 0.054 to 0.059 s | 0.31 to 0.33 s | 0.053 to 0.057 s |
| The disk alone: the names of the files | 0.033 to 0.045 s | 0.005 s | 0.009 to 0.011 s | 0.006 s |
| The disk alone: the names and the times of the files | 0.073 to 0.082 s | 0.021 s | 0.052 to 0.053 s | 0.022 s |
| The disk alone: every file read and parsed | 0.35 to 0.36 s | 0.13 s | 0.50 to 0.52 s | 0.13 s |

The engine's rows are `AssetRoot::scan_identities`, timed by the measuring test `req_asset_014_time_of_reading_the_identities_under_a_folder` (`crates/vibe-assets/tests/identities_time.rs`), which another machine can run as it is. "The disk alone" is a Python program that walks the folders, as in the issue; where it reads the files, most of its time for a reading "again" is its own work and not the disk's.

**How a first reading was had.** Making the system forget its files needs the rights of an administrator, which the measurement did not use. And on btrfs a file this small lies inside the tree of the file system, so asking the system to forget one file forgets nothing. In its place, the files were put into a file system of their own inside an image file of 512 MB on the disk: one of btrfs, made with the files in it, and one of ext4, into which the files were copied. The image files are kept without compression. Each was mounted through the service that the desktop has for removable media. Before every first reading it was unmounted and detached, the system was asked to forget the pages of the image file, and none stayed in memory; then it was attached and mounted again. During a first reading by the engine the disk read 8 MiB for btrfs and 39 MiB for ext4.

**How far that stands for the first reading after the start of a computer.** The reads from the disk are real, and the file system has nothing of the files in memory. Three things differ:

- The files were written in one go into an empty file system, which is the best layout that a disk can have. A folder that grew over months, with other files between, can need more reads.
- The image adds a layer: the file system of the disk under that of the image.
- The program and its libraries were in memory.

**On an Apple M5** (macOS 27.3, APFS, built with optimisation) the first reading takes **0.94 to 0.95 s** in five runs, and a later one 0.11 s. The files were in an image of 512 MB with a file system of its own. Before each first reading the image was copied without copying its blocks, so that the system had no page of the copy, and attached anew. The disk read 86 to 89 MiB. That is three to six times as long as on Linux, and close to the second at which this record says to look again. How much of it is the image and how much the file system is not known.

A disk that turns and a disk over a network were not measured.

**Decision: there is no cache file.**

- The whole first reading of 10,000 assets takes 0.15 to 0.3 s on Linux and 0.95 s on an Apple M5, once after the start of a computer, and 0.05 to 0.11 s at every later start. It runs on a thread of its own beside the start of the game. A built game does not do it at all: its table is in its pack.
- A cache has to know that it is still good. Asking for the name and the time of every file takes 0.05 to 0.08 s at a first reading and 0.02 s later, by the disk's rows above. A cache that is checked so would save about 0.1 s of a first reading on btrfs and 0.2 s on ext4, and 0.025 s of every later one.
- Asking only for the times of the folders, 101 here, costs next to nothing. But a `.vmeta` that is written again in place does not change the time of its folder, and the table would then be wrong without a sign. That is the fault this record refused a table file for.
- Against these gains stand a second place for the truth, a file that must stay out of version control, and a rule for the editor and a game that write it at the same time.

**The editor** (two cases from the review of #1494). The first picture after a project is opened waits for the reading: up to 0.3 s once, by these numbers, and 0.95 s on an Apple M5, and 0.05 s when the files are in memory. Each time the window gets the focus the files are read again on a thread: 0.05 s of one processor with 10,000 assets, and nothing waits for it. Neither changes.

**Look again** when a project has many times more assets than 10,000, or when a first reading is measured above about one second, as a disk that turns may give.
