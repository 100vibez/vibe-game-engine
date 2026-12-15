# REQ-EDITOR-255: The File menu quits as the system does, saves the project by a key, and opens recent projects

| Field | Value |
|---|---|
| ID | REQ-EDITOR-255 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #855 (second review, item 8); `docs/editor/design.md`, "Principles" 7 |
| Crates | `vibe-editor` |

## Requirement

The File menu SHALL end with the system's item that closes the editor, with its key; SHALL give Save Project a key; SHALL list the recent projects in a submenu that opens them; and SHALL hold only what a user does with projects, builds and scenes.

## Rationale

The second review found Exit without a key where every program of macOS quits with Cmd+Q, Save Project without a key, no way to open a recent project but the project browser, and "Write Component Types", a step of the editor's knowledge of the game, among the files. Shipped editors name the item as the system does, give it the system's key, and list the recent projects under File.

## Acceptance criteria

1. On macOS the last item is "Quit Vibe Editor" with Cmd+Q; elsewhere it is "Exit", with no key of its own (the system closes the window with its own key). Either asks about unsaved changes as closing the window does.
2. Save Project shows the key Alt+Cmd+S (Ctrl+Alt+S off macOS), the key that saves everything in shipped programs, and the key saves the project.
3. "Open Recent Project", after Open Project, lists the recent projects, newest first, by name with the folder in the tooltip. A click opens the project as the project browser does, after asking about unsaved changes. A project whose folder is gone is shown disabled, and the submenu is disabled while there is no recent project or a project cannot be opened (REQ-EDITOR-031).
4. The File menu has no "Write Component Types": the game's components are updated from Add Component in the Inspector (REQ-EDITOR-081).

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_255_quit_has_the_key_of_the_system` in `crates/vibe-editor/tests/file_menu.rs`; `tests/shell.rs` and `tests/save_dialogs.rs` close through the item |
| 2 | `req_editor_255_save_project_has_a_key` in `crates/vibe-editor/tests/file_menu.rs` |
| 3 | `req_editor_255_open_recent_project_opens_it` in `crates/vibe-editor/tests/file_menu.rs` |
| 4 | `req_editor_255_the_file_menu_has_no_internal_steps` in `crates/vibe-editor/tests/file_menu.rs`; the snapshot `tests/snapshots/file_menu.png` |
