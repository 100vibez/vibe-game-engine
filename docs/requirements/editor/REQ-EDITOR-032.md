# REQ-EDITOR-032: A project is created from the New Project dialog

| Field | Value |
|---|---|
| ID | REQ-EDITOR-032 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #74; issue #855 (second review, item 5); `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The page of a new project of the project browser SHALL create a project named as the user types in a new folder of that name inside the chosen location and open it, and SHALL say in the dialog why a project cannot be created there.

## Rationale

In the old interface the dialog only refuses an empty name. Any other problem, such as a missing location or a project already in the folder, closes the dialog and is written to the Console, so the user types everything again. A location that does not exist is created with all its parents, so a typing error makes folders in unexpected places.

## Acceptance criteria

1. File > New Project... and New Project in the side of the project browser show the page, with the template Sun and Sky (REQ-EDITOR-203), the name "My Project" and, as the location, the folder of projects: the folder in which the user last created a project; else the folder that holds the last project, when that folder is a folder of projects and not part of a repository of source code (no `.git` in it or in a folder above it); or else the user's documents or home folder.
2. Browse... asks for the location in a file dialog and puts the chosen folder in the location field.
3. Create, or Enter in either field, creates the project in `<location>/<name>`, with spaces trimmed from both ends of the name: the project file, `Content/Scenes` with the start scene `Main.vscene`, `Config` and the generated folders. The project is then opened as in REQ-EDITOR-031, after the question of REQ-EDITOR-034, with the saved start scene of its template (REQ-EDITOR-203), and the browser closes.
4. The page stays open and says why in its footer, and nothing is created, when the name is empty, contains `/` or `\`, or is `.` or `..`; when the location is empty or not a folder; when a file has the project folder's path; or when the project folder holds a project already.
5. Cancel and Escape close the browser; in the welcome window (REQ-EDITOR-200), Escape goes back to the recent projects.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/dialogs.rs`, and `req_editor_032_create_project_checks_the_name_and_the_location` in `crates/vibe-editor/tests/session/projects.rs`, all named `req_editor_032_*`. The location in the user's documents or home folder (criterion 1) is checked by `req_editor_032_without_a_last_project_the_location_is_the_documents_or_home_folder`, the folder of projects by `req_editor_032_the_location_is_the_folder_of_projects` in `crates/vibe-editor/tests/dialogs.rs`, and the `Config` folder and the generated folders (criterion 3) by `req_editor_032_enter_creates_and_opens_the_project`.

## Notes

The rules are the session operations `EditorSession::new_project_folder`, which checks a name and a location, and `EditorSession::create_project`. A folder that exists and holds no project is used, as in the old interface.
