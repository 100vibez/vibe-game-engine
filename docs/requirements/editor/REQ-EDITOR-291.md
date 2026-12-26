# REQ-EDITOR-291: On Linux and Windows the Viewport shows the frames of the game in place, as textures that the game shares with the editor's GPU

| Field | Value |
|---|---|
| ID | REQ-EDITOR-291 |
| Area | Editor |
| Priority | High |
| Status | Accepted |
| Source | Issue #861; ADR-0076, step 4, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/861#issuecomment-7897066130) |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

On Linux with Vulkan, and on Windows with DirectX 12, the editor SHALL offer the game in its Viewport shared textures of the GPU that draws the Viewport. It SHALL show the game's frames from them without a copy, and return each to the game only when its GPU no longer reads it. When the frames cannot be opened or shown, it SHALL refuse them and show the frames that the game then makes in a file. It SHALL release everything that it imported of a set when the set is refused, replaced or never announced, and when Play ends.

## Rationale

REQ-EDITOR-256 shows the frames in place on macOS, where the editor's `show` of a frame went from 1.71 to 4.51 ms through a file to 0.05 to 0.15 ms (medians at the three rates of ADR-0137, on the M5). On Linux and Windows the editor still reads each frame from a file and uploads it on the thread that draws its interface; that cost has not been measured on these systems. ADR-0076 decided that every system shares textures where it can, with the file as the fallback. A Play that falls back to the file must still show the game. A Play that ends, however it ends, must leave nothing imported open in the editor, which stays open across many Plays.

## Acceptance criteria

1. **What the editor offers.** The window gives the session its GPU before Play (`set_game_gpu`). The kinds of frames that the editor offers depend on that GPU:
   - on Linux with Vulkan, shared Vulkan memory with the device UUID and driver UUID of its GPU, when the GPU reports both and supports importing memory;
   - on Windows with DirectX 12, shared resources with the LUID of its adapter;
   - in every other case, only a file. That covers OpenGL, Vulkan on Windows, and a GPU that reports no UUIDs or cannot import.

   The session names no GPU interface (REQ-EDITOR-001).
2. **Showing in place.** The Viewport shows the frames of a game made with the engine in place, at the size of the Viewport, and again after the Viewport changes its size. `game_frames_shared` says so.
3. **Returning frames.** A frame shown in place is marked `Shown`. It is returned with `Taken` once the next frame was shown and the GPU finished the editor's frames that read it. When the game makes a new set, the Viewport keeps showing the last frame of the set before until the first frame of the new one. The frames of the set before are returned once its GPU no longer reads them. Replies of the game about the set before change nothing of the new one.
4. **The view.** The view that the editor uses for a frame is the one that came with it (`FrameView`), in place and through a file alike.
5. **Failure to open.** Frames that cannot be opened are refused (`Refused`), with a line in the log and no notice. The frames that follow come through a file, and the Viewport keeps showing the game.
6. **Failure to show.** A frame that was opened but cannot be shown leads to the same refusal of its set. The frames that follow come through a file, and the Viewport keeps showing the game.
7. **Releasing.** The editor releases every texture, handle and descriptor that it imported of a set when the set is refused or replaced. It never releases a frame that the Viewport still shows or that its GPU may still read: such a frame is released once it is no longer shown and the GPU finished the frames that read it. It also releases them when it arrived but was never announced, because the game ended or the channel closed. After all of the following, the number of open descriptors (Linux) or handles (Windows) of the editor's process is back to its value before Play:
   - three Plays with a change of size in each, ended by Stop, by a crash of the game and after a refusal;
   - a game ended while it passes a set.

   No file of the connection is left behind.
8. **The key and the process.** Two cases are tested separately: handles or descriptors that come with another key, and ones that come from another process with the right key. In both, nothing is imported, and nothing that names or carries a resource is sent back.
9. **macOS.** Nothing changes on macOS (REQ-EDITOR-256).

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_291_*` in `crates/vibe-editor/tests/play_game/shared_frames.rs`, beside the test of REQ-EDITOR-256: the game is the test program started again, on Linux and on Windows. `req_editor_001_session_code_names_no_window_or_gpu_api`. |
| 3, 4 | A change of size while frames are queued and one is shown: the Viewport shows a frame in each of the editor's frames, and the view of each shown frame is its own. The tests of REQ-CORE-029 and REQ-CORE-030, criteria 4 and 5. |
| 5 | A session whose import is made to fail |
| 6 | A session whose `show` is made to fail after a successful open, as a test of its own |
| 7 | The cases of the criterion, with the count of descriptors (Linux) or handles (Windows) of the surviving editor compared with its value before the first Play. A set replaced, and one refused, while one of its frames is shown and the GPU still reads another: neither is released before the next frame is shown and the GPU finished. Stop waits for the threads that hold the output and the channel of the game: `req_editor_291_stop_*` in `crates/vibe-editor/src/game_process.rs` and `req_editor_291_a_dropped_link_*` in `crates/vibe-engine/src/editor_channel/link.rs`. |
| 8 | The tests of REQ-CORE-029 and REQ-CORE-030, criterion 6, on each system |
| 9 | The existing tests of REQ-EDITOR-256, on the M5 |

Each test says in its output whether it ran the shared path or the fallback only.

**Physical tests.** Linux shared-path tests ran on the RTX 2080 Super, including actual Cargo Play, resize, refusal and descriptor counts after three Plays. See [ADR-0169](../../decisions/ADR-0169-frames-as-shared-vulkan-memory-on-linux.md) for all timing runs. The core shared-memory tests passed with synchronisation validation enabled. The extended editor run passed its assertions and reported shader-layout validation errors, also reproduced on the file-only path (ADR-0169). Windows runs on a Windows machine with a DirectX 12 GPU, which no run has used yet. macOS (criterion 9) remains to be run on the M5. The timing comparison is that of REQ-CORE-029, taken in the editor's session as ADR-0137 took it.

## Notes

The game's side is REQ-CORE-029 (Linux) and REQ-CORE-030 (Windows). The names of the session stay those of REQ-EDITOR-256 (`set_game_gpu`, `game_frames_shared`). G3 decides any name that `FrameGpu` and `StoreKind` gain, without the session naming `wgpu`.
