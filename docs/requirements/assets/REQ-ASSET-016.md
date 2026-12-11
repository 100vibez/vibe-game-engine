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

The file beside an asset that holds its metadata (`.vmeta`) SHALL be written as JSON, and a file in TOML SHALL still be read, with the same GUID.

## Rationale

ADR-0017 decides that a file that a program writes is JSON. The editor writes a `.vmeta` for every asset when it scans the folders of a project, and it is TOML today (`crates/vibe-assets/src/vmeta.rs`). The file holds the GUID of the asset. A GUID that changes breaks every name that uses it (REQ-ASSET-014), so the change of syntax must not lose one.

## Acceptance criteria

1. A new `.vmeta` is written as JSON, with indentation and a fixed order of its fields. The same metadata gives the same bytes.
2. A `.vmeta` in TOML is read, and gives the same GUID and the same settings as before.
3. A `.vmeta` in TOML is written as JSON the next time its content changes. A scan that changes nothing writes no file.
4. A `.vmeta` that is neither JSON nor TOML of this kind is an error that names the file. The asset does not get a new GUID in its place.
5. One place in the code reads the old syntax, and the rest asks it.

## Verification

Tests named `req_asset_016_*` in `vibe-assets`, with a temporary folder: a file of each syntax gives the same metadata; a TOML file after a change is JSON with the same GUID; a scan with no change writes nothing; a damaged file.

## Notes

It goes well together with REQ-ASSET-014, which is the first reader of these files in a game.

The ending `.vmeta` stays.
