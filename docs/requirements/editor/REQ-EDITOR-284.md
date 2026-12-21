# REQ-EDITOR-284: The bar of an import follows the bytes copied, and the status bar names the file in work

| Field | Value |
|---|---|
| ID | REQ-EDITOR-284 |
| Area | Editor |
| Priority | Low |
| Status | Accepted |
| Source | Issue #782, left from #753 (pull request #781), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/782#issuecomment-7897067086) |
| Crates | `vibe-editor` |

## Requirement

While an import copies its files, the bar and the share of its task SHALL follow the bytes copied of the bytes planned. The status bar SHALL show what its first task works on beside its stage.

## Rationale

The units of a task are counts (`Units` in `crates/vibe-editor/src/session/activity.rs`, reported by `Reporter::units` in `session/jobs.rs`), and an import reports the files done of the files planned (`Watch::file` in `session/import/stage.rs`). An import of one large file and three small ones shows "0 / 4" and an empty bar until the large file is copied, although it copies in pieces of 1 MiB (`copy_file`, `PIECE`).

The file in work is reported (`Reporter::detail`), but only the list of tasks shows it (`body` in `shell/notifications/task_list.rs`). The status bar shows the spinner, the stage, the units, the bar and the time (`summary` in `shell/notifications/tasks.rs`; REQ-EDITOR-150, criterion 2), so the file in work is hidden until the list is opened.

## Acceptance criteria

1. While an import is at "Copying the files", its share is the bytes done of the bytes planned. The share is shown by both bars of its task, in the status bar and in the list of tasks, and by the share in the list (`46%`, REQ-EDITOR-151).
   - The bytes planned are the sizes of the planned files when they were counted, at "Counting the files". They are counted in 64 bits, so an import of more than 4 GiB has the right share.
   - Each planned file is credited with the bytes copied of it, but never more than the size counted for it. At the end of its copy, it is credited with its whole counted size, even when it shrank. The bytes done are the sum of these credits, so a file that grew and another that shrank cannot make up for each other.
   - When a source fails (REQ-EDITOR-190, criterion 5), every planned file of that source that is not yet fully credited is credited exactly once with its whole counted size.
     - This covers the file that failed, the files not yet copied, and empty files that were skipped.
     - It also holds when the source fails before its first file, for example when its folder cannot be made in the staging folder.
     - The same files count as done for the share by files, when the share is by files. The share therefore goes on to 100%, by either measure.
   - The share is reported at least once for each piece of 1 MiB copied, and once at the end of each file.
   - It never goes down, and it is at most 100%.
   - When the planned files hold no bytes, the share is that of the files done. When no file is planned, the import ends as REQ-EDITOR-190 says, with no share.
2. The units of an import stay the files done of the files planned. The text can therefore read `0 / 4  ·  87%` while the large first file is copied, and does so.
3. The status bar shows, after the stage of its first task, what that task works on, when that task reports something: for an import, the name of the file it copies.
   - The text is in the colour of secondary text. It is cut with "…" before it would push the units, the bar, the time or Cancel out of the status bar, and its tooltip gives it whole.
   - A task that reports nothing shows nothing there.
   - When another task becomes the first, the text is that task's, and nothing of the earlier one stays.
4. Tasks other than Import keep their units and their bars: Save its files (REQ-EDITOR-191), Build what Cargo planned (REQ-EDITOR-085), and Thumbnails and Open Project as they are.
5. Cancel and the end of an import are as REQ-EDITOR-190 says, whatever share is shown.

## Verification

The following `req_editor_284_*` tests are planned.

- `crates/vibe-editor/src/session/import/stage.rs`, with a `Watch` that records the reports. Copy one file of 3.5 MiB and three of 1 KiB, and check that:
  - the share rises in steps of at most 1 MiB and reaches 100% at the end;
  - the file count stays `done / 4` (`0 / 4` while the first file is copied with a share above 0);
  - empty files end at 100% by files;
  - a file grown after it was counted adds no more than its counted size;
  - a file grown and another shrunk in the same import still rise monotonically and reach 100% only at the end;
  - a source whose second file fails halfway is credited once: the bytes copied of that file are not counted twice, and the share ends at 100%;
  - three empty files of one source, the first of which fails, end at 100% by files, each counted once;
  - a source whose folder cannot be made in the staging folder, before its first file (`copy_plan` in `session/import/stage.rs`, lines 247–250), credits all its files once, and the import ends at 100%.
- A test of the arithmetic of the share with planned bytes above 4 GiB, without writing them.
- `crates/vibe-editor/tests/notifications.rs`, or a new test file if that one would pass 500 lines, with egui_kittest:
  - A fixture task with the detail "rocks_4k.png" shows it beside the stage in the status bar.
  - A long name is cut with "…" with its tooltip whole, and the units, the bar, the time and Cancel stay in the status bar at 1280 × 720 points.
  - A task without a detail shows none, and so does a first task that changes to one without a detail.
  - A task with the units `0 / 4` and a share of 87% shows `0 / 4  ·  87%` in the list, and both bars, in the status bar and in the list, are filled to 87%.
  - Save, Build and Thumbnails keep their units.
- The fixture of `req_editor_150_the_status_bar_matches_the_snapshot` (`tests/notifications.rs`, lines 144–155) gives its first task no detail. It gains one, and the snapshot `notifications_status_bar.png` is looked at before it is replaced.

## Notes

Before implementation, amend the following:

- [REQ-EDITOR-150](REQ-EDITOR-150.md), criterion 2, to read: "from the left, a spinner, the stage in Small text, what the task works on when it reports something (secondary text, cut with … and whole in its tooltip), the units as `112 / 240` in Mono, a bar of 140 points full to the share of the task…". The rest is unchanged. "The share of the units done" becomes "the share of the task", which is the units' share for every task except Import (this requirement).
- [REQ-EDITOR-151](REQ-EDITOR-151.md), criterion 2, for the share of an import.
- [REQ-EDITOR-190](REQ-EDITOR-190.md), criterion 1: it keeps its files as units and gains the bytes for the bar.

G3 decides how a task carries a share apart from its counts. `Units` holds `u32` counts. Bytes for Save and for Open Project are left out: their files are text and small, and the issue asks for import.
