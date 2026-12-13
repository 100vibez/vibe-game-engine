# REQ-RND-026: A texture that does not fit into the GPU does not stop the program

| Field | Value |
|---|---|
| ID | REQ-RND-026 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #163; issue #593; `docs/decisions/ADR-0032-sending-textures.md` |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

When the memory of the GPU is not enough for a texture of a material, the engine SHALL report it and go on drawing.

## Rationale

`wgpu` reports the missing memory to its default error handler, which ends the program with a panic. The user does not learn which file was too large, and an editor would lose unsaved work.

## Acceptance criteria

1. A texture for which the memory is not enough is replaced by the default texture of its kind, and the scene is drawn.
2. The log names the file and its size, once for each file.
3. Textures that are already loaded stay.
4. All of this is also true when the texture fits and only the memory for sending it to the GPU is not enough. The GPU is not lost.

## Verification

| Criterion | How |
|---|---|
| 1 and 3 | `req_rnd_026_textures_that_do_not_fit_are_replaced_and_the_loaded_ones_stay` in `crates/vibe-engine/src/render/state/scene_objects/memory_tests.rs`: a texture of each kind does not fit, and the scene is drawn |
| 1 | `the_gpu_refuses_a_texture_with_the_error_that_the_engine_handles` in the same file: a GPU whose memory is limited refuses a texture, and the engine leaves it out without another error |
| 4 | `req_rnd_026_the_gpu_stays_when_only_the_memory_for_sending_is_missing` in `crates/vibe-engine/src/render/texture_upload/tests.rs`: a texture is made, the memory for sending is filled, and filling the texture gives the error that the engine handles, with the GPU still there. `a_texture_has_the_bytes_that_were_sent` in the same file reads textures back |
| 2 | `a_texture_that_does_not_fit_is_named_with_its_size` in `crates/vibe-engine/src/render/textures.rs` |

The tests do not fill the memory of the GPU.

The first test lets the textures use no more memory than the ones that are loaded already, and the engine refuses a texture beyond that with the error that `wgpu` gives for a full memory (`Textures::fill_memory`, only in tests). From there on, the engine does what it does for a real GPU. The test runs on every GPU, and its result does not depend on the other programs on the computer.

The second test shows that a real GPU refuses with that error. It makes a second device that may use only a small part of the memory (`MemoryBudgetThresholds` of `wgpu`), so that `wgpu` refuses a texture as large as the GPU allows. Not every driver tells how much memory is in use; there the test is skipped with a message. The part that a driver offers depends on what the whole computer uses (Mesa's software driver counts all memory in use, other programs included), so a texture can fit after all when other programs have freed memory in between; then the test is skipped with a message too. Its texture has all its data, so that it can be made and filled without an error. Until issue #572, the first test used this device, and it failed now and then on CI when a texture fit after all. The device ran on an RTX 2080 Super with Vulkan on 2026-12-12.

The test of criterion 4 uses such a device too, and is skipped for the same reasons.

## Notes

Loading a smaller version of the texture would be better than the default one. It belongs to streaming.
