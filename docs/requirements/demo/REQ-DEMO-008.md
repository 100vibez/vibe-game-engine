# REQ-DEMO-008: The demo remembers separate levels for sounds and music

| Field | Value |
|---|---|
| ID | REQ-DEMO-008 |
| Area | Demo |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #910, demo roadmap M3 |
| Crates | `vibe-demo`, `vibe-editor` |

## Requirement

The demo SHALL remember the player's pause menu choices for Sounds and Music independently in the project's `Config/` folder.

## Rationale

A player who turns down a loud gate may still want to hear the title music. Music plays in the main menu, so the choice made during play needs to survive the return to that menu and the next launch.

## Acceptance criteria

1. The pause menu offers Sounds and Music, each with a minus and a plus button and a displayed value from 0% (mute) to 100% (full). Each activation changes the level by ten percentage points, clamped at the ends. Keep Resume as initial focus. Include all four buttons in the wrapping navigation of REQ-DEMO-004. Use Up, Down, Tab or Shift+Tab then Enter or Space, or a left press and release on the same button. A held key or press gives no repeat. Releasing elsewhere cancels. Changing one leaves the other unchanged and keeps gameplay paused.
2. Sounds controls Effects, including menu feedback and ambience. Music controls only Music. Scale group amplitude linearly. Apply changes by the next frame to current and future playback (REQ-AUDIO-002), allowing the mixer to smooth the gain. At zero the group falls silent. Raising it restores a running loop without restarting it.
3. Each accepted adjustment replaces the normal button selection sound with one non-spatial cue in Effects at the new Sounds level. An unchanged value gives neither cue nor save. Muting Sounds, changing Music with Sounds muted and trying to move past a limit give no audible adjustment. Raising Sounds from zero gives audible feedback. Focus changes follow REQ-DEMO-006.
4. Save each changed value immediately without resetting the other. In a writable project use a separate user settings file under its `Config/`, ignored by version control. Preserve the choices through pause, restart, level changes, a return to the title and relaunch of the same project. Load them before the first sound. Different projects and a standalone copy have independent settings in their own configuration folders. No tracked file or unrelated user edit changes.
5. Without saved settings start both at 100%. For an unreadable or malformed file use defaults and report the problem. A missing, nonnumeric or out-of-range individual choice defaults only that choice. On write failure report it and keep the change in memory without damaging the last saved values. A later successful save includes both current choices.
6. **Blocked until REQ-EDITOR-082 criterion 4 and ADR-0034 are amended and accepted.** A fresh standalone Build copies shared configuration including bindings and rendering choices but omits personal sound settings, even from a project with saved levels. It starts at the defaults. Changes persist across launches of that writable build only. Rebuilding replaces the build and resets its levels to defaults. A stopped or failed rebuild leaves no build (REQ-EDITOR-082 criterion 1). Building never changes the source project's choices or an earlier distribution kept outside the build folder.

## Verification

Plan `req_demo_008_*` tests in `demo/game/tests` using disposable projects.

- Before #909 integration, change each setting separately with offline steady test clips. For 2–3 compare the next update against an unchanged control. After 50 ms of smoothing compare isolated amplitudes at full, half, mute and back, including a later start. Check the unaffected group and count feedback starts and audible samples separately from the loops.
- For 4–5 use two projects and a writable standalone copy. After changing just Sounds, relaunch from disk. Then change just Music and repeat. Check unequal values and the first samples after each launch. Test missing and damaged files, one invalid value, a forced write failure, a relaunch after failure and a successful retry in the same run in separate cases. Compare previous file bytes on failure.
- In a disposable checkout try both a clean and an already modified project. Check that git ignores the user file. Compare status, staged and unstaged diffs and unrelated file bytes before and after. Keep an existing bindings edit and unrelated untracked file intact.
- For 6, run the actual editor Build on a disposable demo with different saved levels and nondefault shared settings. Inspect the output before launch for absence of the personal file and equality of shared files. Launch, check defaults, change levels, relaunch and check the source separately. Keep a copy outside the project. Rebuild over the changed build, verify defaults and independence of both copies and source. Exercise failure and Stop in the editor build tests.
- With #909 drive both controls separately by keys and pointer. Check all eleven levels, wraparound, held input, cancelled releases, limits, focus, cue counts and writes, frozen player and physics, transitions in 4, mute and unmute during ambience and the first music back on the title. Include both controls in the human pass of REQ-DEMO-007.

## Notes

**Build dependency for G2.** ADR-0034 and Verified REQ-EDITOR-082 criterion 4 currently copy the configuration folder. At `7e714a48`, `crates/vibe-editor/src/project_build/files.rs` copies it wholesale, including files ignored by git. Before implementing criterion 6, amend REQ-EDITOR-082 criterion 4 and its build tests to exclude personal settings while preserving shared configuration. Revisit Verified at acceptance. Amend ADR-0034 at G3, including how to identify personal files and the storage format. This proposal changes neither contract yet.

Resetting on rebuild avoids shipping one player's preferences to another. Persistence belongs to each installed copy, not to the location of replaceable build output. Coordinate the extra pause buttons and input tests with #909.
