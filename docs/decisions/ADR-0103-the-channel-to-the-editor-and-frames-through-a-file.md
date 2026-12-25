# ADR-0103: The channel to the editor is a TCP connection on the loopback with a line of JSON for each message, and step 2 passes the frames through a file

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25. Built with #875, the pull request that added this record, and #878 |
| Date | 2026-12-15 |
| Serves | Issue #859, step 2 of [ADR-0076](ADR-0076-play-in-the-viewport.md), which left the names, the environment variable and the form of the messages to this step |
| Followed by | [ADR-0137](ADR-0137-frames-as-iosurfaces-on-macos.md): IOSurfaces on macOS, version 2 of the channel (`Stores`, `Shown`, `Refused`), and `GameListener::open_receiver` in place of the free function `open_receiver` |
| Followed by | [ADR-0120](ADR-0120-the-edit-message-and-what-stop-does-with-edits.md): version 3 of the channel, `Edit`: the changes of the scene made in the editor, value by value (ADR-0115, step 1) |
| Followed by | [ADR-0120](ADR-0120-the-edit-message-and-what-stop-does-with-edits.md), step 2: version 4 of the channel, `Edit` with the entities removed and added (ADR-0115, step 2) |
| Followed by | [ADR-0120](ADR-0120-the-edit-message-and-what-stop-does-with-edits.md), step 3: version 5 of the channel, `Edit` with the settings of the scene, and `RenderChoices` (ADR-0115, step 3) |

## Context

ADR-0076 decided that Play shows the game in the Viewport: the editor starts the game with an environment variable that names a channel; the game then makes no window, renders into frames that it hands to the editor, and reads its input from the channel (decisions 1, 2.1 and 3.1). Step 2 passes the frames through shared memory (decision 1.2), behind an interface that the shared textures of steps 3 and 4 use too. The names were left to this step.

What exists, checked on `develop` at c308989f:

- `Game::run` (`crates/vibe-engine/src/game.rs`) honours `VIBE_WRITE_COMPONENT_TYPES`, `VIBE_BUILD_PACKS`, `VIBE_START_SCENE` and `VIBE_REPORT_SHOWN`; the program's standard output and error go to the editor's Console, its input is closed.
- The renderer is made from the window on the first frame (`crates/vibe-engine/src/render/setup.rs`); `RenderContext::new_headless` makes one without a window, which `HeadlessRenderer` uses.
- The window loop hands its input to the world through `InputGate` (`crates/vibe-core/src/input_gate.rs`, REQ-INPUT-018), as `WindowReport` events.
- `memmap2` is in `Cargo.lock`, as an optional dependency of `vibe-assets` only; `libc` is there through other crates. Neither is a dependency of `vibe-engine` or `vibe-editor`.

## Options considered

### The channel

1. **A TCP connection on the loopback address.** The editor listens on a free port of `127.0.0.1`; the variable carries the address and a random key, which the game sends first, so that another program on the machine cannot pose as the game. The standard library has it on every system, and one code path serves macOS, Windows and Linux.
2. **The game's standard input and output.** The output already carries what the game prints, and a game may print anything; messages and the game's lines would be mixed.
3. **A Unix socket on macOS and Linux, a named pipe on Windows.** A path that only the user can open is better protection than a key; but the standard library has no named pipes and no Unix sockets on Windows, so it is two code paths or a new dependency.

### The form of the messages

1. **One line of JSON for each message,** written and read with `serde_json`, which both crates have. The input is `WindowReport` as it is, which gets `Serialize` and `Deserialize`; a line can be read in a log.
2. **Text of our own,** such as `key down W`: a parser to write and test for each message.
3. **A binary form,** such as `postcard`: smaller, but the messages are a few hundred a second at most, and a binary form cannot be read when something goes wrong.

### Frames through shared memory

1. **A file that both processes open, read and written at an offset.** The game reads a frame back from the GPU and writes it into the file; the editor reads it and uploads it. The file is in `/dev/shm` on Linux, which the system keeps in memory, and in the temporary folder elsewhere, whose pages the system keeps in memory as they are used and writes to the disk in the background now and then, not for each frame. No new dependency and no `unsafe`.
2. **A file that both processes map** with `memmap2`. The editor would upload from the mapped memory, which saves one copy on its side. It adds `memmap2` to `vibe-engine` and `vibe-editor`, a change of `Cargo.lock` that is its own issue (CLAUDE.md), and mapping memory that another process writes is `unsafe` in Rust: the other process can change it under a reference.
3. **POSIX shared memory (`shm_open`) and a file mapping of Windows**: memory without a file, but code per system through `libc` and `windows`, and `unsafe`.

## Decision

Option 1 in each.

**The variable** is `VIBE_EDITOR_CHANNEL`, `vibe_engine::EDITOR_CHANNEL`: the address of the editor's listener and the key, with a space between, such as `127.0.0.1:50123 5f0c3b…`. `Game::run` reads it after the variables of ADR-0028 and ADR-0034, and then runs the game for the editor; a game that cannot reach the editor ends with the exit code 1. A shipped game is not started with it.

**The messages** are in `vibe_engine::editor_channel`, version `CHANNEL_VERSION` = 1:

| From the editor (`ToGame`) | From the game (`ToEditor`) |
|---|---|
| `{"Size":{"width":1280,"height":720,"scale":2.0}}`: the Viewport in pixels, and the pixels to a point | `{"Hello":{"version":1,"key":"5f0c…"}}`: first, with the key of the variable |
| `{"Input":{"Key":{"key":"W","pressed":true}}}`: a `WindowReport`, the pointer in pixels from the top left of the Viewport | `{"Frames":{"set":1,"width":1280,"height":720,"slots":2,"store":{"File":{"path":"…","row_bytes":5120}}}}`: a new set of frames, for a new size |
| `{"Taken":{"set":1,"slot":0}}`: the editor returns the frame | `{"Frame":{"set":1,"slot":0,"number":17}}`: a frame is ready |
| | `{"Cursor":{"held":true}}`: the game holds the pointer, or gives it back (`CursorGrab`) |

Later versions add to the list: version 2 (ADR-0137) `Stores`, `Shown` and `Refused` from the editor; version 3 (ADR-0120) `{"Edit":{"scene":"…","changed":[{"id":"…","set":{"PointLight":{"intensity":8.0}}}]}}` from the editor, the changes of the scene made in the editor, which the game puts on its world before its next frame; version 4 (ADR-0120, step 2) the entities that an `Edit` removes and adds, `{"Edit":{"scene":"…","removed":["…"],"added":[{"id":"…","name":"Crate"}]}}`; version 5 (ADR-0120, step 3) the settings of the scene that an `Edit` changes, `{"Edit":{"scene":"…","settings":{"FogSettings":{"enabled":true,"density":0.05}}}}`, and the render settings of the project, `{"RenderChoices":{"surface":"Deferred",…,"bloom":false,…}}`.

The game draws nothing before the first `Size`. The editor ends a game that says another key or another version.

**The pacing** is that of a game in its own window, whose swapchain keeps up to two frames queued for the display (`desired_maximum_frame_latency: 2` in `RenderContext`). The game draws into a slot that is free: neither being read back nor handed to the editor and not yet returned, so it never draws into a frame that the editor may still read (ADR-0076, "Synchronising"). The GPU reads a frame back while the game draws the next, and a thread of the game writes it into the file. The game starts a frame only while fewer than three of its frames are being read back or wait for the editor. The editor shows one frame on each of its own frames, the oldest that waits, and returns it with `Taken`; when the game makes a new set, the editor returns the frames of the set before unread. So the game draws no faster than the editor shows its frames, and as fast as it can when it is the slower one. The file frames have four slots: one that the game draws, one that the GPU reads back, and two that wait for or are read by the editor. The first form of this step drew a frame only after the editor had taken the last one and read each frame back before it went on; the game ran slower in the Viewport than in its own window (issue #882, the measurements below).

**The ends** are `Link<Out, In>`, one type for both: `Link::connect` for the game, `GameListener` for the editor, whose `accept` never waits and whose `check_hello` checks the first message. A thread of each end reads the lines; dropping a link closes the channel.

**The frames.** `FrameSet` describes a set: its number, size, slots and `FrameStore`. This step has one store, `FrameStore::File { path, row_bytes }`: the frames follow one another from slot 0, each `height` rows of `row_bytes` bytes, a multiple of 256, of `FRAME_FORMAT` (`Rgba8UnormSrgb`, the format of the Viewport's picture). The interface of both ends:

- the game's end, `FrameSender` (inside the engine): `make` the frames of a size, the `target` texture of a slot, and `hand_over` a frame that was drawn;
- the editor's end, `FrameReceiver` (public): `show` a slot, which gives a texture of the editor's device; `open_receiver` picks the receiver of a set's store.

Steps 3 and 4 add stores for shared textures, with their own sender and receiver: for them `show` gives the shared texture, and the ring of slots keeps the game from drawing into a texture that the editor still reads.

**The game without a window.** The loop of `editor_channel::run` puts a resource into the world that the renderer draws into in place of the window's surface, at the size that the editor said, and with the editor's scale as `DisplayScale`. It hands the input to the world through `vibe_core::InputGate`, now public, so the rules of the window's input hold (REQ-INPUT-018, REQ-INPUT-015), with the focus that the editor says. After each frame it tells the editor when `CursorGrab` holds or frees the pointer.

**The editor's end** (the second pull request of step 2, issue #859):

- Play starts the game with the channel, unless the preference "Play in a Window" (`play.in_window`, in the Settings menu of the top bar) is on; then it starts it as before, with `VIBE_REPORT_SHOWN` (REQ-EDITOR-250).
- The session (`crates/vibe-editor/src/session/viewport_game.rs`) accepts the game, checks its hello, tells it the size of the Viewport, opens its frames, and on each frame of the editor shows the oldest frame that waits (`EditorSession::show_game_frame`, called by the window with its GPU) and returns it with `Taken`. The first frame ends the start of Play. Stop, and the end of the game, close the channel and remove the file of the frames, which a game that crashed leaves behind.
- The shell routes the input before its shortcuts (`crates/vibe-editor/src/shell/play_input.rs`): from egui's events, the keys by their physical key, the modifiers as the left keys, the pointer in pixels of the Viewport, the wheel and the motion of the mouse go to the game while it has the input, and the keys and the text stay away from the editor. The release keys (`play.release_keys`, `Shift+F1` by default), a press outside the Viewport and the loss of the focus give the input back; a press in the Viewport gives it to the game (REQ-EDITOR-251, REQ-EDITOR-252). egui gives a key of the number pad as the digit or sign of the main block, so a game in the Viewport cannot tell them apart.
- While the game holds the pointer, the shell hides it and asks the window to lock it in place, or to keep it in the window where the system cannot lock it.
- A pill at the top of the Viewport says who has the input (REQ-EDITOR-253).
- The session's names: `game_in_viewport`, `game_has_input`, `game_holds_pointer`, `game_frame_shown`, `set_game_input`, `send_game_input`, `set_game_view`, `show_game_frame` and `set_play_in_window`.

## Measurements

On the M5 (10 cores), on the branch of this record. The machine was **not quiet**: other sessions built and tested the engine, at a load average of 16 to 90 during the runs, given with each number. The maintainer asked for these numbers on a quiet machine (ADR-0076); they are to be taken again then, with the editor's side (step 2's second pull request) and with step 3.

**The copies of a frame**, `release` profile, 200 frames each after the GPU finished drawing, median and 95th percentile, at a load of 42 to 48. The game's side is the copy into the buffer that is read back, the wait for it and the write into the file; the editor's side the read from the file, the upload and the wait for it.

| Size | Game: read back and write | Editor: read and upload | ADR-0076, shared memory |
|---|---|---|---|
| 1280 × 720 | 0.80 ms (2.20) | 1.58 ms (3.73) | |
| 1914 × 1000, the Viewport in a window of 1512 × 900 points (ADR-0045) | 1.71 ms (6.79) | 3.08 ms (7.71) | |
| 1920 × 1080 | 1.71 ms (4.21) | 2.74 ms (7.74) | 1.17 ms read back, 2.75 ms upload |
| 2560 × 1440 | 2.62 ms (8.80) | 5.10 ms (12.09) | |

**The demo through the channel**, `dev` profile, as Play builds it, the Courtyard at 1914 × 1000, played by a stand-in for the editor that reads each frame from the file and takes it at once, at a load of 78 to 90: the game connected 10 to 35 ms after its start and handed its first frame over 0.18 to 0.34 s after its start (3 runs; 0.53 s in a run before, without the fetched content, at a load of 78). A frame took 19 to 20 ms (median; 23 to 31 ms at the 95th percentile), the game's frame and its copy together, at the load given. ADR-0076 measured 0.54 s to the first picture in a window of the game, at a load of 50: the window took 170 ms of it.

### Again, with the editor's end, at a load of about 5

Taken with the editor's end (issue #859), when the other sessions had stopped: a load average of 4.5 to 6.3, which other programs of the user kept up (a disk cleaner and the system's media analysis). Not a quiet machine yet, but no build of another session ran.

**The copies of a frame**, as above, `release` profile:

| Size | Game: read back and write | Editor: read and upload | ADR-0076, shared memory |
|---|---|---|---|
| 1280 × 720 | 0.59 ms (0.62) | 0.78 ms (0.87) | |
| 1790 × 1048, the Viewport in a window of 1512 × 900 points | 1.01 ms (1.17) | 1.73 ms (1.87) | |
| 1920 × 1080 | 1.08 ms (1.22) | 1.79 ms (1.95) | 1.17 ms read back, 2.75 ms upload |
| 2560 × 1440 | 1.69 ms (1.93) | 2.97 ms (3.11) | |

**Play to the first picture in the Viewport**, with nothing to build: the editor's session, on the editor's GPU device, plays the demo's Courtyard (`dev` profile, as Play builds it), takes each new frame 120 times a second as the window does, and times from `play` to the first frame that it shows; the notice of Play says the same time. Cargo's check that nothing is to be built is in it; the run of the component types is not, as they are up to date (ADR-0076, decision 4.2).

| Viewport | Play to the first picture (3 runs) | Reading and uploading a frame, in the editor | A frame of the game, as the editor shows them |
|---|---|---|---|
| 1790 × 1048 | 0.76, 0.82, 1.04 s | 2.0 to 2.4 ms (p95 3.5 to 4.6) | 31 to 39 ms (median) |
| 1920 × 1080 | 0.77, 0.83, 0.95 s | 2.0 to 2.4 ms (p95 2.3 to 3.9) | 25 to 36 ms (median) |

The goal of ADR-0076, the first picture within one second of Play with nothing to build, is met in 5 of these 6 runs. In the editor's window the same notice said 0.74 to 1.26 s, with the window being made at the same time.

A frame of the game takes 21 ms (median) when a stand-in for the editor takes each frame at once, at 1790 × 1048, and 25 to 39 ms when the editor takes it at its next frame: the game draws only after the editor took the last frame, and the editor takes it only at its next frame, so the game waits for the editor about half a frame of the editor on average, and its GPU waits while the frame is read back. The shared textures of step 3 take the read back away; letting the game draw one frame ahead of the editor, into the second slot, would take the wait away, at the price of a frame that may not be shown.

### The pacing against the game's own window (issue #882)

The demo's Courtyard, `dev` profile, at 1790 × 1048, on the M5 at a load average of 5.5 to 7.4. The game in its own window of the same size presents to a display of 60 Hz, with vertical sync; vertical sync cannot be turned off there, as the display offers only the present mode `Fifo`. The Viewport is driven as the editor's window drives it, by the editor's session on the editor's GPU device, which takes a frame at a fixed rate: 60 Hz, the rate of the editor's window on the same display, and 120 and 240 Hz for faster displays. The frame time is the time between two frames shown; 300 to 400 frames each, the first 30 left out.

| Pacing | Editor at 60 Hz: mean (median, p95) | At 120 Hz | At 240 Hz |
|---|---|---|---|
| The game's own window, 60 Hz | 16.67, 16.66, 16.69 ms (16.55 to 16.70, 18.2 to 18.9) | | |
| The first form: a frame after the last was taken | | 25 to 39 ms (median, at a load of 5) | |
| One frame ahead on the editor's frame clock, the newest shown | 20.3 to 20.8 ms (16.8, 34.6) | 9.7 to 10.5 ms (8.7, 17.9) | 9.9 to 10.3 ms (9.7 to 10.0, 13.7 to 14.5) |
| Chosen: up to three frames not yet shown, the oldest shown first | 16.66, 16.68, 16.66 ms (16.62 to 16.64, 19.5 to 19.8) | 10.39, 10.59 ms (9.0, 18.0 to 18.2) | 10.61, 10.73 ms (10.7 to 10.9, 14.3 to 14.5) |

At the display's rate the game in the Viewport is as fast as in its own window. Showing the newest frame and returning older ones unread, with the game paced by the editor's frames, made a game that takes about 10 ms a frame miss one frame of the editor in five at 60 Hz: the game started a frame when the editor's frame told it to, and the readback, the write and the message did not always fit in what was left of the 16.7 ms. A queue of frames, as a swapchain keeps, absorbs that. At 240 Hz the game draws as fast as it can, about 10.7 ms a frame here; in its own window it took 8.2 to 9.5 ms (median) while the screen was locked, which presents without waiting, at a load of 5 to 8.

Where the time of a frame went, before and after, measured in the game's loop at 1790 × 1048: the game waited for its GPU and the readback of the frame before it went on, 16 to 17 ms with all the frames in flight waited for, 10 ms with the oldest one only; the write of the frame into the file, about 1.7 ms, now runs on a thread of its own. Play to the first picture in the Viewport stayed at 0.79 to 1.08 s.

## Consequences

- No new dependency, no change of `Cargo.lock`, and no `unsafe` code in this step.
- Any program of the user can connect to the port while the editor waits for the game; without the key it is refused, and the editor waits for its game.
- The frames cost a read back on the game's side and an upload on the editor's, as ADR-0076 measured for shared memory, and one copy more on the editor's side than a mapped file; the shared textures of step 3 take their place on macOS.
- `WindowReport` can be written as JSON; its form is part of the channel, so a change of it changes `CHANNEL_VERSION`.
