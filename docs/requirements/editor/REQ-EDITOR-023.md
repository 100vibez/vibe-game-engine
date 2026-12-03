# REQ-EDITOR-023: Clear empties the Console

| Field | Value |
|---|---|
| ID | REQ-EDITOR-023 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #71; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Clear button of the Console pane SHALL remove every kept line and SHALL leave the level filters and the search text as they are.

## Rationale

After a series of operations the user clears the Console to see only what the next one reports. The old Console has the same button; it can be clicked when there is nothing to clear.

## Acceptance criteria

1. After Clear the pane says "No messages" and each level button shows 0.
2. Clear keeps which levels are switched on and the text of the search field.
3. A message produced after Clear is listed as usual.
4. Clear is disabled while no line is kept.

## Verification

Tests in `crates/vibe-editor/tests/console.rs`, named `req_editor_023_*`: a test of the console's store with no interface, and a test with `egui_kittest` that clicks Clear.

## Notes

Clear acts on the Console only. The same messages written to the terminal by the `log` crate are not affected.
