# REQ-RND-074: A build for development reads its shaders from the sources and follows their changes

| Field | Value |
|---|---|
| ID | REQ-RND-074 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #926; ADR-0115, option 7.4 and step 7; ADR-0120 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A program built with debug assertions and started with the environment variable `VIBE_SHADER_SOURCES` naming a folder SHALL draw with the renderer's shader files of that folder instead of the copies in the program, SHALL draw with a changed file within a second of its being saved, without a new start, and SHALL go on drawing, with the shaders that it had, when a changed file does not compile, reporting the error with the file, the line and the compiler's message in its log; a program built without debug assertions SHALL ignore the variable.

## Rationale

A change of one of the renderer's shaders was a build of `vibe-renderer` and of every crate above it, 2.1 to 2.7 seconds on the M5, and a new start of the game (ADR-0115, "Measurements of the build"). Reading the file that changed and making the passes that read it again takes a fraction of that, and keeps the game where it was. A mistake in a shader, which is common while one is being changed, must not end the game or lose the GPU device: the game keeps the last shaders that compiled, and says where the mistake is. A shipped game must not read shaders that its player's environment names.

## Acceptance criteria

1. With the variable set to a copy of `crates/vibe-renderer/src/shaders`, a renderer draws with the files of the copy: a change of the tone mapping in the copy changes the picture within a second, with the same renderer.
2. A change of a file that no longer compiles neither panics nor loses the device; the picture stays as before the change, and the log has one error that names the file of the copy, the line and the column of the mistake, and the compiler's message.
3. A pass that is made for the first time while a file does not compile is made from the copies in the program; when the file compiles again, the pass is made again from it.
4. Only the passes that read a changed file are made again; the others keep what they had.
5. A build without debug assertions has none of this code: the variable changes nothing, and every shader is the copy in the program.
6. Without the variable, every shader is the copy in the program.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_rnd_074_a_changed_shader_changes_the_picture_and_a_broken_one_keeps_it` in `crates/vibe-engine/tests/shader_sources.rs` (draws; skipped without a GPU) |
| 2 | `req_rnd_074_an_error_is_found_in_its_file_with_its_line`, `req_rnd_074_an_error_of_the_meaning_is_found_too` in `crates/vibe-renderer/src/shader_files/tests.rs` |
| 1 | `req_rnd_074_a_file_whose_text_changed_is_read_again`, `req_rnd_074_a_file_that_cannot_be_read_keeps_its_text` in the same file |
| 4 | Inspection: `PassParts::make` in `crates/vibe-renderer/src/pipeline_builder/node.rs` makes a node again only when its record of files is out of date; the log of the test names the one pass that was made again |
| 5 | `req_rnd_074_a_shipped_build_reads_no_shader_folder` in `crates/vibe-renderer/src/shader_files.rs`, run by `cargo test --release -p vibe-renderer --lib shipped` |
| 6 | `req_rnd_074_without_the_variable_the_copies_in_the_program_are_used` in `crates/vibe-renderer/src/shader_files/tests.rs` |

## Notes

The shaders of text, of the boxes of menus and of the BRDF table are not in `src/shaders/` and are not read from the sources. A file is read while a pass is made; read at any other time, it is the copy in the program, so that no pipeline is made from a file that does not compile outside of the error scopes of an attempt (ADR-0120).
