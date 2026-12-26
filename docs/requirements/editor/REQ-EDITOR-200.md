# REQ-EDITOR-200: Without a project the editor opens on the welcome window

| Field | Value |
|---|---|
| ID | REQ-EDITOR-200 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #792; issue #855 (second review, item 9); `docs/editor/design.md`, "Project browser" and "Empty states"; supersedes REQ-EDITOR-035 |
| Crates | `vibe-editor` |

## Requirement

When the editor starts and no project opens, it SHALL show the project browser over the whole window, with no scene and nothing to cancel, until a project is open.

## Rationale

The editor without a project showed a new untitled scene behind a bare "Open Project" dialog of egui's own buttons, so the first thing a user saw was an editor full of panes that belonged to no project, and a dialog that could be cancelled into it. A shipped editor opens on a window of its own that leads to a project.

## Acceptance criteria

1. With `project.auto_load_last_project` off (the default), the editor starts with no scene and the project browser filling the window: no top bar, panes or status bar are drawn, and the browser has no Cancel.
2. With it on, and `project.last_project_path` naming a project that opens, the editor starts with that project open, as in REQ-EDITOR-031, and no browser.
3. With it on and a last project that cannot be opened, the editor starts as in criterion 1, and the browser says why the project did not open.
4. Opening or creating a project from the welcome window closes it and shows the editor with the project. A project that opens in the background (REQ-EDITOR-192) keeps the window, with a spinner and "Opening \<folder>…" in its footer, until it is open; when it fails the window says why.
5. Escape on the page of a new project goes back to the recent projects; it does not close the window.
6. File > Open Project and File > New Project show the same browser as a dialog over the editor, with Cancel.
7. While the welcome window is shown, the editor's window has the size of its card, 960 by 620 points, in the middle of the screen, and the card fills it with the window's own corners. When a project opens, the window takes the editor's size from the preferences, in the middle of the screen. The size of the welcome window is not saved as the editor's. A window that the user makes larger shows the card in its middle.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/project_browser.rs`, named `req_editor_200_*`, call `EditorShell::start`, as `window::run` does; `req_editor_200_the_window_takes_the_size_of_the_welcome_card` checks the size that the shell asks of the window (criterion 7), and screenshots of the real window its size and place. `req_editor_005_window_presents_frames` in `crates/vibe-editor/tests/window.rs` runs it in a real window. The look by the screenshots of the pull request and the snapshot `project_browser_welcome`.

## Notes

The welcome window is the dialog of REQ-EDITOR-031 drawn in place of the editor, so both have the same pages and keys. While the welcome window is shown the shortcuts of the editor do not work, as for any dialog.
