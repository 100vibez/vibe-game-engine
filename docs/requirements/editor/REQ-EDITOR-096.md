# REQ-EDITOR-096: Project Settings edit the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-096 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #681; ADR-0045 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

The editor SHALL show and change the render settings of the open project in a Project Settings window, and SHALL write each change to the project's file of render settings.

## Rationale

The render settings of a game are data of its project (REQ-RND-052). The user changes them where the effect can be seen, in the editor, without writing JSON.

## Acceptance criteria

1. `Edit > Project Settings...` opens the window while a project is open, and is disabled without one.
2. The window has one control for each choice of the file, showing its value, and names the file that it writes.
3. A change is written to the file at once, and the file reads back as the choices shown. A failure to write is reported in the Console and leaves the settings in the viewport as they are.
4. When the choices describe a frame that the renderer refuses, the window says why.
5. A project that the editor creates has the file, with the choices of a new project: shadows of the high tier, probes, ambient occlusion and reflections of the medium tier, contact shadows, bloom and temporal smoothing.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_096_project_settings_need_a_project` in `crates/vibe-editor/tests/project_settings.rs`, with `egui_kittest` |
| 2, 3 | `req_editor_096_a_change_in_the_window_is_written_to_the_file` in the same file, and `req_editor_096_a_change_is_written_and_drawn` in `crates/vibe-editor/src/session/rendering.rs` |
| 4 | By inspection of `crates/vibe-editor/src/shell/project_settings/mod.rs`: the window shows the error of `RenderConfig::validate` |
| 5 | `req_editor_096_a_new_project_has_the_settings_of_a_new_project` in `crates/vibe-editor/src/session/rendering.rs` |

A failure to write (criterion 3) is reported by `EditorSession::set_render_choices`, checked by inspection.

## Notes

During Play in the Viewport a change also reaches the running game at once (REQ-EDITOR-267).
