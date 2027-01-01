# REQ-RND-052: A game on a project draws with the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-RND-052 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #681; ADR-0045 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A game that starts on a project SHALL draw with the render settings in the file `Rendering.json` of the project's folder of configuration, over the configuration that its code gives.

## Rationale

The render settings of a game were code only (`Game::render_pipeline_config`). The editor cannot run the code of a game, so its viewport drew with settings of its own: the demo had light that bounces in probes, ambient occlusion and temporal smoothing in the game, and none of them in the viewport, where the faces in the shade looked flat. Settings that are data of the project can be read by both, and changed in the editor.

## Acceptance criteria

1. The file holds a choice for each slot of the frame, by name: the surface and the colour behind it, the shadows of the sun and of lamps, ambient occlusion, reflections, clear coats, levels of detail and light through thin surfaces (`Off`, `Low`, `Medium`, `High`, `Ultra`), the indirect light (`SkyOnly`, `Probes`), contact shadows, transparent objects, smoothing (`Off`, `Fast`, `Temporal`), exposure (`Fixed`, `Adapting`), bloom and tone mapping. A field or a word that is not known is refused, with its name in the message.
2. A field that the file leaves out has the value of the engine's default frame, so an empty file gives `RenderConfig::default()`. A tier gives the ready set of that tier (`QualityTier`).
3. What the file does not describe stays as the code set it: the game's own features, the output and the debug settings.
4. Each slot that the file describes replaces the one of `Game::render_pipeline_config`, whether that is called before or after `Game::project`.
5. Without the file the game draws with the configuration of its code, or the default. A file that cannot be read is written to the log with its path and the reason, and the game draws as without it.
6. The demo sets no render settings in code, and draws with those of its project.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_rnd_052_the_choices_are_written_and_read_by_their_names`, `req_rnd_052_a_field_or_a_word_that_is_not_known_is_refused` in `crates/vibe-renderer/src/render_choices/tests.rs` |
| 2 | `req_rnd_052_the_default_choices_are_the_default_frame`, `req_rnd_052_a_choice_gives_the_ready_set_of_its_tier` in the same file |
| 3 | `req_rnd_052_what_the_choices_do_not_describe_stays` in the same file, and `req_rnd_052_the_settings_of_the_project_go_over_those_of_the_code` in `crates/vibe-engine/tests/project.rs` |
| 4 | `req_rnd_052_the_settings_of_the_project_go_over_those_of_the_code` |
| 5 | `req_rnd_052_without_a_readable_file_the_code_decides` in `crates/vibe-engine/tests/project.rs` |
| 6 | `req_rnd_052_the_demo_draws_with_the_render_settings_of_its_project` in `demo/game/tests/start.rs` |

## Notes

The format and the precedence are decided in ADR-0045. The finer settings of each version (the radius of the occlusion, the steps of the reflections) are not in the file; a game sets them in code, and the file replaces them when it describes their slot.
