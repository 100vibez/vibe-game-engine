# ADR-0209: Deleted assets go to the trash of the system

| Field | Value |
|---|---|
| Status | Proposed. Built with the pull request that adds this record (#1379) |
| Date | 2026-12-26 |
| Serves | [REQ-EDITOR-302](../requirements/editor/REQ-EDITOR-302.md), issue #1379 |

## Context

Delete in the Assets pane has to be safe: the person can bring a file back, also after the editor was closed. Each system has a trash for this, and each has another way to it.

- **macOS** has one call, `NSFileManager trashItemAtURL:resultingItemURL:error:`. It says where the file is afterwards, which a way back needs. `objc2-foundation` 0.3.2 has it as a safe function.
- **Linux** has a specification, "Trash" version 1.0 of freedesktop.org. The trash is a folder with the files in `files` and a small text for each in `info`: its path and the local time.
- **Windows** has the Recycle Bin behind COM interfaces of the shell. In the `windows` crate these are `unsafe`. `IFileOperation::DeleteItem` deletes a file for good when it cannot recycle it, as on a network share.

## Options considered

1. **The `trash` library, 5.4.2.** It covers the three systems. Its repository was archived in December 2026, and its text says that no more fixes come, also none for security. On macOS it does not say where the file went.
2. **A folder of the project as the trash.** It works alike everywhere. The person does not find the files where they look for deleted files, and nothing empties the folder.
3. **The way of each system, in the editor.**

## Decision

Option 3, in `crates/vibe-editor/src/trash.rs`, behind the trait `Trash` with `put` and `take_back`. Tests put a folder in its place.

- macOS: the call above.
- Linux and the other systems of its kind: the specification, in safe code of the standard library. A file on the disk of the home folder goes to the trash there. One on another disk goes to the trash at the top of that disk. A file is never copied to another disk: when no trash can be made on its own, the deletion fails and the file stays.
- Windows: not yet. The editor does not offer Delete there. It needs `unsafe` code, whose place has to be accepted (`CONTRIBUTING.md`, 3.2), and a machine to try it on (#1373).

## Dependencies

`vibe-editor` gets two direct dependencies. Both are in `Cargo.lock` already, in these versions:

- `objc2-foundation`, on macOS only: the call.
- `jiff`, on Linux and its kind only: the local time for the record of the trash. The standard library has only the time of UTC. Its feature `tz-system` adds the edge from `jiff` to `windows-link`, also there already, which is used on Windows only.

## Consequences

- A deleted asset is in the trash that the person knows, with its `.vmeta` as a file of its own. Both have to come back for the asset to have its identity again.
- `put` gives where the file is now, so an undo of a deletion (#1380) can bring it back.
- The code for Linux is tested on macOS and on Linux, in a folder of a test. The trash of macOS is tested as it is; the test takes its file back.
