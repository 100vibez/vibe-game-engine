# ADR-0042: Play and Build show their progress from Cargo's own count, and a game says when it shows a picture

| Field | Value |
|---|---|
| Status | Accepted. Decision 3, where the editor shows the progress and the end, is replaced by [ADR-0070](ADR-0070-tasks-in-the-status-bar-and-toasts.md): the status bar and toasts |
| Date | 2026-12-14 |
| Serves | REQ-EDITOR-084 to REQ-EDITOR-087. Issue #659 |

## Context

Play (ADR-0033) and Build (ADR-0034) run Cargo, which can take minutes for the demo: a build from nothing compiles 392 units. Checked on `develop` at 3ddff232:

- The editor shows nothing of it but lines in the Console, after `game: `, and only while the Console is the front tab of its group. The Play button is disabled while the program runs; the state beside it says "Playing" from the moment Play is pressed, while Cargo still compiles.
- The output of a program is read line by line, split at `\n` (`crates/vibe-editor/src/game_process.rs`).
- Cargo draws its progress bar only on a terminal. Into a pipe it writes its status lines (`Compiling vibe-core v0.1.0`) and nothing that says how many units there are.
- Nothing tells the editor that the game has opened its window. The game's log says `RenderGraph-based renderer initialized` before the first picture, a line of the log that is not meant to be read by a program.

The maintainer pressed Play and thought that nothing happened.

## Options considered

### 1. Where the number of units comes from

A progress bar needs the units that are done and the units that are planned. Cargo writes a `compiler-artifact` message for each unit that it compiled or found fresh (`--message-format=json`), so the units done can be counted. The units planned are the question:

1. **Cargo's own progress line**, written into the pipe by the settings `term.progress.when = "always"` and `term.progress.width` (stable; given as `CARGO_TERM_PROGRESS_WHEN` and `CARGO_TERM_PROGRESS_WIDTH`). The line is `Building [====>   ] 388/392: vibe-engine, vibe-scene`: the units done, the units of the build as Cargo's scheduler planned them, and the units that compile at this moment. Cargo writes it over in place, with a carriage return, at most ten times a second and only when it changes. Checked with Cargo 1.100: a build of the demo from nothing gives `392` from the start, and 392 is the count of its units (353 `compiler-artifact` messages and 39 runs of build scripts, which have no such message). Without the width Cargo refuses to start (`"always" progress requires a width key`).
2. **The unit graph**, `cargo build --unit-graph`. It is exact, but needs `-Z unstable-options`, so a nightly toolchain.
3. **An estimate from `cargo metadata`**: the packages that the game depends on, for the platform of the build, one unit per package and two more per build script. For the demo it gives 432 against 392: the metadata does not know which optional features are on, nor which packages are built twice, for the host and the target. It costs a second run of Cargo, which can wait for the lock of the first.
4. **The count of the last build**, kept in `.vibe/`. Exact when nothing in the dependencies changed, and nothing for the first build, which is the long one.
5. **No total**: a bar that moves without an end, and a count of what is done.

### 2. How the editor knows that the game shows its window

1. **A line that the game writes when it is asked**: the editor sets `VIBE_REPORT_SHOWN`, and the engine writes a fixed line on the standard output once its renderer has presented a picture. The game's output is read anyway; a variable keeps the line out of games that are not started by the editor, as `VIBE_START_SCENE` and `VIBE_WRITE_COMPONENT_TYPES` do (ADR-0028, ADR-0033).
2. **A file** that the game creates, whose path the variable names. The editor would have to look for it every frame and remove it afterwards.
3. **A line of the log** that is there today. The log is for people; its words can change.
4. **The windows of the system**, asked by the id of the process. Needs a library per system, and a window can exist long before it shows a picture.
5. **A time**: the game counts as running after it has run for some seconds. It says something that the editor does not know.

### 3. Where the editor shows it

1. **A card at the bottom right of the Viewport**, over the picture, that does not block the editor, with a line in the status bar and the Play button that says that the game starts. The user pressed Play in the Viewport's toolbar and looks there.
2. **A window in the middle** that blocks the editor until the build is done, as an installer does. A build of minutes would keep the user from the scene.
3. **The status bar only.** It is at the edge of the screen; a failure would go unseen.

### 4. Where the first error comes from

1. **The error output as it is**: the first line that starts with `error[` or `error:`, with the `-->` line under it, as Cargo and the compiler write them; or the `panicked at` line of a game and the message under it. It needs no change of the commands, and works for the program of a build and for a game that crashes.
2. **Cargo's JSON messages** (`compiler-message`), with `--message-format=json` and without `-render-diagnostics`. Exact for the compiler, but the errors of Cargo itself and of a game are not messages, and the Console would have to render the compiler's messages itself.

## Decision

Option 1 for each.

- **Cargo's count.** The editor runs every Cargo of Play and Build with `CARGO_TERM_PROGRESS_WHEN=always` and `CARGO_TERM_PROGRESS_WIDTH=400`, wide enough for the names of the units that compile. The bar is the units done of the units planned, from Cargo's progress line; until Cargo has written one, the bar moves without an end and says that it waits for Cargo's count. No number is made up. A built program, which Cargo does not build, has no count.
- **The output is split at `\r` too.** A line of output that ends with a carriage return alone, which a terminal writes over, is read and not shown in the Console; the text of a line whose end has not arrived is read too, so that the progress line is seen when it is written. The Console shows what a terminal keeps.
- **`VIBE_REPORT_SHOWN`.** `vibe_engine::REPORT_SHOWN` names the variable and `vibe_engine::SHOWN_LINE` the line, `vibe: the window of the game shows its first picture`. When the variable is set and not empty, a system of the phase `Draw` writes the line once, on a line of its own, after the renderer's count of frames has moved past the first picture. The editor sets it for the run of Play that plays the scene and for Run Build, and takes it away from the other runs. The line is not shown in the Console; the Console says "The game runs in its own window".
- **Tasks.** Play, Build, Run Build and Write Component Types are tasks of the session (`EditorSession::task_progress`, `task_end`). A task goes through stages: preparing the folder of a build, compiling, writing the component types, starting the game, copying the program, writing the packs, writing the project file. It ends when the game shows its picture, when the work is done, when it fails, or when it is cancelled. Cancel is Stop: it ends the process group of the program (ADR-0033) and removes what a build made (ADR-0034).
- **The card.** At the bottom right of the Viewport, or of the area of the panes when the Viewport is too small for it: a spinner, the stage, the time since the task started, what Cargo compiles, the bar, the units and their share, and Cancel. It can be hidden; the status bar keeps a line with the stage, the units and a small bar, and a click on it shows the card again. When the task ended well or was cancelled, the card says so for six seconds and fades. When it failed, the card says that the task failed, with the first error and where it is, and stays until it is closed; "Show in Console" brings the Console to the front, scrolled to the line of the error, which it marks.
- **The Play button** says "Starting…" with a spinner and does nothing when it is pressed, from Play until the game shows its picture or the task ends; the state beside it says "Starting", then "Playing".

The public names are for the maintainer to choose: `REPORT_SHOWN` and `SHOWN_LINE` in the engine; in the editor `Task`, `Stage`, `Units`, `Progress`, `Outcome`, `TaskEnd`, `EditorSession::task_progress`, `task_end`, `dismiss_task_end`, `cancel_task`, `game_starting`, the module `cargo_output`, `LineEnd` and `GameLine::end`, and `ConsoleLog::reveal`.

## Consequences

- The bar is in units, not in time: a unit that takes a minute, such as the renderer or the final link, holds the bar while the time goes on. The time beside the bar shows that the editor has not stopped.
- A build that has nothing to compile ends before Cargo draws its line (it waits half a second first), so it has no count; its bar moves without an end for that moment.
- A game that is not made with `Game`, or that does not draw, never writes the line: Play waits with "Starting the game" until the game ends or is stopped. The game's own lines still go to the Console.
- A program started by the game inherits `VIBE_REPORT_SHOWN`, as it does the other variables of ADR-0033.
- Cargo's settings reached the game too, in the environment of `cargo run`; since ADR-0033 was amended (issue #809), Play builds with `cargo build` and starts the program itself, so they reach only Cargo.
- The first error is found by its words, as the levels of the Console are (ADR-0033); an error that a program writes in other words is not found, and the card then gives the reason of the failure without it.
