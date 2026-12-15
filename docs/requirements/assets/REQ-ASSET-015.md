# REQ-ASSET-015: The project file has the ending `.vproject`

| Field | Value |
|---|---|
| ID | REQ-ASSET-015 |
| Area | Assets |
| Priority | Low |
| Status | Verified |
| Source | Issue #468; decision 2 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-assets`, `vibe-editor` |

## Requirement

The file that describes a project SHALL have a name that the project chooses and the ending `.vproject`, and no code SHALL know the fixed name `vibe.project.toml`.

## Rationale

The project file has one fixed name, `vibe.project.toml` (`PROJECT_FILE_NAME` in `crates/vibe-assets/src/project/descriptor.rs`). Every project has a file of the same name, and a tool sees a general TOML file. With an ending of its own the file says which project it is and what kind of file it is.

## Acceptance criteria

1. The editor writes the file of a new project as `<name>.vproject`, where the name is the name of the project in a form that is safe for a file.
2. The content is TOML, as today (decision 1 of ADR-0017). A file that is renamed from `vibe.project.toml` to `<name>.vproject` is read as it is.
3. A folder is a project when it has one file that ends in `.vproject`. A folder that has only `vibe.project.toml` is not a project.
4. The search for the project from a folder inside it finds the `.vproject` file.
5. A folder with more than one `.vproject` file is an error that names the files.
6. The list of recent projects of the editor opens a project by its `.vproject` file.
7. No code names `vibe.project.toml`.

## Verification

Tests named `req_asset_015_*` in `vibe-assets`, with a temporary folder: a project is found from a folder inside it; a folder with the old file only; two project files in one folder. Tests of the editor for a new project and for the recent projects.

## Notes

The old name is not read after this change, by the decision of the maintainer in pull request #469.

Which characters a project name may have in a file name is left to the design.

### As built (issue #512)

All seven criteria are built, so the status is `Verified`.

**The functions** are in `crates/vibe-assets/src/project/file.rs`: `project_file_name(name)` gives the file name of a new project, `project_file_in(folder)` gives the project file of a folder, `has_project_file(folder)` says whether a folder has one or more, and `is_project_file(path)` tests a name. The constant is `PROJECT_FILE_ENDING`. `PROJECT_FILE_NAME` is gone.

**The name of the file (criterion 1).** It is the name of the project and `.vproject`. A character that a file name cannot have on one of Windows, macOS and Linux (`< > : " / \ | ? *` and a control character) becomes `_`. Spaces and dots at the two ends are taken off. When nothing is left, the name is `project`. Spaces inside the name and letters of any language stay. The names that Windows keeps for devices, such as `CON`, are not handled.

**The file keeps its name.** The name is given when the project is made. When the project gets another name later, the file is not renamed: the project is found by the ending, not by the name. `ProjectState::file` of the editor has the path, and Save Project writes there.

**Finding the file (criteria 3, 4 and 5).** The ending is compared without regard to upper and lower case, as for `.vscene`. A name that is only the ending (`.vproject`) is not a project file, and a folder with such a name is not one either. `ProjectDescriptor::find_in_directory` goes up from a folder and stops at the first folder that has a project file. A folder with more than one gives `ProjectError::SeveralProjectFiles`, with the folder and the files in the order of their names; the search does not go on above it. When no project is found, `ProjectError::NotFound` has the folder that the search started from.

**The editor.** A new project is refused in a folder that has a project file already, also when it has several. A folder with several is not opened, and the message names the files.

**Recent projects (criterion 6).** The list keeps the folder of each project, as before, and not the path of the file. An entry stays on the list while its folder has a project file, and the project is opened by that file. A folder that has only `vibe.project.toml` stays on the list, shown as missing by the project browser, from which the user removes it (REQ-EDITOR-202); until #792 it was taken off the list when the editor started.

**Criterion 7** was checked with a search of `crates/`: the old name is only in the tests of criterion 3, which need it.

Tests: `req_asset_015_*` in `crates/vibe-assets/tests/project_files.rs`, in `crates/vibe-assets/src/project/file.rs` and in `crates/vibe-editor/tests/session/projects.rs`.
