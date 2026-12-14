# REQ-EDITOR-120: The Inspector writes the names of components and fields as words

| Field | Value |
|---|---|
| ID | REQ-EDITOR-120 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show the name of a component and of each of its fields as words, each with a capital, not as the identifier that the scene stores.

## Rationale

The Inspector showed `emissive_intensity`, `base_color_texture` and `DirectionalLight`: the names of the code. The editors of shipped engines show words, and so does the design of the editor ("Half Extents", not "half_extents").

## Acceptance criteria

1. A name in snake case is split at each `_`: `emissive_intensity` is "Emissive Intensity".
2. A name in Pascal case is split where a capital starts a word: `DirectionalLight` is "Directional Light"; a run of capitals is one word, `UIText` is "UI Text".
3. A word that is an abbreviation is written in capitals: `ao_strength` is "AO Strength", `ev100` is "EV100".
4. The headers of sections, the names of rows, the items of Add Component and the accessible names of the fields use the words; the scene keeps the identifiers.

## Verification

| Criterion | Test |
|---|---|
| 1 to 3 | `req_editor_120_*` in `crates/vibe-editor/src/shell/inspector/words.rs` |
| 4 | `req_editor_120_names_are_words` in `crates/vibe-editor/tests/inspector/grid.rs`, and the tests of the Inspector, which find fields by such names |

## Notes

The accessible name of a field is the component and the path of the field in words, and the letter of an axis or a part: "Point Light Color R", "Collider Half Extents X".
