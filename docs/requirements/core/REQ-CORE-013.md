# REQ-CORE-013: Time and input are written by systems, and the window loop does not change the world

| Field | Value |
|---|---|
| ID | REQ-CORE-013 |
| Area | Core runtime |
| Priority | High |
| Status | Implemented |
| Source | Issues #252 and #271; decision 3 of `docs/decisions/ADR-0012-ecs-border.md`; the exception in the Notes of [REQ-CORE-006](REQ-CORE-006.md) |
| Crates | `vibe-core`, `vibe-input`, `vibe-engine` |

## Requirement

The clock of the frame and the state of keyboard, mouse and touch SHALL be written by systems of the phase `Input`, and the window loop SHALL do nothing to the world except hand over what the window reported.

## Rationale

The window loop of `App` writes `Time`, `Keyboard`, `Mouse` and `Touches` itself, between the runs of the schedule, and clears the input state after the render callback. A test that calls `App::update` gets none of that, so a frame in a test is not the frame of a game. And because the loop names the input types, `vibe-core` depends on `vibe-input`, which is why `vibe-input` is the one crate that still names the ECS library.

## Acceptance criteria

1. The window loop adds what the window reported (keys, pointer, touch, size, focus) to one list in the world, and calls `App::update` once for each frame. It writes nothing else.
2. A system of `Input` in `vibe-core` writes `Time`, first in the phase.
3. Systems of `Input` in `vibe-input` read the list and write `Keyboard`, `Mouse`, `Touches`. They also clear what holds for one frame only, before they write the new state.
4. A system of any later phase sees the same input state during the whole frame.
5. `vibe-core` does not depend on `vibe-input`. `vibe-input` takes its ECS names from `vibe-core` and does not name the library. The baseline of the check of REQ-CORE-006 has no line for it.
6. A game gets the input resources and their systems without asking, as today.
7. A test can put entries into the list of criterion 1, call `App::update`, and read the same input state as a game would.
8. A test can set the length of each frame. The real clock is then not read, and two runs of the test are the same.
9. The length of a frame that systems read has an upper limit, which can be set. A longer frame is cut to the limit. The default is 250 ms.
10. No behaviour that a game sees changes, except criterion 9.

## Verification

Tests named `req_core_013_*`: in `vibe-core` for the clock (criteria 2, 8, 9); in `vibe-input` for criteria 3, 4 and 7, with an app and no window. Criterion 5 is the manifests and the check of code limits. Criteria 1, 6 and 10 are checked by running a game with a window by hand; the pull request says who did it.

## Notes

The list of criterion 1 is the one place where something outside the schedule writes to the world. It cannot be a system: the operating system calls the window loop when it wants to.

What the window reported needs types for keys and buttons. Today they are in `vibe-input`. For criterion 5 the proposal is that the entries of the list are plain types of `vibe-core`, and that `vibe-input` builds its own state from them. This is a choice for the pull request that implements it.

**Implemented, not yet verified.** The tests of criteria 2 to 5 and 7 to 9 pass, and a game was run with a window and drew the same picture as before. One thing is open: nobody has pressed keys and moved the mouse in a game with a window since the change, which is the check by hand of criteria 1, 6 and 10.

**As built.** The list of criterion 1 is the event `WindowReport` of `vibe-core`, with the plain types `KeyCode`, `MouseButton` and `TouchPhase`, which moved there from `vibe-input`; `vibe-input` still gives them under the same names. The clock is the resource `Clock`: `Clock::set_frame` and `Clock::with_frames_of` are criterion 8, `Clock::set_max_frame` is criterion 9. The systems of the engine that start a frame are in the group `StartOfFrame`. The input resources and their systems are `InputPlugin` of `vibe-input`, which the default plugins of the engine add. An `App` that is made without them has no input resources; before, `App::new` inserted them.

The loop still inserts the resource `WindowHandle` once, when the window opens and before the first frame. That is the window itself and not a report of it.

Two things that a game sees changed besides criterion 9. The first frame has no length: before, it had the time since the window was made. And an `App` without a window reads the clock of the machine in `App::update`, where its time stood still before.

The limit of criterion 9 is also what stops a long pause, such as a moved window, from running a burst of fixed steps (REQ-CORE-002, criterion 2). The value is a choice for the maintainer.

REQ-INPUT-004, REQ-INPUT-005 and REQ-INPUT-006 are about the same resources. They are not changed here, and they become easier to test with criterion 7.
