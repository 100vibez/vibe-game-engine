# REQ-EDITOR-091: The editor's text is Inter in three weights on one type scale

| Field | Value |
|---|---|
| ID | REQ-EDITOR-091 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #663; `docs/editor/design.md`, "Type"; ADR-0037 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL draw its text in the bundled Inter 4.1 Regular, Medium and SemiBold, each a font family of its own, and in JetBrains Mono NL for monospace text, at the sizes of the design page's type scale.

## Rationale

egui chooses no weight by itself: a weight is a font family of its own. Headers of sections and titles need a heavier weight than Regular for the panes to have a visual hierarchy, which the editor lacked (tracker #661).

## Acceptance criteria

1. The proportional family starts with Inter Regular; the families `medium` and `semibold` start with Inter Medium and Inter SemiBold; the monospace family starts with JetBrains Mono NL. egui's bundled fonts follow as a fallback in each of them, for characters these fonts do not have.
2. Body and button text are 12.5 points, small text 11, headings 14 in SemiBold, monospace 12, and the style `Section` is SemiBold at 12.5.
3. The font files are those of the Inter 4.1 release, unmodified, with the SIL Open Font License 1.1 and a row each in `crates/vibe-editor/assets/fonts/README.md`.

## Verification

`req_editor_091_*` in `crates/vibe-editor/tests/theme.rs` installs the theme into a context and checks the families and the text styles; it lays out a word in each weight and checks that the three widths differ, so that each family draws its own weight. Criterion 3 is checked by inspection: the README gives the source and the SHA-256 of each file.
