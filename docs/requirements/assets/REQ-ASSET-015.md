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
