# REQ-EDITOR-096: Project Settings edit the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-096 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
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

`req_editor_096_*` in `crates/vibe-editor/tests/project_settings.rs`, with `egui_kittest`, and in `crates/vibe-editor/src/session/rendering.rs`.
