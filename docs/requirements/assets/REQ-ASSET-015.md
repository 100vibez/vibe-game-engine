# REQ-ASSET-015: The project file has the ending `.vproject`

| Field | Value |
|---|---|
| ID | REQ-ASSET-015 |
| Area | Assets |
| Priority | Low |
| Status | Proposed |
| Source | Issue #468; decision 2 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-assets`, `vibe-editor` |

## Requirement

The file that describes a project SHALL have a name that the project chooses and the ending `.vproject`, and a project with the old file `vibe.project.toml` SHALL still be opened.

## Rationale

The project file has one fixed name, `vibe.project.toml` (`PROJECT_FILE_NAME` in `crates/vibe-assets/src/project/descriptor.rs`). Every project has a file of the same name, and a tool sees a general TOML file. With an ending of its own the file says which project it is and what kind of file it is.

## Acceptance criteria

1. The editor writes the file of a new project as `<name>.vproject`, where the name is the name of the project in a form that is safe for a file.
2. The content is TOML, as today (decision 1 of ADR-0017). A project file gives the same project under both names.
3. A folder that has `vibe.project.toml` is opened as a project, as today.
4. The search for the project from a folder inside it finds either file.
5. A folder with more than one project file is an error that names the files. This includes one file of each name.
6. The editor does not rename an existing project file by itself.
7. The list of recent projects of the editor opens a project of either name.
8. One place in the code knows the old name, and the rest asks it.

## Verification

Tests named `req_asset_015_*` in `vibe-assets`, with a temporary folder: a project of each name is found from a folder inside it; two project files in one folder. Tests of the editor for a new project and for the recent projects.

## Notes

Which characters a project name may have in a file name is left to the design.
