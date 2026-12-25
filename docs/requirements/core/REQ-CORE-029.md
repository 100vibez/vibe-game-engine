# REQ-CORE-029: On Linux with Vulkan a game in the editor's Viewport draws into textures whose memory it shares with the editor's GPU, and into frames through a file otherwise

| Field | Value |
|---|---|
| ID | REQ-CORE-029 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #861; ADR-0076, step 4, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/861#issuecomment-7897066130) |
| Crates | `vibe-engine` |

## Requirement

A game that the editor plays in its Viewport (REQ-CORE-019) SHALL, on Linux, when it and the editor both draw with Vulkan on the same GPU and driver and the editor offers shared Vulkan memory, draw each frame into a texture whose memory the editor imports, without a copy, and say that a frame is ready only after its GPU has finished it. It SHALL never draw into, or free, such a texture while the editor shows it or may still read it. It SHALL make its frames through a file (ADR-0103) in every other case, and for the rest of that Play once a shared set failed or was refused. Nothing that it shares SHALL stay open after the transfer of a set is cut off, or after the set is refused or replaced.

## Rationale

ADR-0076 decided that on Linux the frames are textures of Vulkan memory that both processes share, passed as file descriptors, behind the interface of step 2, with frames through a file as the fallback. On macOS the same step took the copy and the read back away. On the M5 the editor's `show` of a frame went from 2.23 to 2.31 ms (median) through a file to 0.05 to 0.06 ms with IOSurfaces, at 120 frames a second (ADR-0137, "Measurements"). Nothing has been measured on Linux. ADR-0103 measured frames through a file on the M5 only.

`wgpu` 31 has no API for memory shared between processes. It imports a texture with `wgpu_hal::vulkan::Device::texture_from_raw` or `texture_from_dmabuf_fd`, but the exporting side is code of Vulkan outside `wgpu`, which `wgpu` does not test (ADR-0076, "What `wgpu` 31 offers"). Vulkan imports memory only on the device and driver that exported it, which name themselves by a device UUID and a driver UUID. Two processes order nothing between their GPUs (ADR-0076, "Synchronising").

## Acceptance criteria

1. **When memory is shared.** The game draws into shared Vulkan memory only when all of the following hold:
   - the editor offered it before the first size (`Stores`), with a device UUID and a driver UUID;
   - the game draws with Vulkan;
   - its GPU reports both UUIDs, and they equal those that the editor named;
   - its GPU supports exporting the memory.

   Otherwise its frames go through a file. A software driver is treated like any other: it shares when it meets these conditions. The tests say which path ran.
2. **A set.** A shared set has five slots, as on macOS (ADR-0137, "The ring"), of `FRAME_FORMAT` and the size that the editor said. The game sends the file descriptors of a set before it names the set in `Frames`. A frame drawn by the game's process arrives in the editor's texture with the same pixels, on every slot.
3. **Synchronising.** The game says `Frame` only after its GPU finished the frame. It never draws into a slot that it handed over and the editor did not return (`Taken`). A frame that the editor shows in place (`Shown`) counts as shown, and the game has at most three frames that are not yet shown (REQ-CORE-019, criterion 5).
4. **A new size.** A new size makes a new set while frames of the set before may still be queued, shown, or read by the editor's GPU.
   - The game frees no texture of the set before until the editor has returned (`Taken`) or closed each of its slots.
   - The game frees them once the editor has, even when the replies come after the new set's first frame.
   - A late `Shown` of a set that is no longer the last makes that frame shown. It no longer counts among the three that are not yet shown, but its slot stays the editor's until `Taken`, or until the editor closes it once its GPU no longer reads it.
   - A late `Taken` frees that slot and nothing else.
5. **The view of a frame.** Each `Frame` carries the `CameraView` of the camera that drew it, and the drawn world matrices of the entities that the last `Watch` named, with those of their parents (`FrameView`, REQ-CORE-027). This holds in shared memory and through a file alike. A frame and its view stay paired across a new size and across a fallback to a file.
6. **The key and the process.** The descriptors go over a connection that only the user can open, and its name or path does not show the key. The editor imports them only from the game that it started for this Play, announced with the key of the channel (REQ-CORE-019, criterion 8). Two cases are refused separately:
   - a sender with another key;
   - another process that has the right key.

   In both, nothing is imported, and the editor sends nothing back that names or carries a resource.
7. **The fallback.** The game makes its frames through a file in each of these cases:
   - the editor offers only a file, or names no UUIDs;
   - the editor names another GPU or driver;
   - the game draws with another backend;
   - the memory or its export cannot be made;
   - the descriptors cannot be sent;
   - the editor refused the set (`Refused`).

   A `Refused` of a shared set that is no longer the last one counts as a refusal too. After any of these, every later set of that Play goes through a file, after any number of new sizes, and the Viewport keeps receiving frames. The log has one line that names the reason.
8. **Cleanup.** At each end, nothing of a set stays open after any of the following:
   - the transfer of its descriptors fails or is cut off partway;
   - the descriptors arrived but the set was never named, because the game ended or the channel closed;
   - the set was refused;
   - the set was replaced and its slots returned;
   - the editor closed the channel, or the game ended.

   No file of the connection is left behind. The editor keeps running through each case.
9. **Nothing else changes.** Frames through a file are unchanged. The frames of macOS (REQ-CORE-020) are unchanged, including how they treat a `Refused` of an older set.

## Verification

The tests are in `crates/vibe-engine/src/editor_channel/vulkan_tests.rs` and its modules, beside `surface_tests.rs`, and in `vulkan_frames/`. They run only on Linux. A second process of the test program is the game, as in `req_core_020_frames_that_a_game_process_draws_arrive_in_the_editors_textures`. Each test that needs memory shared between processes says in its output whether it ran the shared path or the fallback only. It does not pass silently.

| Criterion | Test |
|---|---|
| 1 | Offers with and without UUIDs, with matching and other UUIDs, and a game on another backend |
| 2, 3 | Each slot holds a known colour per frame, compared pixel by pixel in the editor's texture |
| 3 | The pacing tests of REQ-CORE-019 and REQ-CORE-020, criterion 4, with the shared store |
| 4 | A new size while three frames are queued, one is shown and the editor's GPU still reads another. No slot of the set before is drawn into or freed early. All are freed after late replies. A delayed `Shown` of the set before, followed later by its `Taken`, keeps the slot until the `Taken`. |
| 5 | The view that comes with each frame across a new size and a fallback, against the camera that drew it |
| 6 | Another key; another process with the right key. Each is checked for what was imported and what was sent back. |
| 7 | Each case, including a game on the software Vulkan driver beside the editor on the GPU of the machine, a refused set followed by two new sizes, and a `Refused` of a set already replaced |
| 8, game ended | The game's process is ended during the transfer of a set, and again after the transfer and before `Frames`. The test checks that the process has ended. The editor's open descriptors are counted before Play and after each case, in the surviving editor. |
| 8, game alive | A failure of the transfer is injected while the game lives. While the frames then come through a file, the open descriptors of both processes are counted. The game's are compared with its count before the failed set, and the editor's with its count before Play. |
| 9 | The existing tests of REQ-CORE-019 and REQ-CORE-020 |

**Physical tests.** The shared path needs a GPU whose Vulkan driver exports and imports memory. It is run on the RTX 2080 Super under Linux. The separate-process pixel and slot reuse tests ran the shared path on the RTX 2080 Super, as did the editor session and actual Cargo Play checks. On CI, the test output says whether the software driver ran the shared path or the fallback. The shared-memory tests passed with core and synchronisation validation enabled and zero validation messages in both processes. The extended renderer tests emitted shader-layout validation errors, reproduced on the existing file-only path; see ADR-0169. The mixed-driver case ran with an RTX editor and a separate llvmpipe game, comparing every pixel of ten file frames. The case of a game on another API than Vulkan runs on every Linux computer since issue #1264: its device is of the back end of `wgpu` that draws nothing, which only the tests are built with, because the engine has no OpenGL code any more (REQ-CORE-034).

**Timing.** The tests are run with the method of ADR-0137 at 1790 × 1048 on the RTX machine. The shared store and frames through a file alternate, three runs each, and the editor takes a frame 60 and 120 times a second and uncapped. Measured for each run:

- Play to the first picture;
- the editor's `show` of a frame, as median and p95;
- the game's frame as the editor shows them, as mean and p95.

The runs through a file are the baseline. The results, including the repeated blocks and reversed uncapped order, and the load of the machine are in [ADR-0169](../../decisions/ADR-0169-frames-as-shared-vulkan-memory-on-linux.md).

## Notes

The editor's side is REQ-EDITOR-291. Windows is REQ-CORE-030.

Left to G3, in a decision record of step 4 that adds to ADR-0103 and ADR-0137:

- **Slots.** The five slots of criterion 2 against ADR-0076's "ring of three textures". ADR-0137 gave the reason for five on macOS; the record says whether it holds here.
- **The memory and its transport.** Whether the memory is an opaque file descriptor or a dma-buf. How the descriptors travel, since the channel of ADR-0103 is TCP and cannot carry them, and with which rights the connection is made.
- **Synchronising.** How the GPU work of the two processes is ordered beyond waiting for the GPU.
- **The channel.** Its messages and their version.
- **The `unsafe` code**, and how much of it there is.

At G2, a `Refused` of a set that was no longer the last was ignored (`crates/vibe-engine/src/editor_channel/in_editor.rs`). ADR-0169 implements criterion 7 for Vulkan sets, including older ones. Doing the same on macOS would be an amendment of REQ-CORE-020, criterion 7, and is not asked here.

Issue #1008 also adds to the channel: a camera of the editor's for the game's frames. The two do not fix a version number for each other: each pull request takes the next number when it is merged. Criterion 5 keeps whatever view a frame carries paired with it, so it holds for #1008's camera too.

The crates that the code needs, `ash` among them, are in `Cargo.lock` through `wgpu-hal`. Making them dependencies of `vibe-engine` is an issue of its own, as #903 was for macOS.

The Notes of REQ-CORE-020 and the last consequence of ADR-0137 link to this requirement and REQ-CORE-030.
