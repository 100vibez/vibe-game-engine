# REQ-EDITOR-090: The editor's colours and sizes come from one table of theme tokens that meets its contrast targets

| Field | Value |
|---|---|
| ID | REQ-EDITOR-090 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #663; tracker #661; `docs/editor/design.md`, "Design language" |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL take every colour of its interface from one table of theme tokens with the values of the design page, and text and meaningful marks SHALL meet the page's contrast targets on the surfaces they are drawn on.

## Rationale

Before issue #663 the editor drew with egui's default dark style and a few colours typed where they were used (the kinds of the Assets pane, the play state, the viewport's markers). A first look said "prototype" (tracker #661). One table makes the look consistent, lets a later theme of higher contrast or a light theme be a second table, and makes contrast something a test can check.

## Acceptance criteria

1. The tokens of colour (surfaces, lines, text, accent, selection, axes, states, kinds), spacing, sizes, corners and shadow are constants of one module, `crate::shell::theme::tokens`, with the values of the design page.
2. No file of the interface outside the theme module, `crate::shell::theme`, makes a colour from literal numbers (`Color32::from_rgb(…)`, `from_gray(…)`, `from_black_alpha(…)` and the like); colours made from data, such as the colour of a material, are not literals.
3. Contrast, as WCAG 2.2 defines it (WCAG 1.4.3 and 1.4.11): primary text at least 4.5:1 on the panel, the stripe, the input field, the raised surface, the hover fill, the selection, the selection without focus, the base and the accent fill; secondary text at least 4.5:1 on the same surfaces except the input field and the accent fill; the accent, the axis colours, the colours of state and the colours of kinds at least 3:1 on the panel, and the text on a colour of a kind at least 4.5:1 on it; the outline of fields and buttons at least 3:1 on the panel and on the raised surface; the box of a check box and disabled text at least 3:1 on the panel; disabled text at least 3:1 on the base.
4. The ratios that the design page states for its tokens are within 0.1 of the ratios computed from the tokens.

## Verification

`req_editor_090_*` in `crates/vibe-editor/tests/theme.rs`: two tests compute every pair of criterion 3, one compares the page's ratios (criterion 4); one reads every source file under `crates/vibe-editor/src/shell/` outside `theme/` and fails on a colour made from literal numbers (criterion 2). Criterion 1 is checked by inspection of `crates/vibe-editor/src/shell/theme/tokens.rs` against the page.

## Notes

The values of `line.strong`, `text.secondary`, `selection` and `accent.fill` were changed from the first version of the design page so that they meet the page's own targets; the page was changed with them. The tokens `bg.stripe`, `scrim`, `text.on-kind`, `kind.texture`, `kind.scene` and `kind.other` were added to the page.

The type, the icons and how the widgets use the tokens are REQ-EDITOR-091 to REQ-EDITOR-094.
