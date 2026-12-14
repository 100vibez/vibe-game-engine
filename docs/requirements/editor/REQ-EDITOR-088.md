# REQ-EDITOR-088: The editor's colours and sizes come from one table of theme tokens that meets its contrast targets

| Field | Value |
|---|---|
| ID | REQ-EDITOR-088 |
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
3. Contrast, as WCAG 2.2 defines it (WCAG 1.4.3 and 1.4.11): primary text at least 4.5:1 on the panel, the input field, the raised surface, the hover fill, the selection and the selection without focus; secondary text at least 4.5:1 on the panel, the raised surface and the base; the accent, the axis colours and the colours of state at least 3:1 on the panel; text on the accent fill at least 4.5:1; disabled text at least 3:1 on the panel and the base.
4. The ratios that the design page states for its tokens are within 0.1 of the ratios computed from the tokens.

## Verification

`req_editor_088_*` in `crates/vibe-editor/tests/theme.rs`: one test computes every pair of criterion 3 and compares the page's ratios (criterion 4); one reads every source file under `crates/vibe-editor/src/shell/` outside `theme/` and fails on a colour made from literal numbers (criterion 2). Criterion 1 is checked by inspection of `crates/vibe-editor/src/shell/theme/tokens.rs` against the page.

## Notes

The design page asks for 3:1 on the borders of fields as well. Its own outline token, `line.strong`, is 1.56:1 on the panel, so fields are told apart by their inset fill and the focus ring rather than by the border; the page has to change one or the other.

The type, the icons and how the widgets use the tokens are REQ-EDITOR-089 to REQ-EDITOR-092.
