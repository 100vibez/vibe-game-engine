# REQ-EDITOR-277: Play explains why no game will run

| Field | Value |
|---|---|
| ID | REQ-EDITOR-277 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #1093, editor trial #1091; accepted by the maintainer on 20 December 2026 at Medium priority |
| Crates | `vibe-editor` |

## Requirement

When a scene is open and either there is no project or its project has no `[game]` section, the editor SHALL explain at Play why no game will run and how to set one up, and keep the reason visible in the Viewport throughout play mode.

## Rationale

With no project or no `[game]` section, Play enters the editor’s play mode and locks the scene without starting a game. In `crates/vibe-editor/src/session/game_start.rs`, the Console warning says the project names no program even when no project is open. The Viewport tab says “Playing” and the disabled Play tooltip says “The game runs” (`shell/play_frame.rs` and `shell/top_bar/play.rs`). Both new templates supply a program. Older projects can still lack one.

Save Project writes the editor’s copy of the descriptor (`session/save.rs`) and can overwrite external changes already on disk. The close prompt saves individual scenes (`shell/dialogs/mod.rs`). The guidance therefore directs users to close the editor and save scenes when asked before following [Connect the game](../../getting-started/first-project.md#connect-the-game).

## Acceptance criteria

The table gives the literal text. The backticks used to format code are not displayed.

| Situation | Explanation at Play | Viewport tab |
|---|---|---|
| No project open | No game will run. Open or create a project with a game program. | No project open |
| Project without `[game]` | The project names no program. No game will run. Close the editor and save your scenes when asked. In a text editor, add `[game]` with a package or program to the `.vproject` file. Reopen the project. See “Connect the game” in “Your first project”. | No game program |

1. With an open scene the Play tooltip starts with `Play (F5)`. While editing, the explanation is the second line. In play mode the second line is `Stop (Shift+F5) to edit the scene.` and the explanation is the third line. Join lines with one newline and no blank lines. Use the same shortcut spelling as the Stop tooltip throughout, including `⇧F5` when the Mac displays symbols. The accessible name stays `Play`. The accessible description is the text after the first newline, including when disabled.
2. On Play or F5, the Viewport frame shows the corresponding tab text without hovering or opening the Console. The accessible label matches the visible text. Pause (F6) changes the tab to `Paused · No project open` or `Paused · No game program` respectively. Resume restores the original tab text. In these states the tab never says `Playing` and Play shows no startup spinner or claim that a game runs.
3. On entering play mode the Console warns that no game is running, gives the applicable reason and lists the same steps in order, starting with Stop and its shortcut. A later Console message does not remove the Viewport tab text.
4. In both cases Play still enters play mode and starts no process. The scene stays locked through Pause and Resume. Stop or Shift+F5 removes the frame, restores the scene, selection, camera, unsaved state and undo history, and re-enables editing. Play stays on and disabled until Stop. Build remains unavailable in the top bar and File menu before, during and after Play.
5. With a configured program, neither explanation appears. Startup still says “Starting the game”, followed on success by “Playing · Edits reach the game” in the Viewport or “Playing in the game's window” in a separate window. An invalid `[game]` section, a program that cannot start or a failed build reports the error and leaves or returns the editor to editing, without showing either missing-program message in the Viewport tab. While editing with no scene open, Play stays disabled and asks for a scene instead of offering setup guidance.

## Verification

- `req_editor_277_play_guidance_*` in `crates/vibe-editor/tests/play_guidance.rs` checks criteria 1–4 with a scene outside a project and an existing project without `[game]`. They use the buttons and the shortcuts, both Play destinations and the shortcut spelling of macOS and of other systems. They compare the tooltip lines, the accessible name and description of Play, the Viewport tab label before and after another notice, while paused and resumed, the Console warning and both Build controls before, during and after play mode. They check that the scene stays locked through Pause and Resume and that Stop restores the scene, selection, camera, unsaved state and undo history, and the no-scene case of criterion 5.
- `req_editor_277_reconnect_same_project` in `crates/vibe-editor/tests/play_game/no_game.rs` checks the warning, absence of a game process, refusal of edits and restoration after Stop. With an unsaved scene edit and an external change to the project name on disk, it closes the editor and saves the scene when asked, and checks that the name on disk survives. It adds a valid `[game]` section for the test program to the same `.vproject` file, reopens the project in a fresh session and checks that the saved scene survives, the guidance clears, Build is enabled when idle and Play receives a frame from the test program. After Stop and Save Project the program remains configured on disk.
- `req_editor_277_configured_play` and `req_editor_277_configured_play_reports_errors_without_guidance` in the same file check criterion 5 with the lightweight test programs of `play_game/viewport.rs` and `play_game/progress.rs`, after the first frame or the window notification. They also cover an empty `[game]` section, a section naming both a package and a program, a missing executable and a failed compile, with the Console error and no guidance.

Separately, the ignored GPU check `req_editor_275_first_and_repeat_play` in `crates/vibe-editor/tests/new_project_game.rs` compiles real games for both connected templates ([REQ-EDITOR-275](REQ-EDITOR-275.md)) and checks their frames. The running labels and the absence of setup messages on Empty and Sun and Sky are inspected separately in the editor. A blank frame is expected for Empty.

The intended change to the snapshot `top_bar_play_mode` and screenshots of both missing cases, paused and resumed, at 1280 × 720 points are judged by eye: the entire reason is legible in the tab strip, clear of the pane title and picture, and the controls keep their names and positions.

## Notes

[REQ-EDITOR-102](REQ-EDITOR-102.md) states the tab labels of play mode without a program, and [REQ-EDITOR-101, criterion 6](REQ-EDITOR-101.md) the Play tooltip and accessible description. The Play fill continues to indicate play mode.

[Play without a program](REQ-EDITOR-078.md), [scene locking](REQ-EDITOR-045.md), [Build](REQ-EDITOR-082.md) and [its top bar button](REQ-EDITOR-103.md) retain their rules. The input indicator over a running game is separate (#1096).
