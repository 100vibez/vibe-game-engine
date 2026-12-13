# REQ-INPUT-008: Every key that the window library names is a key of the engine

| Field | Value |
|---|---|
| ID | REQ-INPUT-008 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #564; item G5 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0024](../../decisions/ADR-0024-actions-with-a-value.md) |
| Crates | `vibe-core` |

## Requirement

Each key code of the window library SHALL be reported as a `KeyCode` of its own.

## Rationale

Before #564, `KeyCode` (`crates/vibe-core/src/window_report.rs`) had 63 keys: the letters, the digits, the arrows, five special keys, six modifiers and F1 to F12. Every other key, such as the number pad, Home, Delete, Caps Lock or a key of punctuation, was not reported at all (REQ-INPUT-001), so a game could not bind it and a player could not choose it.

## Acceptance criteria

1. Each of the 194 key codes of `winit::keyboard::KeyCode`, version 0.30, converts to a `KeyCode`, and no two convert to the same one.
2. A `KeyCode` has the name of its key code in the window library, except that the letters are `A` to `Z` and not `KeyA` to `KeyZ`. The names of the keys of before #564 do not change.
3. The press and the release of a key of the number pad and of a key of navigation are reported as `WindowReport::Key`.
4. `KeyCode::ALL` lists every key once.

## Verification

Unit tests in `vibe-core`:

| Criterion | Test |
|---|---|
| 1, 4 | `req_input_008_every_key_code_of_the_window_library_has_a_key_of_its_own` in `crates/vibe-core/src/key_code.rs` converts the 194 key codes, in the order of `KeyCode::ALL`, and counts 194 different keys |
| 2 | `req_input_008_punctuation_navigation_number_pad_and_modifiers_are_keys` in the same file; and an inspection: the list of `key_codes!` in that file pairs each name with the key code of the window library, and differs only for the letters |
| 3 | `req_input_008_a_key_of_the_number_pad_and_one_of_navigation_are_reported` in `crates/vibe-core/src/window_loop.rs` |

## Notes

**As built (#564).** `KeyCode` moved to `crates/vibe-core/src/key_code.rs`. One list in a macro gives the type, `KeyCode::ALL` and the conversion, so the three cannot differ. The window library marks its `KeyCode` as open to new variants; a key code that a later version adds converts to nothing until the list has it, and is not reported (REQ-INPUT-001). A key that the system does not identify (`PhysicalKey::Unidentified`) has no key code and is not reported either.

In a file of bindings a key is written by its name, such as `"NumpadAdd"` (REQ-INPUT-012).
