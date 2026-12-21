# ADR-0073: Import, save and the opening of a project run on threads and report as tasks

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#781) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-190 to REQ-EDITOR-194. Issue #753; ADR-0070 |
| Changes | ADR-0050, consequence 3 ("Large files are copied on the interface thread") |

## Context

Checked on `develop` at 9ecd1ad6:

- ADR-0070 gave the editor one list of tasks in the status bar and toasts for how work ended. Only Play, Build, Run Build, Write Component Types and the pictures of the assets report into them.
- Import (`EditorSession::import_assets`, ADR-0050) copies each source with `fs::copy` on the interface thread, then scans the content folders again. The editor draws nothing while it copies, and a copy cannot be stopped. A source that fails is a line in the Console.
- Save Scene and Save Project write each file with `fs::write` on the interface thread. `fs::write` empties the file before it writes it, so a save that fails halfway, on a full disk, loses the file. A failure is a line in the Console.
- Opening a project reads its file and scans its content, also on the interface thread. A failure is a line in the Console, and in the project browser when the browser opened it.
- The line of a toast is cut after one row with an ellipsis; a toast appears at its place in one frame.

Import does not convert textures: that is an import pipeline with settings per file (ADR-0050, option 5; ADR-0026). Its units are the files copied.

## Options considered

### 1. Where the work runs

1. **A thread for each piece of work**, which reports its stage, the file it works on and its units through a channel, and gives a result at the end. The session moves the reports to its task each frame. A cancel sets a flag that the thread reads between two pieces of 1 MiB.
2. **On the interface thread in slices**, a few files per frame. No thread, but one large file is still one slice, and the frame waits for it.
3. **A pool of threads shared by all work.** Several files copy at once; the disk is the limit, not the processor, and the order of the reports is no longer the order of the files.

### 2. What a cancelled or left import leaves

1. **The copies go to a staging folder in the project's `.vibe` folder; a source copied whole is moved into the folder of the import by one rename.** Nothing of a cancelled import, or of one that the editor leaves when it closes, reaches the content. The asset registry and the Assets pane never see half a file. The `.vibe` folder is in the project, so the rename stays on one disk; when it does not (a content folder on another disk), the copy is copied again and removed.
2. **Copy into the content folder and remove what was copied on a cancel.** The pane, the registry and the pictures of the assets may read a file while it is written, and an editor that stops without its cleanup leaves half files in the content.

### 3. How a save and an opening wait

1. **The thread is waited for during the quiet time of half a second.** A save or an opening that ends by then ends as before, in the same frame: the tab loses its mark, the dialog that saved before it closed a scene sees the result, and the browser shows why a project did not open. A longer one goes on as a task in the background; a save ends with the files written, an opening takes the project in the frame in which it is read, and a failure is a toast.
2. **Never wait.** No frame is held, but every caller of a save or an opening has to handle "not yet": the question before a scene closes, Exit, the browser, the start of the editor, and every test that reads a file after saving it.
3. **Wait however long it takes.** As before, with the interface stopped for a slow disk.

### 4. How a file is written

1. **Beside its place under a hidden name, then renamed onto it.** A failure leaves the file as it was, and no hidden copy stays. A read-only file is not replaced.
2. **`fs::write` as before.** A failure on a full disk leaves an empty or half file.

## Decision

Option 1 for each.

- **Jobs.** A job is a thread with a channel of reports and a flag of cancel (`session/jobs.rs`). It is listed as a task from the moment it starts, so that it can be cancelled at once, and the status bar shows it once it has run for `QUIET_TIME`, half a second, as the pictures of the assets are shown (ADR-0070). A dropped job tells its thread to stop and waits for it, so that a closing editor leaves nothing half done.
- **Import** is the task "Import", at the stages "Counting the files" and "Copying the files", with the file copied as what it works on and the files as units. It can be cancelled. It ends with a toast: success with "Show in folder" to the folder of the import, a warning that names the first source that failed when some did, an error when all did; each failure is a line in the Console, as before.
- **Save** is the task "Save" at "Writing the files", and cannot be cancelled. `SaveOutcome::Saving` says that a save goes on; `EditorSession::wait_for_saves` waits for it, which the question before a scene closes or the editor exits does. A failure is the toast "Save failed" with the file and the reason, and "Show in Console". Success says itself in the Console and the status bar, as before, and posts no toast: a save is too frequent for one.
- **Opening a project** is the task "Open Project" at "Reading the project" and "Scanning the assets", and can be cancelled. A failure is the toast "Opening <folder> failed"; one that happened in the background also opens the project browser with the reason (`EditorSession::take_failed_open`).
- **Reasons** of a failure are said in words for the common cases: "Access is denied", "The disk is read-only", "The disk is full", "It does not exist".
- **Toasts.** The line takes at most two rows before it is cut with an ellipsis, so that the reason of a failure is not lost. A new toast slides in from the right edge of the window over 150 ms, easing out; the toasts above it move up over the same time. Both use the time of egui, so that a test sees the end of the move after one frame.

The public names are for the maintainer to choose: `EditorSession::update_background_work`, `background_work_runs`, `take_imported`, `Imported`, `wait_for_saves`, `opening_project`, `take_failed_open`, `SaveOutcome::Saving`, `QUIET_TIME`; `EditorSession::import_assets` now gives the id of its task instead of the paths it made. `OpenScene` gains `revision`, `save_text` and `saved_as`, so that a save that ends later marks the scene saved only when it did not change while it was written.

## Consequences

- No import holds the interface. A save or an opening holds it for at most half a second, which a frame of a slow disk did before; a longer one is a task.
- A project that opens in the background replaces the open scenes when it is read. Changes made to them in that time are lost, as they would have been when the project opened at once; the question about unsaved changes was asked before.
- An editor that stops without ending an import (a crash) leaves its copies in `.vibe/Importing`, out of the content; the next opening of the project removes them.
- The autosave wrote its copies on the interface thread until REQ-EDITOR-285. It now writes them on a thread of its own, beside their place under a hidden name and then renamed, and still shows no task: its copies are small and frequent, and a task for each would flicker. The names it adds are `AutosaveDisk`, `autosave_writing_path`, `EditorSession::autosave_writing`, `wait_for_autosave`, `stop_autosave` and `set_autosave_disk`. The share by bytes of an import (REQ-EDITOR-284) adds `Share`, `TaskStatus::share` and `fraction`, and `EditorSession::report_background_detail`.
