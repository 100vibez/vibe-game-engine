# REQ-EDITOR-081: The editor writes the component types again by running the program of the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-081 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #608, issue #809, issue #855; ADR-0028; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL write `Components.vtypes` of the project again by running the program of the game with `VIBE_WRITE_COMPONENT_TYPES`, before a Play whose types are not up to date (REQ-EDITOR-230) and when the user asks, and SHALL read the types again when the program ends well.

## Rationale

The file of the component types is out of date after a change of the types of the game, until the game writes it again (ADR-0028). The user had to run the program by hand and open the project again.

## Acceptance criteria

1. Update Game Components, under the list of Add Component in the Inspector (REQ-EDITOR-255), runs the program with `VIBE_WRITE_COMPONENT_TYPES` set to `Components.vtypes` of the project, after Cargo built it when the project names a package (REQ-EDITOR-078). It is enabled while editing, when the project names a program and no program of the game runs.
2. When the program ends well, the editor reads the file again: a type that the program added is offered in Add Component without opening the project again. The Console says "Wrote the component types of the game".
3. A program that fails is an error in the Console (REQ-EDITOR-080), and the editor keeps the types that it knew.
4. In play mode, or while a program of the game runs, the types are not written, with a warning.
5. Play writes the types first when they are not up to date (REQ-EDITOR-078, REQ-EDITOR-230).
6. Stop, in the toolbar and by its key, ends a program that writes the types, so that one that does not end can be cancelled.
7. A program that ends well without changing the file is a warning, and the types are not read again.

## Verification

Tests in `crates/vibe-editor/tests/play_game/`, named `req_editor_081_*`, with a small program that writes a type of its own. `req_editor_081_add_component_updates_the_types` checks the item with `egui_kittest`: disabled without a program, and writing the types with one. `req_editor_081_a_run_of_the_types_can_be_stopped` checks criterion 6 with the toolbar, and `req_editor_081_a_program_that_writes_no_types_is_a_warning` criterion 7.

## Notes

The program runs once more at a Play after it changed. Cargo builds a package once, before that run, and both runs start the program that Cargo built (REQ-EDITOR-078).
