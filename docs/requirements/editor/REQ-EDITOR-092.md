# REQ-EDITOR-092: The editor's icons come from a bundled icon font of their own, through a generated table

| Field | Value |
|---|---|
| ID | REQ-EDITOR-092 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #663; `docs/editor/design.md`, "Icons"; ADR-0037 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL draw its icons from the bundled Phosphor 2.1.2 fonts, regular and fill, as two font families that hold nothing else, with code points taken from a table generated from the font's official mapping.

## Rationale

The editor had no icons (tracker #661). An icon font cannot be a fallback of the text font in egui: Inter 4.1 maps 745 code points of the Private Use Area, where the icon font puts its icons, so icons drew as letters and arrows of Inter; and Phosphor maps a to z, so it cannot come first either (ADR-0037). Code points typed by hand go wrong silently; one generated from `selection.json` cannot name an icon that the font does not have.

## Acceptance criteria

1. The families `icons` and `icons-fill` hold only the regular and the fill font of Phosphor 2.1.2; no family of text holds an icon font.
2. `crates/vibe-editor/src/shell/icons.rs` is written by `scripts/editor_icons.py` from the `selection.json` of each weight in the package `@phosphor-icons/web` 2.1.2, which the script accepts only with the SHA-512 that npm publishes; the script refuses fonts in the editor that differ from those of the package and names that are missing from either weight, and `--check` fails when the file differs from what it writes.
3. Every icon of the table has a glyph in both families, and drawing it covers pixels.
4. A contact sheet of every icon, with its constant and its official name, matches a stored snapshot, which is checked by eye against the official catalogue when the table changes.
5. The fonts are unmodified, with the MIT licence of Phosphor and a row each in `crates/vibe-editor/assets/icons/README.md`.

## Verification

`req_editor_092_*` in `crates/vibe-editor/tests/theme.rs`: one checks the families of criterion 1; one checks criterion 3 for every entry of `icons::ALL`, in both weights, by `has_glyph` and by laying the icon out and finding a glyph with a size; one draws the contact sheet and compares it with `tests/snapshots/icon_contact_sheet.png` (criterion 4). Criterion 2 is checked by running `python3 scripts/editor_icons.py --check`, which needs the network.
