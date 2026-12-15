# REQ-EDITOR-031: A project is opened from the project browser

| Field | Value |
|---|---|
| ID | REQ-EDITOR-031 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #74; issue #45; issue #546; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The project browser SHALL list the recent projects and open the one the user chooses, or a project folder chosen in a file dialog, in place of the open scenes; a project that cannot be opened SHALL be reported in the browser and in the Console.

## Rationale

The Assets pane shows the open project's content folder, and nothing in the egui editor could open a project. In the old interface, opening another project leaves the scenes of the previous one open and asks nothing, so a user goes on editing files of a project that is no longer shown; the failure of an open is only written to the Console.

## Acceptance criteria

1. File > Open Project... shows the project browser at its page Recent Projects. It lists the recent projects by name, each with its folder and when it was last opened (REQ-EDITOR-201), or says "No recent projects".
2. A click selects a project; Open opens the selected one, and is disabled while none is selected. A double click opens a project. The first project is selected when the browser opens, and the keyboard chooses and opens one (REQ-EDITOR-201).
3. Open Other... asks for a folder in a file dialog and opens the project in it; cancelling the file dialog changes nothing.
4. Opening a project closes every open scene, after the question of REQ-EDITOR-034, then opens the scene files that were open in that project last, in the same order, and makes the one that was active the active one. A file that no longer exists is left out. When none opens, it opens the project's default scene, or, when it has none, a new scene as File > New Scene makes it (REQ-EDITOR-097). The browser closes.
5. The opened project becomes the first recent project and the last project in the preferences; both are saved at once.
6. When the project cannot be opened, the browser stays open and says why in its footer, the Console has an error, and the open scenes and project are unchanged.
7. New Project in the side of the browser shows its page of a new project (REQ-EDITOR-032).
8. Cancel, Escape and a click beside the browser close it; the welcome window (REQ-EDITOR-200) has no Cancel.
9. The editor keeps the scene files open in the project, and which one is active, in `.vibe/Saved/open_scenes.json` in the project folder, with paths relative to it. It writes the file in the frame in which they change, before the scenes of the project are closed, and when the project is saved; untitled scenes, which have no file, are not kept.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/dialogs.rs`, and `req_editor_031_switching_project_replaces_the_scenes_unless_it_fails` in `crates/vibe-editor/tests/session/projects.rs`, all named `req_editor_031_*`. That each recent project shows its folder and when it was last opened (criterion 1) is checked by `req_editor_031_each_recent_project_shows_its_folder_and_when_it_was_opened`. The scenes that a project opens with (criteria 4 and 9) are checked by `req_editor_031_a_project_opens_with_the_scenes_that_were_open_in_it` and `req_editor_031_a_scene_file_that_is_gone_is_left_out` in `tests/session/projects.rs`, and by `req_editor_031_a_scene_saved_in_a_new_project_opens_with_the_project`, in which the file is written by a frame of the shell. The native file dialog is replaced by a picker that answers with prepared paths.

## Notes

The rule is the session operation `EditorSession::switch_project`; `open_project`, which leaves the open scenes open, was the operation of the old interface. The shell asks for files and folders through the `FilePicker` trait; the window installs one that shows the native dialogs of `rfd`. Recent projects whose folder no longer exists stay in the list, shown as missing (REQ-EDITOR-202); until #792 they were removed from it when the editor started. Before #546, a project opened only its default scene, which the editor never sets, so a project always opened with a new empty scene. The `.vibe` folder is generated and is not kept in version control, so the list of open scenes belongs to one user.
