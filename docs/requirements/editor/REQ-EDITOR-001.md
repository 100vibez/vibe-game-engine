# REQ-EDITOR-001: The editor's state and operations run without a window

| Field | Value |
|---|---|
| ID | REQ-EDITOR-001 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Rule 1 of `docs/decisions/ADR-0002-editor-ui-toolkit.md`; issue #66 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL keep its state and the operations on that state in a type that can be created and used with no window and no GPU device.

## Rationale

Until issue #66 the editor application held the window, the GPU state, the widgets and the editor's state in one object, and `vibe-editor` was a binary with no library target. No test could create a scene, change it and check the result, so the editor's tests did not exercise behaviour, and the defects listed in issue #44 passed with green tests. ADR-0002 makes this separation its first rule, because the test layer of the new interface is built on it.

## Acceptance criteria

1. `vibe-editor` has a library target, and a test outside the crate can create the editor's state.
2. With no window and no GPU device, a test can: create a scene; create, select, rename, copy, paste and delete entities; undo and redo; save a scene and load it again; enter and leave play mode; open and save a project.
3. A failure of such an operation is reported to the caller as a value or a message, not only written to the log.
4. The state reads and writes its preferences at a path given by the caller, so a test does not touch the user's configuration directory.
5. The source of the state does not name the window, GPU or widget libraries (`winit`, `wgpu`, `vibe_ui`).

## Verification

Integration tests in `crates/vibe-editor/tests/session/main.rs`, each named `req_editor_001_*`. They drive `vibe_editor::session::EditorSession` directly; `req_editor_001_session_code_names_no_window_or_gpu_api` checks criterion 5 by reading the source files.

## Notes

The state is the type `EditorSession`. Which scenes would lose changes, saving a scene that is not active, and creating a project or opening one in place of the open scenes are session operations since issue #74 (REQ-EDITOR-031 to REQ-EDITOR-034); the question itself is asked by the shell. The preferences still hold a dock layout type that `vibe-ui` defines; it goes away with the old interface (issue #77).
