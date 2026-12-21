# REQ-EDITOR-294: A truncated folder in Assets reveals its full name

| Field | Value |
|---|---|
| ID | REQ-EDITOR-294 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1033, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1033#issuecomment-7897071343) |
| Crates | `vibe-editor` |

## Requirement

The Assets folder tree SHALL let the author read the whole name of a truncated folder by pointer or keyboard without resizing the tree.

## Rationale

The tree starts at 200 points and can already be resized. Its indentation leaves less space at each level. Two long names can look identical even though each row already exposes its full accessible name.

## Acceptance criteria

1. Preserve the row height, indentation, caret, icon, selection and ellipsis of REQ-EDITOR-134 criterion 1. Whenever the label cannot fit, hovering the row or focusing it with the keyboard reveals the entire folder name, including the suffix. This also applies when no label characters fit. The row's accessible name remains the unabridged folder name.
2. The revealed text stays inside the window and wraps even an unbroken name. If taller than the available space, all of it can be reached by scrolling with either pointer or keyboard. Moving to a different row updates the disclosure. Escape dismisses it without changing focus. It stays dismissed until a new hover or focus entry.
3. Tab reaches the tree. Every displayed truncated row is reachable by keyboard and on focus shows the same full name as hover, with visible focus. Disclosure or dismissal itself never selects a folder, changes expansion or clears search. The author can leave with Tab. Existing row activation and selection remain independent of disclosure.

## Verification

The `req_editor_294_*` tests in `crates/vibe-editor/tests/assets/views.rs` cover hover, Tab, dismissal, search and row actions. Tests in `crates/vibe-editor/src/shell/assets/tree/tests.rs` check wrapping, scrolling, a fitting name and leaving the tree.

Full verification checklist (including follow-up checks):

- For 1–2 place sibling folders with a long common prefix and different final characters at several depths. At 120, 200 and 400 points and 1× and 2× scale check the full accessible names, the displayed suffix on hover and on focus, a fitting name, Unicode and an unbroken name. Force a zero-width label and place a row at the window edge. Inspect text bounds and the last character after scrolling in a short window.
- For 3 reach a truncated row by Tab without a pointer. Check visible focus, Escape and Tab exit, plus the existing pointer gestures. Compare current folder, expansion, search text and selection before and after disclosure alone. Check that typing in search never triggers a tree command.

## Notes

This change adds full-name disclosure on hover and keyboard focus to the folder-tree line in `docs/editor/design.md`, Assets, alongside the full-width Hierarchy-style rows. This extends REQ-EDITOR-134. REQ-EDITOR-118 governs the Hierarchy, where Up and Down select and Right and Left expand or collapse branches or move selection. This change assigns no new arrow-key behavior to Assets. Disclosure must not consume those navigation keys. Keep the existing width range and default. Grid and List file labels retain their own rules under REQ-EDITOR-131 and REQ-EDITOR-132.
