# REQ-EDITOR-303: Names of assets can be repaired by their old paths

| Field | Value |
|---|---|
| ID | REQ-EDITOR-303 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1504; [ADR-0189](../../decisions/ADR-0189-assets-are-named-by-identity.md) |
| Crates | `vibe-editor` |

## Requirement

The program of the editor SHALL have an option that gives every name in the scenes of a project whose identity no file has the identity of the file at the path in that name.

## Rationale

A project that was copied without its `.vmeta` files gets new ones, with new identities. Every asset in its scenes is missing then, though the files are where they were and the names still have their paths.

## Acceptance criteria

1. `vibe-editor --name-assets-by-old-path <folder of the project>` works without a window. It also does what `--name-assets-by-identity` does (REQ-EDITOR-299, criterion 6).
2. A name whose identity no file has gets the identity of the file at its old path. A file without a `.vmeta` gets one.
3. A name whose identity one or several files have is not looked for at its old path.
4. The program lists each repaired name with its scene, its entity and the file. It lists each name that it could not repair with the reason, and then the exit code is 1.
5. Only names of assets change in a scene file. A second run changes no file.
6. Nothing else uses the old path to find an asset: no game, no build, and no save in the editor.

## Verification

`req_editor_303_the_program_finds_assets_by_their_old_paths` in `crates/vibe-editor/tests/asset_names.rs` runs the program on a project: criteria 1 to 5, with a lost identity, one whose file moved while another file is at the old path, a path without a file, a name without a path, and an identity that two files have. Criterion 6 by inspection: only `repair_project` asks for old paths; the test also shows that the other option leaves a lost name.

## Notes

- Another file can be at the old path now. The program cannot know it, so a person starts it and reads the list.
- The names in the code of a game and in the project file are paths, and need no repair.
