# ADR-0070: Long work shows in the status bar, and how work ended shows in toasts

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#752) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-EDITOR-150 to REQ-EDITOR-156. Issue #669; `docs/editor/design.md`, "Notifications and progress" |
| Changes | ADR-0042, decision 3 ("where the editor shows it") |

## Context

Checked on `develop` at 3c876e2e:

- Play, Build, Run Build and Write Component Types are the only long work that the editor reports (ADR-0042). The session holds one task (`EditorSession::task_progress`) and the end of the last one (`task_end`).
- A card at the bottom right of the Viewport shows the task while it runs: a spinner, the stage, the time, what Cargo compiles, a bar, the units and Cancel; after the end it says how the task ended, for six seconds, or until it is closed for a failure. It can be hidden; the status bar keeps a line with the stage, the units and a small bar.
- Nothing else that ends tells the user in one place: every other message is a line of the Console, often behind the Assets tab. The pictures of the assets are made in the background with nothing that says so.
- The status bar is egui's default panel: the selection, the number of entities and the camera at the left, in body text.

The design page asks for one place for all long work, in the status bar, with a list of all tasks; toasts at the bottom right for how work ended, which close by themselves when it went well and stay when it did not; and a bell that lists the toasts of the session.

## Options considered

### 1. Where long work shows while it runs

1. **The status bar**, with every part of the card that matters in one line: a spinner, the stage, the units done of the planned, a bar of 140 points, the time and Cancel. With several tasks the first and their number; a click lists them all, with what Cargo compiles. The Play button and the frame of play mode still say that the game is starting (REQ-EDITOR-086, REQ-EDITOR-102), and the Build button shows its bar (REQ-EDITOR-103), so the work is seen where it was started.
2. **The card of ADR-0042 for Play and Build, the status bar for the rest.** Two ways for one kind of thing; the card covers the Viewport for the minutes of a build, and two tasks at once would need two cards.
3. **A card per task in the stack of toasts.** A toast that does not end stays over the panes for the whole build and pushes the toasts of what ended upwards.

### 2. Where the toasts and the list of tasks live

1. **In the session**: `EditorSession::tasks` lists the task of the game and work in the background that any part of the editor reports (`start_background_task`, `update_background_task`, `end_background_task`, `task_runs`, `cancel`); `post_toast` posts a toast, and the session keeps the toasts of the session for the bell. Tests and a launcher drive them without a window, as they drive the rest of the session.
2. **In the shell.** The toasts would be drawing state, but what posts them (the end of a task, an import) is in the session, which knows nothing of the shell.

### 3. Which toasts go to the Console

1. **Warnings and errors, as their title and line**, except the failure of a task, whose lines the task has written there already (REQ-EDITOR-087): a second line would repeat its reason.
2. **All toasts.** Success is said by the toast and by the work's own line in the Console already.

## Decision

Option 1 for each.

- **Tasks.** `TaskStatus` is what the status bar shows of a task: its id, name, stage in words, what it works on, units, time so far and whether it can be cancelled. The task of the game is listed first, then work in the background in the order it started. Cancel of the task of the game is Stop, as before; cancel of work in the background takes it out of the list, and the part that does the work asks `task_runs` whether to go on. The pictures of the assets are the first work in the background: they are listed once pictures have been in work for half a second, so that a small folder does not make the bar flicker, and they cannot be cancelled.
- **The card of ADR-0042 is gone.** The status bar shows the running task; its end is a toast.
- **Toasts.** `Toast` has a level (success, information, warning, error), a title, one line, a link (the Console at an entry, or a folder) and, for the failure of a task, the first error. Success and information close five seconds after they were posted or after the pointer left them, fading for the last 300 ms; warnings and errors stay until they are closed. At most four are shown, the newest at the bottom next to the status bar; the others wait in the bell.
- **The bell** at the right end of the status bar lists the toasts of the session, the newest first, with the time in words; Clear forgets them. A dot in the colour of a warning or an error marks one that stays and was not seen.
- **The status bar** is 26 points of `bg.base` in Small text: the last message of the Console at the left, with the icon of its level, which shows the Console when clicked; at the right the tasks, the selection, the number of entities, the camera and the bell, with a line of `line.strong` between each two (`line.subtle` cannot be seen on `bg.base`). While a task of the game runs, the message passes over the lines of its program, whose progress the task shows; paths are shown from the folder of the project, or with an ellipsis in their middle, never whole.

The public names are for the maintainer to choose: `TaskId`, `TaskStatus`, `EditorSession::tasks`, `start_background_task`, `update_background_task`, `end_background_task`, `task_runs`, `cancel`; `Toast`, `ToastLevel`, `ToastLink`, `ToastId`, `PostedToast`, `TOAST_LIFE`, `EditorSession::post_toast`, `toasts`, `open_toasts`, `close_toast`, `expire_toasts`, `keep_toast`, `clear_toasts`, `mark_toasts_seen`, `unseen_level`; `Progress::stage_text` and `Progress::detail_text`. `EditorSession::dismiss_task_end` is removed: nothing closes the end of a task but the next task.

## Consequences

- A build of minutes is a line at the bottom of the window. The Play button, the frame of play mode and the Build button say that work runs where it was started; what Cargo compiles is in the list of tasks, one click away.
- Any part of the editor can report long work and post a toast; each new kind of work states its name, its stage and whether it can be cancelled, and must end its task.
- The toasts cover the bottom right of the Inspector or the Console while they are open; the stack never holds more than four.
- The session keeps at most a hundred toasts; the oldest are forgotten first.
