# ADR-0136: The theme draws its own drop-down, check box and dialog buttons

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#826) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-210, REQ-EDITOR-211, REQ-EDITOR-212. Issue #793 |

## Context

Step 1 of the editor's interface (#663, ADR-0037) gave egui a style made of the theme's tokens, so that egui's own widgets take its colours. Three of them still did not look like the design (`docs/editor/design.md`): egui's combo box draws a filled triangle and is as wide as its text, so a column of drop-downs has ragged edges (Project Settings); its check box is a grey square with a thin tick; its buttons in the dialogs are all alike, so the dialog has no primary action. The Inspector had already drawn a check box of its own and given the combo box a caret icon, but only in its own files; Project Settings and the viewport's menus used egui's.

## Options

1. **Restyle egui's widgets.** egui's combo box takes an icon callback and a width, and its check box takes the style's colours. The look of the list (the tick of the current item, the rows of 24 points), the outline of the box when it is open and the primary button cannot be reached from the style: each place would still have to set them, and a place that forgets looks like egui.
2. **The theme draws its own widgets** from the tokens: `theme::drop_down` with `theme::drop_down_item` and `theme::choose`, `theme::check_box` and `theme::check_box_text`, `theme::button` with a kind (primary or secondary), and the frame and title of a dialog. Each widget is a response that egui lays out, focuses and reports to assistive technology like its own: a drop-down is a combo box with its value, a check box is a check box that is ticked or not (or neither, when mixed).
3. **A crate of widgets.** None of the egui widget crates draws from a table of tokens; each would add a dependency for three widgets.

## Decision

Option 2. The widgets are in `crates/vibe-editor/src/shell/theme/`, next to the tokens they are drawn from, and are public, so that tests draw them. A test of the theme (`crates/vibe-editor/tests/theme_widgets.rs`) refuses egui's combo box and check box in every source file of the shell outside the theme, as it refuses raw colours.

## Consequences

- One look for every choice, tick and dialog button of the editor; a later theme of higher contrast changes the tokens, not the panes.
- A drop-down's list is a popup of egui's menus, so that it closes on a click outside or on Escape, and can be reached with the keyboard.
- The primary button keeps its fill under the pointer and shows an outline of the accent, since a lighter blue would take its text under 4.5:1; the colour while pressed is mixed from two tokens, and its contrast with the text is checked by the test of the theme. The project browser of #792 draws its primary button the same way; when both are merged, one of the two functions stays.
- New widgets of egui used in the shell (a radio button, a slider) are not refused by the test until the theme has one of its own.
