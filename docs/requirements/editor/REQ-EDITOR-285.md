# REQ-EDITOR-285: Autosave writes its copies off the interface thread, beside their place and then renamed

| Field | Value |
|---|---|
| ID | REQ-EDITOR-285 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #782, left from #753 (pull request #781); ADR-0073, consequence "The autosave still writes its copies on the interface thread", [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/782#issuecomment-7897067086) |
| Crates | `vibe-editor` |

## Requirement

Autosave SHALL write its copies on a thread other than the interface thread, without holding the frames that follow. Each copy SHALL be written beside its place under a hidden name and then renamed onto it. A copy SHALL NOT outlive a successful save or the closing of its scene. The rules of REQ-EDITOR-046, REQ-EDITOR-051, REQ-EDITOR-052 and REQ-EDITOR-065 SHALL hold, as amended below.

## Rationale

`EditorSession::autosave_if_due` (`crates/vibe-editor/src/session/autosave.rs`) makes the text of each changed scene and writes it with `std::fs::write` in the same call, on the interface thread (`write_copy`), and returns whether a copy was written. A slow disk holds the frame for every copy. `fs::write` empties the file before it writes it, so a round that fails halfway leaves a cut copy. REQ-EDITOR-051, criterion 6, then leaves that copy unread, and the earlier, whole copy is lost.

Save writes on a thread, under a hidden name and then renamed (`replace` in `session/saving.rs`; REQ-EDITOR-191, criterion 4). ADR-0073 left autosave out because its copies "are small and frequent, and a task for each would flicker". This requirement keeps that: autosave writes on a thread but shows no task.

Before this requirement, Save Scene and Save Scene As removed the copy and restarted the interval (`save.rs`), and Save Project marked its scenes saved but did neither (`finish_project_save`).

## Acceptance criteria

1. Eligibility.
   - A round starts only when autosave is on, the editor is not in play mode, and the interval of REQ-EDITOR-046 (criterion 5) and REQ-EDITOR-065 has passed.
   - It covers the scenes that have unsaved changes and a file at that moment.
   - The interval is counted from the start of the last round that tried to write at least one copy, whether or not any write succeeded, or from the last successful save of a scene, whichever is later. It is not counted from the end of a round. This is REQ-EDITOR-046, criterion 5, as `autosave_if_due` does it today (`session/autosave.rs`, lines 117–125). A round in which every write fails therefore waits a whole interval before the next one, and does not retry at once.
   - Turning autosave off, or choosing another interval, does not stop a round that is writing. The next round follows the new setting, and turning autosave on starts a new interval (REQ-EDITOR-052, criterion 4).
2. Writing.
   - The content of each copy is the scene as it is when the round starts.
   - The frames that follow are drawn while the copies are written. A held write does not hold them.
   - As REQ-EDITOR-052, criterion 3, says, a round is started, and its end is noticed, also while the window cannot draw.
   - How the content is made and handed to the thread is left to G3.
3. Each copy is written to a hidden file beside `.name.vscene.autosave` and then renamed onto it.
   - A write or a rename that fails, for example on a full or read-only disk, leaves the earlier copy whole and as it was, and leaves no hidden file.
   - Each copy gets the message, or the error, of REQ-EDITOR-046 (criterion 6) in the Console when its write ends.
4. A round shows no task in the status bar and posts no toast, whether it succeeds or fails, and however long it takes.
5. One round writes at a time. When a round would start while one is writing, whether it starts is decided again when that one ends, by criterion 1. A scene saved in between therefore gets no copy.
6. For each scene that a save writes successfully, the copy of that scene is removed when the save completes. This holds for Save Scene, for Save Scene As at both the old and the new path, and for each scene of Save Project. Each such save restarts the interval (REQ-EDITOR-046, criterion 5).
   - Afterwards no copy of that scene remains from any round that was outstanding when the save completed: a round that started before the save, or after the save started but before it completed. This also holds when that round ends later.
   - A later round, after a later change, can write a copy again.
   - A scene whose save failed keeps its copy, also when other scenes of the same Save Project succeeded.
   - A scene changed while it was saved keeps its mark (REQ-EDITOR-191, criterion 2) and is in the next round.
7. Closing a scene, opening or creating a project, and an exit of the editor that the user confirmed remove the copies of the scenes they close (REQ-EDITOR-051, criterion 2), and no round that is outstanding at that moment leaves one later. This also holds when a round that began earlier ends later.
   - An exit that the user cancels removes nothing.
   - A project that fails to open (REQ-EDITOR-192) closes nothing and removes nothing.
8. When the editor exits, a round that is writing is ended before the process ends, either finished or stopped. No hidden file of it is left.
9. After a crash, the following hold.
   - A crash before a copy's rename leaves the earlier copy, which the next opening offers as REQ-EDITOR-051 says.
   - A crash after the rename leaves the new copy, which is offered instead.
   - A hidden file left by a crash is never offered. It is removed when that copy is next written or removed.
10. Autosave never writes the scene file, and a scene keeps its mark of unsaved changes (REQ-EDITOR-046, criterion 4). A change made while a round writes is in the next round.
11. No round starts in play mode. A round that began before Play started ends as it would have, writing the scenes as they were before Play.

## Verification

The `req_editor_285_*` tests are in `crates/vibe-editor/tests/autosave_rounds.rs`, `crates/vibe-editor/tests/autosave_rounds/closing.rs` and `crates/vibe-editor/src/session/save/tests.rs`. They drive the session with chosen times, as the tests of REQ-EDITOR-046 do, with a disk of the test (`EditorSession::set_autosave_disk`) that holds each write back until it is released, or fails the write or the rename.

- **Held write, released** (`a_held_write_holds_no_frame`): the call returns while the write is held, and a second due time during the hold starts no round. After the release the copy and its Console message are there, with no task, no toast and no hidden file.
- **Overdue** (`an_overdue_round_starts_after_the_release_with_the_new_edit`): the copy of the held round has the scene as it was when it started; the next round, after the release, has the new edit.
- **Held write, saved** (`a_save_during_a_held_round_leaves_no_copy`): a Save that completes during the hold; no copy is left after the release, and a later change gets a copy again. A Save that started before the round takes the same path: the copy is made void when the save completes.
- **Save held across a round** (`a_save_that_ends_during_a_round_restarts_the_interval_at_its_end`, `save/tests.rs`): a Save asked for at 59 is held, the round of 60 starts and is held, the scene is changed, the Save completes and then the round. The change stays marked, no copy and no hidden file are left, and no round starts before an interval after the end of the Save, not at 119 or 127, as one counted from the request or from the round would. The next round has the change. A Save that goes on in the background restarts the interval at the first check after it ends, and no save moves the interval earlier.
- **Failures** (`a_failed_write_or_rename_leaves_the_earlier_copy`, `a_read_only_folder_keeps_the_copy_and_retries_after_an_interval`): the write, then the rename, fails while an earlier copy exists; the copy stays byte for byte, no hidden file is left, and the error is in the Console, with no task and no toast. On a read-only folder, every write fails, and no round starts before the next interval.
- **Saves** (`closing.rs`): Save Scene As at the old and the new path, Save Project, and a Save Project in which one scene fails and the other succeeds, during a held round.
- **Closing** (`closing.rs`): closing a scene, another project, a project that fails to open, an exit confirmed and an exit cancelled.
- **Settings** (`settings_changed_during_a_round_do_not_stop_it`): autosave turned off and the interval changed during a held round.
- **Play** (`play_started_during_a_round_lets_it_end`).
- **Exit** (`an_exit_stops_the_round_and_leaves_no_hidden_file`): the round stops before its rename and leaves no hidden file.
- **Crash** (`a_hidden_file_left_by_a_crash_is_never_offered`): a renamed copy is offered, the hidden file is not, and the hidden file is gone after the next round writes that copy and after a save removes it.
- **No draw** (`a_round_starts_and_ends_while_the_window_cannot_draw`).

The tests of REQ-EDITOR-046, REQ-EDITOR-051, REQ-EDITOR-052 and REQ-EDITOR-065 that read a copy or its messages wait for the round to end (`EditorSession::wait_for_autosave`).

## Notes

Before implementation, amend the following:

- [REQ-EDITOR-046](REQ-EDITOR-046.md):
  - its statement says that a round starts only when autosave is on and the editor is not in play mode, that a round that started before Play may end during it (criterion 11), and that the copies are written off the interface thread;
  - criterion 1 becomes "A round starts only when it is on in the preferences and the editor is not in play mode; a round that started before Play ends as it would have";
  - criterion 5 counts Save Project as a save of each scene it writes.
- [REQ-EDITOR-051](REQ-EDITOR-051.md), criterion 1: Save Project removes the copies of the scenes it writes.
- ADR-0073: its consequence "The autosave still writes its copies on the interface thread" names this requirement.

Under [REQ-EDITOR-276](REQ-EDITOR-276.md), a copy renamed with its scene follows criteria 6 and 7: a round that began before the rename leaves no copy at the old name.

The wait of Save and Open Project is not changed. Both keep half a second (`QUIET_TIME`, REQ-EDITOR-191, REQ-EDITOR-192) until a comparison gives evidence. That comparison is planned, accepted and then run:

- **Waits.** The wait of Save and Open Project on the interface thread is 500 ms today, and the comparison also tries 250 ms, 100 ms and 0 ms.
  - Only that wait changes. The time after which a task is shown in the status bar stays 500 ms. That time is the same `QUIET_TIME`, given to every job when it is listed (`session/jobs.rs`, line 101), and Import, Thumbnails and Build share it.
  - Changing when tasks become visible is a separate question, not part of this comparison.
- **Workloads.** Save Scene of a scene of 10 and of 5,000 entities. Save Project with 1 and with 8 open scenes. Open Project of a project of 100 and of 10,000 asset files. Each is run on the local disk of the machine, with the file cache warm (one run discarded first). No import, thumbnails, build or Play runs, so the only task is the one measured.
- **Repetitions.** 20 of each wait and workload, in an order shuffled with a seed that is written down.
- **What is measured.**
  - The time the interface thread is held, from the start of the operation until the frame call returns.
  - Separately, whether the task is shown, and in how many drawn frames.
  - A task counts as a flash when it is drawn in at least one frame and in fewer than 15 frames in a row.
- **Decision.** A shorter wait is proposed only if both of these hold:
  - its 95th percentile of the time held is at least 100 ms below that of 500 ms for some workload;
  - it adds no flash in any workload.

  Otherwise 500 ms stays.

This requirement does not assume the result.
