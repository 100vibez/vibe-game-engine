# REQ-EDITOR-091: Every widget of the editor shows its state in the colours of the theme

| Field | Value |
|---|---|
| ID | REQ-EDITOR-091 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #663; `docs/editor/design.md`, "Interaction rules" and principle 5 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL give egui's widgets the theme, so that a button, field, check box, drop-down, menu, scroll bar or selectable row shows each of its states (resting, under the pointer, pressed or focused, selected, disabled) in the colours of the theme without code in the panes.

## Rationale

Principle 5 of the design page: every state is visible. egui draws its widgets from one style; giving that style the theme reaches every pane at once, including the ones that later steps of tracker #661 redesign.

## Acceptance criteria

1. Panels and the gaps between panes are `bg.base`; menus and dialogs are `bg.raised` with an outline of `line.strong`, corners of 6 and 8 points and the theme's shadow; fields are `bg.input`.
2. A button or field at rest has an outline of `line.strong` (a button on `bg.raised`, a field on `bg.input`); under the pointer a button is `bg.hover` and the outline `text.disabled`; pressed or focused it is `bg.active` with a 2 point ring of `accent`; all with corners of 4 points and text of `text.primary`. The box of a check box is `text.disabled`, so that it stands out of the pane at 3:1.
3. Selected rows and selected text are filled with `selection`, their text in `text.primary`; links are `accent`.
4. Disabled widgets fade toward the panel, to about the contrast of `text.disabled`; weak text is `text.secondary`.
5. Fields and buttons are 22 points high, rows 24 apart; scroll bars float over the content; tooltips wait 500 ms.

## Verification

`req_editor_091_*` in `crates/vibe-editor/tests/theme.rs` installs the theme and checks the style of each state against the tokens. The snapshots of the panes (`tests/snapshots/*.png`) show the result and are judged by eye with screenshots of the real editor.
