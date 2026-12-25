# ADR-0169: On Linux the game and editor share Vulkan image memory through opaque file descriptors

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1251 on 2026-12-22 |
| Date | 2026-12-22 |
| Serves | Issue #861 (Linux part), [REQ-CORE-029](../requirements/core/REQ-CORE-029.md), Linux criteria of [REQ-EDITOR-291](../requirements/editor/REQ-EDITOR-291.md), dependencies #1249 |

## Context

[ADR-0076](ADR-0076-play-in-the-viewport.md), step 4, extends the channel of [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md) and the shared frames of [ADR-0137](ADR-0137-frames-as-iosurfaces-on-macos.md) to Linux. The game and the editor have distinct Vulkan instances and devices. On `develop` at 996414b6 the Linux editor offered frames through a file, and Play built a Cargo package, took the executable from its compiler-artifact message and started that executable directly (`game_start.rs`, `game_process.rs`). `Child::id` identifies the game's process.

## Decision

**The memory.** Use `VK_KHR_external_memory_fd` with `OPAQUE_FD`. Both Vulkan devices must report matching nonzero device and driver UUIDs. Check the external image format's export or import capabilities, respectively. A set contains five optimal-tiled images of `FRAME_FORMAT`, with mutable format for the editor's `Rgba8Unorm` view. Each image has its own dedicated allocation. Export its opaque FD, allocation size and memory type index. On the editor's device create an identical image, import that allocation and bind it. `wgpu-hal` takes ownership of the image and dedicated memory through `texture_from_raw`; `wgpu::Device::create_texture_from_hal` wraps it for the renderer. The producer starts undefined and the importer is created after the producer completed the first frame in that slot.

Opaque FD memory fits the requirement of one GPU and driver: the allocation and layout are shared between identical Vulkan images. A dma-buf would require a DRM format modifier, stride and plane layout, plus import/export support for those extensions. Those are needed for interoperation with other devices or APIs. This decision needs the opaque FD extension supported by `wgpu-hal` 31, with no DRM modifier negotiation. Both ends can fail to make the specified images and fall back to a file.

**The five slots.** ADR-0137's reason applies here: at most three frames have not been shown, one is shown, and one that was shown before may still be read by the editor's GPU. A slot in use by either GPU or owed to the editor cannot be drawn into. If all five are in use the game waits. `Shown` counts towards pacing while `Taken` returns ownership. The slot is named by set and slot number, and the `FrameView` belongs to that same frame.

**The descriptors.** TCP on the existing channel cannot transport descriptors. The editor makes a Unix-domain `SOCK_SEQPACKET` listener in a newly created mode 0700 directory under `/tmp`, with a random name independent of the key and a mode 0600 socket. Its short path fits Linux's 108-byte `sun_path`. Before `Frames`, the game connects and sends one record carrying the key, set, dimensions and five allocation descriptions, with five descriptors in `SCM_RIGHTS`. A complete packet has all the descriptors or is refused. The game sends with `MSG_NOSIGNAL`; the editor accepts and receives without blocking, with `MSG_CMSG_CLOEXEC`. It checks `SO_PEERCRED` for the expected spawned game PID and user ID, then the channel key and set number. It refuses truncation, a wrong descriptor count or invalid metadata and closes every delivered descriptor. The descriptor socket returns no resource. The transfer's descriptors have RAII ownership, including on errors. Import consumes each descriptor only after `vkAllocateMemory` succeeds. Closing the listener discards unannounced packets and removes the socket and directory.

**Synchronising.** A producer's first slot use has no external acquire. After drawing into a slot, transition it to the tracked `TextureUses::RESOURCE` layout and release its ownership from the local queue family to `VK_QUEUE_FAMILY_EXTERNAL`. The game sends `Frame` after completion of that submission. The editor acquires from `EXTERNAL` before sampling, in the same shader-read-only layout. When it shows a replacement, it transitions and releases the previous frame and sends `Taken` after the GPU completed the release. The game acquires a returned slot before drawing into it again. The release and acquire have matching old and new layouts. The tracked transition and raw barrier use separate command encoders in one wgpu submission, so wgpu tracks the texture's lifetime through the barrier. GPU completion on the sending side and the message order establish the order between processes, with no shared semaphore. Vulkan requires explicit ownership transfer and completion before acquiring external memory ([Vulkan specification, External Resource Sharing](https://docs.vulkan.org/spec/latest/chapters/resources.html#resources-external-sharing)).

**Replacing a set.** The game retains the previous Vulkan set while any of its submitted work or handed slots remains. A discarded submission is still polled to completion. The editor drops unused imported resources when a set is replaced or refused, holds the displayed frame until another is shown, releases it and fading frames after the corresponding GPU work, and replies with their old set numbers. Old replies cannot return the new set's slots. On failure, a file can replace the displayed shared texture. Any refusal of a Vulkan set, including one already replaced, or an error preparing or submitting a Vulkan slot latches the file fallback for that Play. A failed render graph draw is not handed over by any store, including the file and IOSurface stores. When Play ends, the window releases its displayed game texture and egui binding, including the IOSurface on macOS, after submitting the interface frame that may still name the texture. Wgpu keeps submitted work alive until completion. The old IOSurface refusal semantics of ADR-0137 remain as written.

**The channel.** Version 10 (following version 9 of ADR-0151) adds these store kinds:

| From the editor (before `Size`) | From the game (after the descriptors) |
|---|---|
| `Stores([Vulkan { gpu: { device, driver }, socket }, File])` | `Frames { set, width, height, slots: 5, store: Vulkan { gpu: { device, driver } } }` |

The UUIDs are arrays of 16 bytes, the socket is a path. `Frame`, `FrameView`, `Shown`, `Taken` and `Refused` retain their existing fields. The chosen store sits behind `FrameSender`, `FrameReceiver`, `ChosenSender`, `FrameGpu` and `GameListener`. Windows can later use these points and the set/slot lifecycle with its own adapter identity, handle transport and GPU synchronization. The editor session names no GPU API.

**Dependencies (#1249).** Under the Linux-only dependencies of `vibe-engine`: `ash` 0.38, with default features disabled, and `libc` 0.2.191. Both are already present through the dependencies of the engine, and the only lockfile diff is two edges of `vibe-engine`. Comparing the sets of names and versions in `cargo tree -p vibe-engine --all-features` before and after shows the same packages.

**Unsafe code.** `vulkan_frames/image.rs` owns raw Vulkan images and memory until they are wrapped, and checks their compatibility. `ownership.rs` records Vulkan barriers with HAL guards; `socket.rs` uses the Linux socket calls for ancillary descriptors, verifies credentials and gives ownership to `OwnedFd`. The safe sender and receiver own the lifetimes and completion callbacks. The implementation has 32 unsafe blocks (16 in image allocation and wrapping, one in the ownership commands, and 15 in the descriptor transport). Each unsafe block carries its safety invariant. CONTRIBUTING.md 3.2 lists the folder.

## Measurements

On the RTX 2080 Super (driver 615.78.08), Linux, `dev` profile, measured on 22 December 2026 using the editor session with the actual Cargo-built demo at 1790 × 1048. The 188 fetched content files matched the manifest. Each block began with the build complete and the one-minute load average below 1.5, with a warm-up Play of three frames through the file store. Each measured Play showed 330 frames; the first 30 were left out of the show and frame interval statistics. The uncapped rate took a frame every millisecond. The process of the game was the executable of the Cargo package reported by the editor's `Child::id`; the descriptor receiver accepted its peer credentials. All shared runs actually used Vulkan memory.

The blocks record the 1-, 5- and 15-minute load averages and time used by the desktop's `localsearch-3` indexer, from its CPU tick counters (100 ticks per second). Other agent builds and GPU work were suspended for the measurement window. The indexer remained running.

| Block | Editor rate | Store order | Load before | Load after | Indexer CPU (s) |
|---|---|---|---|---|---:|
| 1 | 60 Hz | F V F V F V | 0.79 / 2.95 / 2.55 | 1.51 / 2.90 / 2.55 | 3.98 |
| 2 | 120 Hz | F V F V F V | 1.39 / 2.86 / 2.54 | 2.83 / 3.06 / 2.62 | 3.61 |
| 3 | Uncapped | F V F V F V | 1.39 / 2.63 / 2.49 | 3.89 / 3.14 / 2.66 | 3.14 |
| 4 | 60 Hz | F V F V F V | 1.38 / 2.55 / 2.49 | 1.39 / 2.43 / 2.45 | 3.04 |
| 5 | 120 Hz | F V F V F V | 1.28 / 2.39 / 2.44 | 3.00 / 2.72 / 2.55 | 3.56 |
| 6 | Uncapped | V F V F V F | 1.28 / 2.28 / 2.40 | 1.79 / 2.34 / 2.42 | 4.07 |

Blocks 4 and 5 repeated blocks 1 and 2 after an interval outlier in the first 60 Hz file run and a runnable-task spike in the 120 Hz block. Block 6 reversed the uncapped order to test the first-measured-file effect. Both repeats and the first results are reported below. F is the file store and V the Vulkan store.

| Block | Pair | Store | 1-minute load at Play | First picture (s) | Show median (ms) | Show p95 (ms) | Frame mean (ms) | Frame p95 (ms) |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 1 | File | 1.44 | 0.843 | 2.994 | 6.206 | 21.114 | 19.921 |
| 1 | 1 | Vulkan | 2.29 | 0.754 | 0.105 | 0.115 | 16.667 | 16.723 |
| 1 | 2 | File | 2.11 | 0.790 | 2.065 | 2.118 | 16.667 | 16.749 |
| 1 | 2 | Vulkan | 2.02 | 0.754 | 0.097 | 0.109 | 16.667 | 16.763 |
| 1 | 3 | File | 1.85 | 0.789 | 2.117 | 2.158 | 16.667 | 16.742 |
| 1 | 3 | Vulkan | 1.79 | 0.754 | 0.099 | 0.111 | 16.667 | 16.731 |
| 2 | 1 | File | 1.52 | 0.752 | 3.788 | 6.507 | 10.279 | 16.585 |
| 2 | 1 | Vulkan | 1.52 | 0.720 | 0.099 | 0.274 | 8.665 | 9.546 |
| 2 | 2 | File | 2.12 | 0.740 | 2.147 | 2.238 | 8.444 | 8.433 |
| 2 | 2 | Vulkan | 2.03 | 0.721 | 0.095 | 0.109 | 8.389 | 8.428 |
| 2 | 3 | File | 1.95 | 0.723 | 2.211 | 5.478 | 8.592 | 10.288 |
| 2 | 3 | Vulkan | 1.95 | 0.963 | 0.096 | 0.112 | 8.445 | 8.430 |
| 3 | 1 | File | 1.39 | 0.742 | 3.421 | 6.320 | 7.322 | 13.905 |
| 3 | 1 | Vulkan | 2.48 | 0.711 | 0.096 | 1.131 | 5.324 | 8.199 |
| 3 | 2 | File | 2.48 | 0.723 | 2.996 | 6.127 | 7.923 | 14.991 |
| 3 | 2 | Vulkan | 3.96 | 0.720 | 0.097 | 0.111 | 5.515 | 7.039 |
| 3 | 3 | File | 3.96 | 0.726 | 2.123 | 2.235 | 6.032 | 9.287 |
| 3 | 3 | Vulkan | 3.89 | 0.713 | 0.098 | 0.112 | 5.412 | 7.003 |
| 4 | 1 | File | 1.38 | 0.792 | 3.180 | 6.700 | 17.169 | 19.499 |
| 4 | 1 | Vulkan | 1.83 | 0.754 | 0.100 | 0.116 | 16.667 | 16.808 |
| 4 | 2 | File | 1.84 | 0.773 | 2.012 | 2.048 | 16.667 | 16.727 |
| 4 | 2 | Vulkan | 1.63 | 0.754 | 0.097 | 0.109 | 16.667 | 16.755 |
| 4 | 3 | File | 1.50 | 0.773 | 2.119 | 2.161 | 16.667 | 16.757 |
| 4 | 3 | Vulkan | 1.46 | 0.754 | 0.096 | 0.107 | 16.667 | 16.747 |
| 5 | 1 | File | 1.28 | 0.859 | 3.354 | 6.688 | 9.029 | 15.368 |
| 5 | 1 | Vulkan | 1.98 | 0.729 | 0.101 | 0.192 | 9.168 | 10.064 |
| 5 | 2 | File | 2.62 | 0.740 | 2.145 | 2.233 | 8.444 | 8.423 |
| 5 | 2 | Vulkan | 2.49 | 0.721 | 0.094 | 0.105 | 8.389 | 8.459 |
| 5 | 3 | File | 2.49 | 0.739 | 2.132 | 2.179 | 8.445 | 8.415 |
| 5 | 3 | Vulkan | 3.17 | 0.729 | 0.093 | 0.107 | 8.445 | 8.398 |
| 6 | 1 | Vulkan | 1.28 | 0.788 | 0.098 | 0.912 | 5.235 | 9.039 |
| 6 | 1 | File | 1.81 | 0.723 | 3.726 | 5.907 | 7.558 | 12.783 |
| 6 | 2 | Vulkan | 1.81 | 0.698 | 0.104 | 1.683 | 5.999 | 9.076 |
| 6 | 2 | File | 1.75 | 0.723 | 2.218 | 3.880 | 6.197 | 10.206 |
| 6 | 3 | Vulkan | 1.69 | 0.747 | 0.098 | 0.117 | 5.486 | 7.004 |
| 6 | 3 | File | 1.69 | 0.781 | 2.215 | 2.323 | 6.041 | 9.374 |

**Order effect.** The first measured file run of each file-first block has a consistently higher median show cost (2.994, 3.788, 3.421, 3.180, 3.354 ms). The first measured file run of the Vulkan-first block also has a higher median (3.726 ms), even though it runs second. Later file medians range from 2.012 to 2.996 ms. The observations indicate a first-measured-file effect, so the first-pair values are retained and not attributed to random interference. The indexer used CPU in each block. The experiment does not identify the cause of the order effect.

**Show cost.** Across both uncapped orders, each Vulkan show median is 0.096–0.104 ms, while file medians are 2.123–3.726 ms. Even later file medians remain substantially greater than shared show medians. At 60 and 120 Hz the measured shared medians are 0.093–0.105 ms. The frame file upload and the game's readback are absent from this shared path.

**Uncapped frame intervals.** The mean and p95 are lower with Vulkan for each observed uncapped pair in both orders. The file-first means are 6.032–7.923 ms against 5.324–5.515 ms with Vulkan. In Vulkan-first order the means are 6.041–7.558 ms through a file and 5.235–5.999 ms with Vulkan. These are measurements of the whole demo and editor pacing on this machine, including the order effect. At 60 and 120 Hz the editor's fixed rate often sets the displayed interval. First-picture times overlap between the stores.

## Verification on Linux

The RTX tests compared every pixel on all five slots and their reuse in a second process. The old-set tests retain submitted work and handed slots across resize, pair the views and late replies with their set, and latch fallback after an older refusal. The actual shared store is filled with three queued frames, one shown and one read by the editor GPU, with different colours; a late Shown restores pacing while the old slot stays held until Taken. A failed render draw announces no frame. The descriptor tests cover authentication of the key and peer PID separately, truncation, unannounced records, game death during and after transport, and exported descriptor cleanup when a send fails while the game remains alive. The editor tests exercise showing and resizing, a missing descriptor record, a failure after successful acquisition of a frame, and the descriptor count after three Plays ending by Stop, crash and refusal. They also exercise the real ViewportTarget and painter binding after Stop or crash, including the deferred GPU lifetime of the last texture. A real editor session ends its game at both descriptor-transfer boundaries. During an injected send failure in an engine game, file frames continue to arrive: the surviving editor had 48 descriptors before Play and 54 during file Play, and the game had 34 at the start of the store and 35 during file Play. The failed transfer and the ordinary file-store control had the same counts, and the editor returned to 48 after Stop. The game logged one fallback reason. Actual Cargo Play of the demo accepted the PID of the executable spawned by the editor and used shared Vulkan memory. Existing REQ-CORE-019, REQ-CORE-020 pacing and REQ-CORE-027 tests and the editor's REQ-EDITOR-001 and REQ-EDITOR-250 tests passed on Linux.

The mixed-driver case of criterion 7 ran with NVIDIA 615.78.08 and Mesa 26.2.5 (llvmpipe, LLVM 23.1.3). The hardware editor offered Vulkan sharing. A separate software Vulkan game received the offer, found an incompatible device, announced the file store and drew ten differently coloured frames. Every pixel of each frame matched on the editor's RTX. With both ICDs available and no adapter or backend override, the default renderer selected the RTX in both processes, and the real Cargo Play selected the RTX in the editor and used shared memory with the game. With only the software ICD selected, the focused REQ-CORE-029 and REQ-EDITOR-291 tests exercised the shared Vulkan path on llvmpipe; the deliberately failed transfer continued through files.

The Khronos validation layer 1.4.363.0 ran on the RTX with core and synchronization validation enabled (`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`, `VK_VALIDATION_VALIDATE_SYNC=1`). A separate probe recorded two consecutive `vkCmdFillBuffer` writes with no barrier and produced `SYNC-HAZARD-WRITE-AFTER-WRITE`, confirming synchronization validation was active. All REQ-CORE-029 tests exercised on the RTX passed with zero validation messages, including the two-process pixel test and old-set lifetime and pacing tests. The layer output of both processes was collected through an inherited pipe. The Vulkan loader reported that the environment variable added the validation layer and reported that `vkGetDeviceProcAddr` was absent from the Mesa device-selection layer.

The extended editor tests, including actual Cargo Play, passed their assertions but emitted 274 validation errors (43 distinct full messages), all `VUID-StandaloneSpirv-None-10684` from `vkCreateShaderModule` concerning invalid explicit `Offset` or `ArrayStride` layout decorations for Function, Workgroup or Private storage. There were no synchronization hazards. The existing file-only REQ-CORE-019 full-render test reproduced 21 errors of the same VUID with no shared memory offered. The full editor validation run therefore still has messages; the shared-memory tests had none. Validation was enabled throughout, with no error filters.

Deliberately breaking late Shown, the three-frame pacing limit, retention of old sets, failed-draw suppression, ViewportTarget cleanup, exported FD cleanup, the single fallback log, socket-directory cleanup, or redrawing reused slots makes its corresponding test fail. Changing the first colour drawn by the software game also fails the mixed-driver pixel test. The other-backend case of criteria 1 and 7 was not run because OpenGL device creation failed with `Parent device is lost`. macOS verification (REQ-EDITOR-291 criterion 9) was not run on the M5.

## Consequences

- Linux Vulkan can display the game's frames in place when the device and driver support the memory and the transfer succeeds. The frame file remains the fallback.
- The game and editor still have separate processes, devices and ownership bookkeeping. Each image's allocation remains live while a GPU or the other process may use it.
- Separate-process frame tests passed on the RTX. Physical Vulkan synchronization validation passed for the shared-memory tests; the extended renderer validation still reports shader layout errors. Windows follows as REQ-CORE-030.
