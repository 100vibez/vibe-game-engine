# REQ-EDITOR-262: Stop keeps the changes made during Play in the Viewport, and one step takes them back

| Field | Value |
|---|---|
| ID | REQ-EDITOR-262 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #920; ADR-0115, step 1, question 1; ADR-0120 |
| Crates | `vibe-editor` |

## Requirement

After a Play that showed the game in the Viewport, Stop SHALL keep the changes of the scene made during Play, with their undo steps after those of before Play, and Edit > Undo Changes Made During Play SHALL take them all back as one undo step; with the preference "Keep Edits Made During Play" (`play.keep_edits`) off, Stop SHALL put back the scene, its undo history, its selection and its unsaved state of before Play.

## Rationale

A tuning that vanishes at Stop is work lost; the maintainer accepted that the edits stay (ADR-0115, question 1). The user who wants them gone has one step, and the preference for the behaviour of before.

## Acceptance criteria

1. Stop keeps the scene as it is, and says in the Console that Edit > Undo Changes Made During Play takes the changes back.
2. Undo Changes Made During Play puts the scene of before Play in place as one step; Undo takes that step back; further Undo goes through the steps of the Play and then those of before Play.
3. The item is enabled only after such a Stop, on that scene, until the scene changes again; it is disabled during Play.
4. With `play.keep_edits` off, Stop puts the scene back, with the undo history of before Play and its unsaved state, and the item stays disabled.
5. The preference is on by default, is read as on from preferences that do not have it, and is an item of the Settings menu of the top bar, beside "Play in a Window", saved when it is chosen.

## Verification

`req_editor_262_*` in `crates/vibe-editor/tests/play_game/live_edits.rs`, `req_editor_262_settings_turns_keep_edits_made_during_play_off` in `crates/vibe-editor/tests/top_bar.rs`, and `req_editor_262_stop_keeps_the_edits_by_default` in `crates/vibe-editor/src/preferences/play.rs`.
