# REQ-EDITOR-101: The top bar has the play controls, which show the play state

| Field | Value |
|---|---|
| ID | REQ-EDITOR-101 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #664; `docs/editor/design.md`, "Top bar and play controls"; replaces REQ-EDITOR-029 |
| Crates | `vibe-editor` |

## Requirement

The top bar SHALL offer Play, Pause and Stop as one group of icon buttons, each enabled only when it can act, and SHALL show by their fill whether the scene is being edited, played or paused.

## Rationale

REQ-EDITOR-029 put Play, Pause and Stop in the Viewport's toolbar as words, with a word beside them for the state. The design moves them to the top bar (REQ-EDITOR-100) as icons that show the state themselves, as the editors of shipped engines do: a filled Play says that a game runs, without a word that has to be read.

## Acceptance criteria

1. The group is three buttons of 30 by 24 points in a rounded group of `bg.raised`: Play, Pause and Stop, each the fill icon of 18 points of its meaning, with the accessible name "Play", "Pause" or "Stop".
2. While editing, Play is enabled when a scene is open and no program of the game runs, and its icon is `state.success`; Pause and Stop are disabled, their icons `text.disabled`.
3. In play mode Play is filled with `state.play`, its icon in `text.on-kind`, is disabled and is reported as on, so that it cannot be pressed twice; Pause and Stop are enabled, apart from Pause while a program of the game runs, which the editor cannot pause.
4. A click on Pause pauses; while paused Pause is filled with `state.play` and reported as on, and a click on it resumes. A click on Stop leaves play mode. Outside play mode Stop is enabled while a program of the game runs, and ends it.
5. While the game is built and started (REQ-EDITOR-086), Play shows a spinner in place of its icon and a bar of the progress under it.
6. The tooltip of each button gives its name and shortcut: "Play (F5)", "Pause (F6)" ("Resume (F6)" while paused) and "Stop (Shift+F5)"; a disabled button adds a line that says why it cannot act. With an open scene and no project, or a project that names no program, Play's tooltip and accessible description say instead why no game will run and how to set one up, after how to Stop in play mode ([REQ-EDITOR-277](REQ-EDITOR-277.md), criterion 1).
7. A button enabled shows `bg.hover` under the pointer and `bg.active` while pressed; a button that has the keyboard focus shows a ring of `accent`.

## Verification

`req_editor_101_*` in `crates/vibe-editor/tests/top_bar.rs` checks criteria 1 to 4 and 6 through the shell, and that the buttons have left the Viewport's toolbar; `req_editor_277_play_guidance_*` in `crates/vibe-editor/tests/play_guidance.rs` checks Play's tooltip and accessible description without a game. Criterion 5 is checked by `req_editor_086_play_shows_that_the_game_starts_and_then_runs` in `crates/vibe-editor/tests/play_game/progress.rs`. The look of criteria 1, 3 and 7 is in the snapshot `top_bar_play_mode` and is judged by eye with screenshots of the real editor.

## Notes

Step (F7 in the design) is left out: the game runs in a program of its own (ADR-0033), which the editor cannot pause, so the editor has no frame to advance. When the editor can run the scene itself, Step is added to this group and this requirement changes. Restart Scene follows Stop in the group, as a fourth button (REQ-EDITOR-268). The keys are F5, F6 and Shift+F5 (REQ-EDITOR-050). In play mode the viewport changes no entity (REQ-EDITOR-025, REQ-EDITOR-030) and the scene tabs are disabled (REQ-EDITOR-036).
