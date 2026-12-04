# REQ-RND-026: A texture that does not fit into the GPU does not stop the program

| Field | Value |
|---|---|
| ID | REQ-RND-026 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #163 |
| Crates | `vibe-engine` |

## Requirement

When the memory of the GPU is not enough for a texture of a material, the engine SHALL report it and go on drawing.

## Rationale

`wgpu` reports the missing memory to its default error handler, which ends the program with a panic. The user does not learn which file was too large, and an editor would lose unsaved work.

## Acceptance criteria

1. A texture for which the memory is not enough is replaced by the default texture of its kind, and the scene is drawn.
2. The log names the file and its size, once for each file.
3. Textures that are already loaded stay.

## Verification

A test that gives the engine an error in place of a texture, because a real lack of memory cannot be made on every machine. Once by hand on a GPU with 8 GB.

## Notes

Loading a smaller version of the texture would be better than the default one. It belongs to streaming.
