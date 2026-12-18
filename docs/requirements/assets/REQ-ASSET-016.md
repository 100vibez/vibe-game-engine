# REQ-ASSET-016: The metadata of an asset is written as JSON

| Field | Value |
|---|---|
| ID | REQ-ASSET-016 |
| Area | Assets |
| Priority | Low |
| Status | Verified |
| Source | Issue #468; decision 1 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-assets`, `vibe-editor` |

## Requirement

The file beside an asset that holds its metadata (`.vmeta`) SHALL be written and read as JSON only.

## Rationale

ADR-0017 decides that a file that a program writes is JSON. The editor writes a `.vmeta` for every asset when it scans the folders of a project, and it is TOML today (`crates/vibe-assets/src/vmeta.rs`). The file holds the GUID of the asset. Nothing names an asset by its GUID yet (REQ-ASSET-014 is not built), so the files of before can be written again with new GUIDs. After this change a GUID must not be lost without a word.

## Acceptance criteria

1. A `.vmeta` is written as JSON, with indentation and a fixed order of its fields. The same metadata gives the same bytes.
2. A scan that changes nothing writes no file.
3. A `.vmeta` that is not JSON of this kind is an error that names the file. The asset does not get a new GUID in its place. A file in TOML of before is such a file.
4. No code reads or writes a `.vmeta` in TOML.

## Verification

Tests named `req_asset_016_*` in `vibe-assets`, with a temporary folder: metadata is written and read back; two writes compared byte for byte; a scan with no change writes nothing; a damaged file and a TOML file are errors that name the file.

## Notes

The old syntax is not read after this change, by the decision of the maintainer in pull request #469. A project of before deletes its `.vmeta` files and the editor writes new ones. This repository has none.

It goes well together with REQ-ASSET-014, which is the first reader of these files in a game.

The ending `.vmeta` stays.

### As built (issue #487)

All four criteria.

**Writing.** `VMeta::save` writes what `VMeta::to_json` gives: JSON with an indentation of two spaces, the fields in the order of the type (`schema_version`, `guid`, `source_path`, `type`, `import`), an import setting only when it is set, and a line end at the end. A test compares a file with its expected text, byte for byte.

**Reading.** `VMeta::load` and `VMeta::from_json` read that JSON and nothing else. `to_toml` and `from_toml` are removed. The crate still uses TOML for the project file.

**A file that is not this JSON** is `VMetaError::ParseFailed`, with the path of the file. `load_or_create_vmeta` makes a new file only when there is none, so such a file stays as it is and its asset gets no new GUID. The scan of a folder stops at that file with the same error. The cases of the test: the TOML of before, JSON that is cut short, JSON without the fields, and an empty file.

**A scan that changes nothing writes no file (criterion 2).** This held before: a `.vmeta` that is there is only read. The test makes the files read-only after the first scan, so that a write would fail, and scans again.

**Portable paths (#821).** A registry scan writes the asset's path from the scanned folder with `/` separators in a new `.vmeta`. The tests compare the names of root and nested assets in two independent folders and check that scanning a copy leaves the metadata byte for byte unchanged, including an old absolute path.

**`VMETA_SCHEMA_VERSION` stays 1.** A file of before is not JSON, so it is refused whatever number it has.

**In the editor:** a scan that fails is written to the log, and the assets after the failing file are not in the registry. The editor shows no message for it. That was so before this change, and no file of the editor was changed.

Tests: `req_asset_016_*` in `crates/vibe-assets/tests/vmeta_files.rs`.

