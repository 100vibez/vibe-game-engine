# REQ-ASSET-016: The metadata of an asset is written as JSON

| Field | Value |
|---|---|
| ID | REQ-ASSET-016 |
| Area | Assets |
| Priority | Low |
| Status | Proposed |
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
