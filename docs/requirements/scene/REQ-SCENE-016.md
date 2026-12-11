# REQ-SCENE-016: A scene file names the version of its format, and a newer version is refused

| Field | Value |
|---|---|
| ID | REQ-SCENE-016 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #239; decision 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

A scene document SHALL carry the version of the scene format that it is written in, and the engine SHALL NOT read a document of a version that it does not know.

## Rationale

A scene file had nothing that says which shape of the format it is in. When the format changes, a reader cannot tell an old file from a new one, and an older engine reads a newer file as far as the names happen to match: the rest is dropped without an error. ADR-0011 keeps the text form as the source of every scene, so these files live for the whole life of a project.

## Acceptance criteria

1. A `SceneDocument` made in code has the current version, `SCENE_FORMAT_VERSION`, and writes it as the field `format_version`, the first field of the file.
2. A file without the field is read as version 1.
3. A file of the current version is read.
4. A file of a newer version is not read. The error names the version of the file and the versions that the engine reads.
5. A file with the version 0, or with a value that is not a whole number from 0 to 4294967295, is not read.
6. Criteria 4 and 5 hold for `SceneDocument::load`, for `SceneDocument::from_json` and for reading a `SceneDocument` with `serde` directly, as the editor does.

## Verification

Tests named `req_scene_016_*` in `crates/vibe-scene/tests/format.rs`: the version of a new document and its place in the indented and the compact text (criterion 1), a file without the field (2), of the current version (3), of the next version, with the text of the error (4), with 0, a negative number, a fraction, a string, `null` and a number that is too large (5), and a newer file through `load` and through `serde_json::from_str` (6).

## Notes

The current version is 1, and it is the format as it was before the field existed. So no file has to be changed, and a file written by this engine is read by an older engine, which does not know the field and skips it.

The refusal is made while the field is read, so that no way of reading a document goes around it. The error is therefore a `SceneError::Json` with the text "the scene is written in format version N; this engine reads versions 1 to M", not a variant of its own.

Since REQ-SCENE-018 the current version is 2. Version 2 only adds a field, so a file of version 1, or without the field, is brought up to date by reading it: the document that was read has `format_version` 2 and is written as version 2. Criterion 2 holds in this sense: the file is accepted as a file of version 1.

When this requirement was written: bringing a file of an older version up to date when it is read is not part of this requirement, because there is no older version yet. ADR-0011 asks for it; it becomes a requirement with the first change of the format, when there is something to migrate and to test.

An entity or a component has no version of its own. A component type that changes its fields is covered by the format version of the file until a requirement says otherwise.
