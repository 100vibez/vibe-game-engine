# REQ-CORE-035: A world has one clock that a game stops, sets and saves

| Field | Value |
|---|---|
| ID | REQ-CORE-035 |
| Area | Core |
| Priority | Medium |
| Status | Verified |
| Source | Issue #1624; the audit of #1594 for a world that is loaded in parts |
| Crates | `vibe-core` |

## Requirement

The engine SHALL keep a time of the world that moves in whole fixed steps, and that a game can read, stop and set.

## Rationale

`Time` counts from the start of the program and follows the frames of the display. It cannot be stopped or set, so a saved game cannot go on at its own time, and a gust that is computed from it differs from one computer to the next. `FixedTime` has the length of a step and not their number, so each game counted for itself.

With one clock, a thing whose state follows from the time alone needs no history. A plant in a part of the world that was removed and loaded again stands where it would stand if it had stayed.

## Acceptance criteria

1. The clock starts at zero. It moves on by the length of one fixed step in each run of the fixed step (REQ-CORE-002), before the systems of that step, so that they read the time at the end of their step.
2. The same number of steps gives the same time, at any frame rate. Time that the fixed step drops, and time that is held (`hold_time`), is not in the clock.
3. A game can stop the clock and let it go on. A stopped clock keeps its time, while the fixed step and `Time` go on.
4. A game can set the clock to any time, earlier or later. From then on it gives the times of a run that came to that time without a break.
5. The clock gives the time of the picture, between its last two steps by the interpolation of REQ-CORE-002. It does not go back when the clock stops or goes on. After the clock was set, it is the time that was set until the next step.

## Verification

Tests named `req_core_035_*` in `crates/vibe-core/tests/world_clock.rs`, without a window.

| Criterion | Test |
|---|---|
| 1 | `the_clock_moves_by_one_step_before_the_systems_of_each_step` |
| 2 | `the_same_steps_give_the_same_time_at_any_frame_rate`, `time_that_no_step_used_is_not_in_the_clock` |
| 3 | `a_stopped_clock_stands_while_the_steps_and_the_program_go_on` |
| 4 | `a_saved_time_set_in_another_app_gives_the_same_times_as_a_run_that_went_on` |
| 5 | `the_time_of_the_picture_is_between_the_last_two_steps`, `the_time_of_the_picture_never_goes_back_when_the_clock_stops_and_goes_on`, and the test of criterion 4 |

## Notes

The resource is `WorldClock`: `now`, `drawn`, `set`, `pause`, `resume` and `is_paused`. The time is a `Duration` and not a number of steps, so a time that was saved keeps its meaning when a game changes the length of its step.

Stopping the clock stops nothing else. A game that pauses as a whole decides for itself what stands still.

A restart of the scene in the editor (REQ-CORE-025) leaves the clock as it is, like the resources of the game.

Not here: the shaders do not get this time yet. That comes with the wind of plants (#1622). Writing the time into a file is part of saved games (#1625).
