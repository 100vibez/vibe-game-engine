# ADR-0137: On macOS the game draws its frames into IOSurfaces that the editor shows in place; their Mach ports go through a service of the bootstrap server

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25. Built with #899, the pull request that added this record |
| Date | 2026-12-15 |
| Serves | Issue #860, step 3 of [ADR-0076](ADR-0076-play-in-the-viewport.md), and issue #903, the dependencies in `Cargo.lock`. Adds to [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md) |

## Context

ADR-0076 decided that on macOS the game renders into a ring of IOSurfaces that the editor shows in the Viewport, passed by Mach port or XPC and not by the deprecated global id, behind the interface of the frames of step 2, with frames through a file as the fallback; and that the game says that a frame is done once its GPU work for it is done, and the editor says which frame it no longer reads.

What exists, checked on `develop` at 544460fd:

- The channel of ADR-0103, version 1: the game makes its frames with `FileFrameSender` (`crates/vibe-engine/src/editor_channel/file_frames/`), the editor opens them with the free function `open_receiver`. The editor returns each frame with `Taken` as soon as it showed it: `FileFrameReceiver::show` copies the frame into a texture of its own.
- The pacing of #887 (`crates/vibe-engine/src/editor_channel/in_editor.rs`): the game draws into a slot that the editor does not have, and starts a frame only while fewer than three of its frames are read back or wait for the editor.
- `wgpu` 31: `wgpu_hal::metal::Device::texture_from_raw` takes a `Retained<ProtocolObject<dyn MTLTexture>>` of `objc2` and an `MTLTextureType` of `objc2-metal`; `wgpu::Device::create_texture_from_hal` wraps the result. `wgpu::hal` is public in `wgpu`; `wgpu-hal` does not re-export `objc2` or `objc2-metal`.
- `objc2` 0.6.5, `objc2-core-foundation`, `objc2-io-surface` and `objc2-metal` 0.3.2 are in `Cargo.lock` through `wgpu-hal`, and `mach2` 0.6.0, which declares the functions of Mach and of the bootstrap server, through `cpal`. A dependency of `vibe-engine` on them adds lines to its entry in `Cargo.lock`, and no package; a change of `Cargo.lock` has an issue of its own (CLAUDE.md), here #903.

## Options considered

### How the Mach ports reach the editor

1. **A Mach message to a service of the bootstrap server.** The editor registers a receive right under a name with `bootstrap_check_in`, as a process of a shipped browser does for its child processes; the game looks the name up with `bootstrap_look_up` and sends one message that moves a send right of each surface's port (`IOSurfaceCreateMachPort`). The editor opens each with `IOSurfaceLookupFromMachPort`. Functions of the system's C library, no crate.
2. **XPC.** A listener of `libxpc` and a connection to it; the surfaces go as XPC objects (`IOSurfaceCreateXPCObject`). It needs blocks of Objective-C for the handlers (`block2`, in `Cargo.lock` through `wgpu-hal` only) and a run of the XPC queue in both processes.
3. **The global id** (`kIOSurfaceIsGlobal`, `IOSurfaceLookup`), as the prototype of ADR-0076 did: deprecated as insecure, refused by ADR-0076.

### How the code reaches Metal and IOSurface

1. **The crates `objc2`, `objc2-core-foundation`, `objc2-io-surface`, `objc2-metal` and `mach2`** as dependencies of `vibe-engine` on macOS: typed wrappers, the types of `texture_from_raw` by name, and `unsafe` only where the crates mark a call so. Five lines in the entry of `vibe-engine` in `Cargo.lock`.
2. **Declarations of the C functions of the system**, in the crate: IOSurface, Core Foundation, Mach and the runtime of Objective-C (`objc_msgSend` with the type of each method), and the types of `objc2` that `texture_from_raw` takes reached by inference, as the pointer and the number that they are. No change of `Cargo.lock`, but about 30 foreign functions and twice the `unsafe` code. The first form of the pull request did this.

### How the editor gives a frame back

1. **When it no longer reads it.** The editor reads the frame in place until it shows the next, and its GPU may still read it after that; so it says `Shown` when it shows a frame, which then counts as shown for the pacing and keeps its slot, and `Taken` once the GPU has finished the editor's frames that read it (`Queue::on_submitted_work_done`, registered when the next frame is shown).
2. **At once, as with the file.** The game would draw into a surface that the editor's GPU still reads: torn or mixed pictures.
3. **A copy in the editor** into a texture of its own, then `Taken` at once: the copy that this step is to take away.

### How the game and the editor agree on the store

1. **The editor says which kinds it can open** (`Stores`), before the first size: frames through a file always, and IOSurfaces with the registry id of its GPU (`MTLDevice.registryID`, the same in every process) and the name of its service. The game makes IOSurfaces when they are offered and it draws on that GPU, and frames through a file otherwise, or after any error. When the editor cannot open or show the surfaces, it says `Refused` and the game makes its next set in a file.
2. **The game offers, the editor accepts or refuses** each set: a round trip before every first frame of a size.

## Decision

Option 1 in each.

**The ring.** A set of IOSurfaces has five slots (`SLOTS`): up to three frames that the editor has not shown, as the pacing of ADR-0103 allows, the frame that the editor shows, and the one before, which the editor's GPU may still read. Each surface is 8 bits of red, green, blue and alpha (`'RGBA'`), rows aligned by `IOSurfaceAlignProperty`. The game wraps each as an `MTLTexture` of its device (`newTextureWithDescriptor:iosurface:plane:`, usage render target), the editor as one of its own (usage shader read and pixel format view, for the `Rgba8Unorm` view that egui reads); both are `FRAME_FORMAT`, `Rgba8UnormSrgb`. The contents count as defined (`create_texture_from_hal` with `cleared`): the game's frame, or new memory of the system, which is zero.

**The service.** The editor registers its service when the game says hello, under `vibe-engine.frames.<pid of the editor>.<FNV-1a of the key of the channel>`: a new name for each Play, made from the key without showing it, as the names of the bootstrap server can be listed and the key lets a program speak for the game. The message carries the number of the set and the key; the editor drops a message with another key or of another set. Dropping the editor's end gives the receive right up, and the name with it.

**Synchronising** (ADR-0076, "Synchronising"). The game says `Frame` only after its GPU finished the frame: after the frame's work it submits nothing and registers `on_submitted_work_done`, and polls the device, waiting for the oldest frame only when it may not start another. The editor says `Shown` when it shows a frame in place, and `Taken` when its GPU finished the frames that read it. The game never draws into a slot that it handed over and that the editor did not return.

**The pacing** of #887 holds: a frame that the editor shows (`Shown`) is shown, and its slot is the editor's until `Taken`; the game starts a frame only while fewer than three of its frames are drawn by the GPU or wait for the editor, into a slot that is neither.

**The channel**, version 2 (`CHANNEL_VERSION`):

| From the editor (`ToGame`) | From the game (`ToEditor`) |
|---|---|
| `{"Stores":[{"Surface":{"gpu":4294968593,"service":"vibe-engine.frames.512.9c…"}},"File"]}`: the kinds of frames that the editor can open, once, before the first size | `{"Frames":{…,"slots":5,"store":{"Surface":{"gpu":4294968593}}}}`: a set of IOSurfaces of that GPU |
| `{"Shown":{"set":1,"slot":2}}`: the editor shows the frame in place | |
| `{"Refused":{"set":1}}`: the editor cannot open the frames of the set; the next set is in a file | |

A game of version 1 is refused by the version, as ADR-0103 says. Frames through a file are unchanged, and are what the game makes without `Stores`.

**The fallback** is frames through a file: on every other system, when the editor's GPU is not Metal, when the game draws on another GPU than the editor's, when the service cannot be registered or looked up, when a surface or its texture cannot be made, and when the editor cannot open or show the surfaces.

**The interface.** `FrameSender` gets `offered` and `refused`, `FrameReceiver` gets `returned` and `close`; the game's `ChosenSender` picks the sender of each set. The editor's end: `GameListener::stores` gives the kinds that it can open on a GPU, `GameListener::open_receiver` opens a set (in place of the free function `open_receiver`), and `FrameGpu` names the GPU without the session naming `wgpu` (REQ-EDITOR-001). The session's names: `set_game_gpu`, which the window calls with its GPU, and `game_frames_shared`.

**The code** is in `crates/vibe-engine/src/editor_channel/surface_frames/`, only on macOS: `surface.rs` (IOSurface and Core Foundation), `mach.rs` (the service, the message), `metal.rs` (the textures). Each `unsafe` block is small and says what holds.

**The dependencies** (issue #903), under `[target.'cfg(target_os = "macos")'.dependencies]` of `vibe-engine`, at the versions in `Cargo.lock` and with the features that the code needs: `mach2` 0.6.0; `objc2` 0.6.5 (`std`); `objc2-core-foundation` 0.3.2 (`CFDictionary`, `CFNumber`, `CFString`); `objc2-io-surface` 0.3.2 (`IOSurfaceRef`, `objc2`, `objc2-core-foundation`); `objc2-metal` 0.3.2 (`MTLDevice`, `MTLPixelFormat`, `MTLResource`, `MTLTexture`). `cargo tree` shows no new package, and `Cargo.lock` changes only in the list of the dependencies of `vibe-engine`. Two features would have added an edge to the entry of another crate, so the code does without them:

- `objc2-metal/objc2-io-surface`, which has `newTextureWithDescriptor:iosurface:plane:`: the message is sent with `objc2::msg_send!`, with the types of the crates.
- `objc2-io-surface/libc`, which has `IOSurfaceCreateMachPort` and `IOSurfaceLookupFromMachPort`: the two functions are declared, with the crate's `IOSurfaceRef`.

## Measurements

On the M5 (10 cores), `dev` profile as Play builds it, the demo's Courtyard with its fetched content, at 1790 × 1048, with the method of ADR-0103 (#887): the editor's session on the editor's GPU device plays the demo and takes a frame at a fixed rate, 300 to 360 frames each, the first 30 left out. Each line alternates the two stores, three runs each. The machine was **not quiet**: other sessions built and tested at the same time; the load average of each block is given.

| The editor takes a frame | Load | Play to the first picture | The editor's `show` of a frame, median (p95) | The game's frame as the editor shows them: mean (p95) |
|---|---|---|---|---|
| 120 times a second, through a file | 6.9 to 8.1 | 0.72, 0.74, 0.88 s | 2.23 to 2.31 ms (4.1 to 4.9) | 10.18 to 10.78 ms (17.5 to 18.2) |
| 120 times a second, IOSurfaces | 6.4 to 7.5 | 0.73, 0.74, 0.75 s | 0.05 to 0.06 ms (0.09) | 10.13 to 10.66 ms (16.7 to 17.0) |
| 60 times a second, through a file | 4.6 to 6.0 | 0.74, 0.77, 0.79 s | 1.71 to 1.90 ms (1.9 to 6.6) | 16.66 to 18.13 ms (19.8 to 33.5) |
| 60 times a second, IOSurfaces | 4.6 to 5.7 | 0.74, 0.76, 0.99 s | 0.07 to 0.13 ms (0.09 to 1.8) | 16.66 to 16.67 ms (20.3) |
| Uncapped (every millisecond), through a file | 7.8 to 18.3 | 1.00, 1.02, 1.11 s | 3.96 to 4.51 ms (7.6 to 9.4) | 13.13 to 17.69 ms (19.2 to 39.8) |
| Uncapped (every millisecond), IOSurfaces | 11.8 to 18.6 | 0.91, 1.01, 1.10 s | 0.13 to 0.15 ms (0.4 to 2.9) | 12.83 to 14.51 ms (16.9 to 30.4) |

The same runs without the fetched content, at a load of 5.5 to 11.9, gave the same picture: Play to the first picture 0.65 to 0.84 s through a file and 0.67 to 0.79 s with IOSurfaces; `show` 1.94 to 2.34 ms against 0.05 to 0.09 ms; at 60 times a second 16.66 to 17.83 ms against 16.67 to 18.90 ms (mean), uncapped 8.78 to 9.07 ms (p95 11.6 to 12.2) against 8.69 to 9.00 ms (p95 9.1 to 10.0).

**The per-frame copy is gone.** With frames through a file the editor read each frame from the file and uploaded it, 2.0 to 2.3 ms a frame (median), and the game's GPU copied each frame into a buffer and a thread of the game wrote it into the file, 1.0 ms at this size (ADR-0103). With IOSurfaces the editor's `show` takes 0.05 to 0.15 ms (median: the frame is already a texture of its GPU; the time is that of the call and of an empty submission), and the game submits no copy.

**The game's frame time** hardly changes: it is bound by drawing the demo, about 10 ms a frame with its content, and the readback of the file store already ran beside the next frame (#887). With IOSurfaces the frames come more evenly: the 95th percentile is lower at each rate, and at 60 times a second no run missed frames, where one run through a file did. Play to the first picture is the same: the start of the process and the first frame of the renderer take it (ADR-0103).

**In the editor's window**, the same comparison by eye and by a trace of the frames shown, at a load average of 10 to 17: 38.7 and 33.3 frames of the game shown a second with IOSurfaces, 33.7 and 30.8 through a file, with the editor at 57 to 60 frames a second. The game in its own window could not be timed at 60 Hz: on this machine it opened on the built-in display, which refreshes at 120 Hz, where it showed a frame every 12.6 to 12.7 ms (mean, at a load of 4 to 6), a frame of about 9 ms missing every other refresh.

## Consequences

- Five crates that `Cargo.lock` has already become dependencies of `vibe-engine` on macOS; no new package. An upgrade of `wgpu` that moves `wgpu-hal` to other versions of them moves these too, at the same time: `texture_from_raw` takes their types.
- About 780 lines of macOS code in `vibe-engine`, with 23 places of `unsafe` (blocks, the two `unsafe impl` of `Surface` and the declaration of two functions), against 47 with the declarations of option 2; CONTRIBUTING.md 3.2 lists the folder.
- The editor holds five surfaces of the game's size, and the game five; at 1790 × 1048 that is 7.5 MB each, as the four buffers of the file store and its texture were.
- Step 4 adds [REQ-CORE-029](../requirements/core/REQ-CORE-029.md) on Linux and [REQ-CORE-030](../requirements/core/REQ-CORE-030.md) on Windows.
