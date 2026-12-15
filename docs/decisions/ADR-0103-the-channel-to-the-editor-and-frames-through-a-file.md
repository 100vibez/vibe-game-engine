# ADR-0103: The channel to the editor is a TCP connection on the loopback with a line of JSON for each message, and step 2 passes the frames through a file

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-15 |
| Serves | Issue #859, step 2 of [ADR-0076](ADR-0076-play-in-the-viewport.md), which left the names, the environment variable and the form of the messages to this step |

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
| `{"Taken":{"set":1,"slot":0}}`: the editor took the frame | `{"Frame":{"set":1,"slot":0,"number":17}}`: a frame is ready |
| | `{"Cursor":{"held":true}}`: the game holds the pointer, or gives it back (`CursorGrab`) |

The game draws nothing before the first `Size`. It draws a frame only after the editor took the last one, and the editor answers every `Frame` with `Taken`, also one that it does not show. The editor ends a game that says another key or another version.

**The ends** are `Link<Out, In>`, one type for both: `Link::connect` for the game, `GameListener` for the editor, whose `accept` never waits and whose `check_hello` checks the first message. A thread of each end reads the lines; dropping a link closes the channel.

**The frames.** `FrameSet` describes a set: its number, size, slots and `FrameStore`. This step has one store, `FrameStore::File { path, row_bytes }`: the frames follow one another from slot 0, each `height` rows of `row_bytes` bytes, a multiple of 256, of `FRAME_FORMAT` (`Rgba8UnormSrgb`, the format of the Viewport's picture). The interface of both ends:

- the game's end, `FrameSender` (inside the engine): `make` the frames of a size, the `target` texture of a slot, and `hand_over` a frame that was drawn;
- the editor's end, `FrameReceiver` (public): `show` a slot, which gives a texture of the editor's device; `open_receiver` picks the receiver of a set's store.

Steps 3 and 4 add stores for shared textures, with their own sender and receiver: for them `show` gives the shared texture, and the ring of slots keeps the game from drawing into a texture that the editor still reads.

**The game without a window.** The loop of `editor_channel::run` puts a resource into the world that the renderer draws into in place of the window's surface, at the size that the editor said, and with the editor's scale as `DisplayScale`. It hands the input to the world through `vibe_core::InputGate`, now public, so the rules of the window's input hold (REQ-INPUT-018, REQ-INPUT-015), with the focus that the editor says. After each frame it tells the editor when `CursorGrab` holds or frees the pointer.

**The editor's end** (the second pull request of step 2, issue #859):

- Play starts the game with the channel, unless the preference "Play in a Window" (`play.in_window`, in the Settings menu of the top bar) is on; then it starts it as before, with `VIBE_REPORT_SHOWN` (REQ-EDITOR-250).
- The session (`crates/vibe-editor/src/session/viewport_game.rs`) accepts the game, checks its hello, tells it the size of the Viewport, opens its frames, and on each frame of the editor takes the newest frame (`EditorSession::show_game_frame`, called by the window with its GPU) and answers `Taken`. The first frame ends the start of Play. Stop, and the end of the game, close the channel and remove the file of the frames, which a game that crashed leaves behind.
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

## Consequences

- No new dependency, no change of `Cargo.lock`, and no `unsafe` code in this step.
- Any program of the user can connect to the port while the editor waits for the game; without the key it is refused, and the editor waits for its game.
- The frames cost a read back on the game's side and an upload on the editor's, as ADR-0076 measured for shared memory, and one copy more on the editor's side than a mapped file; the shared textures of step 3 take their place on macOS.
- `WindowReport` can be written as JSON; its form is part of the channel, so a change of it changes `CHANNEL_VERSION`.
