# ADR-0109: The theme styles every text field through egui's style of text fields

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#886) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | [REQ-EDITOR-254](../requirements/editor/REQ-EDITOR-254.md). Issue #855 |

## Context

The second review of the editor (#855) found the text fields unlike the rest of the theme: the text sat against the top border while the label beside it was centred, and the outline of a field with the keyboard's focus was white, where the design asks for a ring of `accent` (`docs/editor/design.md`, "Interaction rules").

egui draws a text field with a style of its own (`TextEditStyle`), not with the colours of the widgets that the theme sets (ADR-0037, ADR-0136). That style aligns the text at the top left and outlines a focused field in the colour of selected text (`visuals.selection.stroke`), which the theme keeps the colour of text, because egui also paints selected text and the label of a selected button in it. A number field of egui (`DragValue`) becomes such a text field while the user types into it, so the Inspector's numbers had the white ring too.

## Options

1. **Paint over each field.** Every place that draws a text field gives it a frame and an alignment of its own, and the Inspector paints a ring of the accent over a number field that is being typed into. Ten places in the shell, and every new one, would have to remember it; the number field cannot be given a frame, so its ring is painted over egui's.
2. **The colour of selected text is the accent.** One line in the style, but selected text and the label of a selected button turn blue on the blue of the selection, below 3:1.
3. **The theme gives egui a style of text fields.** egui asks a provider for the style of each text field, with its state (focused or not) and its classes. The theme registers its own provider, which takes egui's default and changes two things: the text is centred in the height of the field, and a focused field has the ring of the accent, 2 points wide, without moving its text. The provider is behind egui's feature `experimental`, which adds no dependency and changes nothing else.

## Decision

Option 3, with a widget of the theme for what a style cannot do: `theme::text_field` cuts a long text with an ellipsis while the field does not have the focus, at its end, or in its middle for a path, and shows the whole text in the field while it has the focus.

## Consequences

- Every text field of the editor, the number fields while they are typed into, the searches and the renaming of a row look alike, and a new one needs no code to look right.
- The API of style providers is experimental in egui 0.38. An upgrade of egui that changes it changes `crates/vibe-editor/src/shell/theme/text_style.rs` in the same pull request; `tests/theme_widgets.rs` fails when the provider no longer takes effect.
- `crates/vibe-editor/Cargo.toml` names the feature; `Cargo.lock` does not change.
