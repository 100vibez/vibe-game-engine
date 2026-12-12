# REQ-RND-026: A texture that does not fit into the GPU does not stop the program

| Field | Value |
|---|---|
| ID | REQ-RND-026 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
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

| Criterion | How |
|---|---|
| 1 and 3 | `req_rnd_026_textures_that_do_not_fit_are_replaced_and_the_loaded_ones_stay` in `crates/vibe-engine/src/render/state/scene_objects/memory_tests.rs`: a texture of each kind does not fit, and the scene is drawn |
| 2 | `a_texture_that_does_not_fit_is_named_with_its_size` in `crates/vibe-engine/src/render/textures.rs` |

The test does not fill the memory of the GPU. It makes a second device that may use only a small part of it (`MemoryBudgetThresholds` of `wgpu`), so that `wgpu` refuses each texture with the same error as for a full memory. Not every driver tells how much memory is in use; there the test is skipped with a message. It ran on an RTX 2080 Super with Vulkan on 2026-12-12.

## Notes

Loading a smaller version of the texture would be better than the default one. It belongs to streaming.
