# REQ-SCENE-016: A scene file names the version of its format, and a newer version is refused

| Field | Value |
|---|---|
| ID | REQ-SCENE-016 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
| Source | Issue #239; decision 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

A scene document SHALL carry the version of the scene format that it is written in, and the engine SHALL NOT read a document of a version that it does not know.

## Rationale

A scene file had nothing that says which shape of the format it is in. When the format changes, a reader cannot tell an old file from a new one, and an older engine reads a newer file as far as the names happen to match: the rest is dropped without an error. ADR-0011 keeps the text form as the source of every scene, so these files live for the whole life of a project.

## Acceptance criteria

1. A `SceneDocument` made in code has the current version, `SCENE_FORMAT_VERSION`, and writes it as the field `format_version`, the first field of the file.
2. A file without the field is refused with a diagnostic identifying the missing format version.
3. A file of the current version is read.
4. A file of a version other than the current one is refused. The error names both the file version and the current version.
5. A file with the version 0, or with a value that is not a whole number from 0 to 4294967295, is not read.
6. Criteria 2, 4 and 5 hold for `SceneDocument::load`, for `SceneDocument::from_json` and for reading a `SceneDocument` with `serde` directly, as the editor does.

## Verification

Tests named `req_scene_016_*` in `crates/vibe-scene/tests/format.rs`: the version of a new document and its place in the indented and the compact text (criterion 1), a versionless file refused (2), of the current version (3), of earlier and later versions, with the text of the error (4), with 0, a negative number, a fraction, a string, `null` and a number that is too large (5), and a newer file through `load` and through `serde_json::from_str` (6).

## Notes

Version 3 adds the local collider pose (REQ-SCENE-050, ADR-0165). Under the maintainer's decision on #673, this engine reads only the current scene version. Earlier format headers must be updated before loading, even for scenes without a collider pose. The repository scenes and fixtures are updated with the change.

Refusals are reported as `SceneError::Json`. The reader rejects missing or unsupported format versions before spawning components.
