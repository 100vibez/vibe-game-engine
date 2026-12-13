# ADR-0031: Input recorded frame by frame, and played with a fixed time step in place of the devices

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-INPUT-013 to REQ-INPUT-017. Issue #565, item G15 of the [demo game plan](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/roadmap/demo-game.md) |

## Context

Every milestone of the demo ends with a playthrough test: a level is played from recorded input, from the start to the exit, in CI. Nothing records input yet. What a recording needs:

- **The same run on every machine.** The time of a frame comes from the clock of the machine (`Clock`, `crates/vibe-core/src/clock.rs`). Physics runs in the phase `FixedStep`, zero or more times in a frame, from the time that passed (`FixedTime`). Two runs with the same keys at the same moments get frames of other lengths, so a key lands in another step of physics, and the runs part.
- **In place of the devices.** A playthrough that runs with a window must not take a key from the person at the machine, or the pointer that crosses the window.
- **Every reader of the input.** The window reports arrive as the event `WindowReport`. The systems of `InputPlugin` turn them into `Keyboard`, `Mouse` and `Touches`; the system of `CursorGrab` reads the focus and the release key from them; a game may read them too.

What other engines do:

- **Unity's Input System:** `InputEventTrace` records the events of the devices with their time and the frame they came in, and writes them to a file. Its `ReplayController` plays them either according to their times (`PlayAllEventsAccordingToTimestamps`), or one recorded frame in each update (`PlayAllFramesOneByOne`), on devices that it makes for the replay, not the real ones (`WithAllDevicesMappedToNewInstances`). `finished` and `OnFinished` say when it is done. `Time.captureDeltaTime` gives every frame the same length.
- **Unreal:** `-UseFixedTimeStep` with `-FPS=60` (and `-Deterministic`, which adds a fixed seed) gives every frame the same length whatever the clock says. Its demo recording records the replicated state of a networked game, not input. Automation tests inject input at the level of actions (Enhanced Input's `InjectInputForAction`). Users report that with a fixed step a frame does not wait for its time, so the game runs faster than real time on a fast machine.
- **Godot:** `--fixed-fps <fps>` "forces a fixed number of frames per second" and "disables real-time synchronization". `Input.parse_input_event` injects an event. There is no recorder.
- **Doom and the games after it:** a demo is one record of input for each tic of 1/35 s, and the game steps one tic at a time. A demo plays the same on every machine as long as the code of the game is the same; a changed game makes old demos part from their run ("desync").

## Options considered

### What a frame of a recording is

1. **Reports with their time,** played when the time of the playing app reaches it (Unity's first way). The frames of the playing app fall at other times, so a report lands in another frame and another step. Not the same run.
2. **One record for each frame, with the length of the frame** (Unity's second way, with `captureDeltaTime` set from the file). The same run, also when the recorded frames had different lengths. Each frame stores its length; a file written by hand or by code has to give lengths that add up to whole steps, or a step falls in another frame.
3. **One record for each frame, and each frame exactly one fixed step long, both when recording and when playing** (Doom, Unreal's fixed time step, Godot's fixed frames). Frame n of the file is step n of physics. The file needs no lengths, only the step.

### What is recorded

1. **The reports of the window** (`WindowReport`, without the size of the window): every reader gets the same, the input systems, `CursorGrab` and a game that reads reports.
2. **The state of keyboard, mouse and touch in each frame.** `CursorGrab` and a game that reads reports would see the devices.
3. **The values of the actions** (Unreal's injection). The run would not depend on the bindings, but the keys, the cursor and a game that reads `Keyboard` would not be recorded.

### How the devices are kept out while a recording plays

1. **The window loop holds back the reports of input** while a resource of `vibe-core` says that a recording plays, and the player sends the reports of the recording as `WindowReport` events.
2. **The input systems take a source,** the window or a recording. `CursorGrab` and a game that reads reports would still see the devices.
3. **The player takes the reports of the devices out of the list of events.** The list of events is behind the border of the ECS library (ADR-0012), and a report that one reader has had and another has not would be lost or given twice.

### The file

1. **JSON** (ADR-0017, rule 1: a program writes it), with one line for each frame that has input, so that a file of a few minutes stays at about a megabyte and a change shows as changed lines.
2. **A binary form with `postcard`,** which the workspace has. Smaller, but a person cannot read it or see what changed.

## Decision

Option 3 for a frame, option 1 for what is recorded, option 1 for the devices, and JSON for the file.

- **A frame is one fixed step** (REQ-INPUT-013, REQ-INPUT-015). The recorder and the player set `Clock` to frames of the step at the start of each frame they record or play, so the phase `FixedStep` runs once in each. The player also sets `FixedTime::step` to the step of the file. When they end, the clock and the step are as they were.
- **The recorder** (`InputRecorder`, a resource of `vibe-input`) keeps, for each frame from `start` to `stop`, the reports of input that the systems of that frame see: keys, mouse buttons, the pointer, the motion of the mouse, the wheel, touches and the focus. `stop` gives an `InputRecording`.
- **Real speed while recording with a window.** With frames of one step, a display of 120 Hz would run the game twice as fast as it is played back. With a window, the recorder makes a frame that took less than one step wait for the rest. Without a window it never waits, so a test records quickly. On a machine slower than the step, the game runs slower while it is recorded, and plays back at its own pace.
- **The player** (`InputPlayer`) sends the reports of frame n of the recording in the n-th frame after `play`, first in the phase `Input`, before the clock. Sent there, they are where the window loop puts its reports, between two frames, and every reader sees them as it would see the window's. While it plays, the resource `InputSource` of `vibe-core` is `Recording`, and the window loop holds back every report but the size of the window. In the frame after the end, the input of the window comes back, and the keys, buttons and touches that the recording left down are released. `has_ended`, `frames_played` and `frame_count` tell a game or a test how far it is (REQ-INPUT-016).
- **The file is JSON:** the step in nanoseconds, the number of frames, and the frames that have input, one to a line. Numbers are written in the shortest form that is read back to the same bits. The engine gives the file no ending of its own, as for the bindings (ADR-0024): the game or the test names it.

```json
{
  "step_nanos": 16666666,
  "frame_count": 300,
  "frames": [
    {"frame":0,"input":[{"key":{"key":"W","pressed":true}}]},
    {"frame":12,"input":[{"raw_motion":{"x":3.5,"y":-1.0}},{"mouse_button":{"button":"Left","pressed":true}}]}
  ]
}
```

The public names are for the maintainer to choose: in `vibe-input`, `InputRecorder` with `start`, `stop` and `is_recording`; `InputPlayer` with `play`, `play_file`, `stop`, `is_playing`, `has_ended`, `frames_played` and `frame_count`; `InputRecording` with `step`, `frame_count`, `reports`, `from_json`, `to_json`, `read_file` and `write_file`; `RecordingError`. In `vibe-core`, `InputSource`, `WindowReport::is_input`, `Clock::frame` and `Clock::use_machine`, and `TouchPhase` with the names of the file. The prelude of `vibe-engine` gives `InputRecorder`, `InputPlayer` and `InputRecording`.

## Consequences

- A test plays a level with `player.play_file(path)` and runs `App::update` until `has_ended`, without a window; the run takes as long as its frames take to compute, not the time they stand for.
- A recording is the input of the keys, not of the actions: a run played with other bindings is another run. A playthrough test uses the bindings of the game and does not read the file of a player.
- A recording belongs to one version of the game, as a Doom demo does. A change of a level, of a speed or of the order of systems can make an old recording miss the exit. The playthrough test then fails, and the recording is made again. That is the purpose of the test, and it costs a person a run of the level.
- Every `App` with `InputPlugin` has two more systems at the start of the phase `Input`, before the clock, and two more resources. The clock is no longer the first system of the frame.
- The window loop reads one resource before it hands over a report. Until now it only handed over.
- While a recording plays, the person at the machine cannot take over. A key that ends the playing early is for the game to add, with `stop`.
- A recording that plays from the start of a game gives the run of the recording only if the game also started the recording at its start. A recording started in the middle of a run plays from a state that the playing app has to reach some other way.
- A mouse that reports at 1000 Hz on Windows gives about 16 motions in each frame, and a file of five minutes of about 10 MB. Adding the motions of a frame into one would keep the state the same, but not the reports that a game reads; it is not done until a file is too large.

## Processors of another kind (issue #600)

The input and the time of a recording are the same everywhere. Physics gives the same numbers only between machines with the same kind of processor: Rapier's feature `enhanced-determinism`, which would make x86 and ARM agree, makes physics slower and changes the root `Cargo.toml`.

Decided by the maintainer: the feature stays off. A recording gives the same run to the bit on the same kind of processor (REQ-INPUT-017, criteria 1 to 3). On another kind it reaches the same steps of a level (criterion 4), because playthrough tests check what a run reaches and leave room for a run that differs in the last bits. The recording of the courtyard, made on the M5, passes on the x86 runners of CI. A test that needs the same numbers across kinds, such as a replay of a networked game, would reopen this, with a measurement of the cost of the feature on both machines.

## Not decided here


- A recording of the gamepad, which the engine does not have yet.
- A seed for chance: the engine has no source of random numbers. A game that uses one has to seed it when the recording starts.
- A command line of the demo that records or plays a file; the demo adds it when it has levels.
