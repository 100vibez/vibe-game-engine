# ADR-0076: Play shows the game in the Viewport through a texture that the game's process shares, and starts the built program

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-15, with the recommendations below. Step 1 is built (#815); steps 2 to 5 are #859 to #862. Step 3 is [ADR-0137](ADR-0137-frames-as-iosurfaces-on-macos.md); how step 5 watches and builds is [ADR-0114](ADR-0114-the-build-in-the-background.md) |
| Date | 2026-12-15 |
| Serves | Issue #796 (study). Changes ADR-0028, decision 4 ("The game shows itself in a window of its own at first"), and ADR-0033, "The command" |

## Context

[ADR-0028](ADR-0028-game-types-in-the-editor.md) and [ADR-0033](ADR-0033-play-starts-the-program-of-the-game.md) decided that Play starts the game's own program on the open scene, and [ADR-0042](ADR-0042-play-and-build-show-their-progress.md) that the editor shows the progress until the game says that it shows its first picture. Both left open whether the picture is shown inside the editor. A review of the editor found that this is what most hurts it next to shipped editors: the game runs in a window of its own, the Viewport only gets the frame of play mode (REQ-EDITOR-102), and pressing Play was felt to take 8 to 14 seconds.

What exists, checked on `develop` at b905104f:

- Play (`crates/vibe-editor/src/session/game.rs`) runs the program twice: first with `VIBE_WRITE_COMPONENT_TYPES`, which writes `Components.vtypes` and ends, then with `VIBE_START_SCENE` and `VIBE_REPORT_SHOWN`. For a Cargo package each run is `cargo run --package <package> -- <project>` (`crates/vibe-editor/src/game_process.rs`), in the `dev` profile. The program's input is closed (`Stdio::null`); its two outputs are read on two threads.
- The game owns its window and its swapchain (`crates/vibe-core/src/window_loop.rs`, `crates/vibe-engine/src/render/setup.rs`). It has no way to draw into anything else, and it takes input only from its window.
- The Viewport is a texture that the editor draws with the engine's renderer and gives to egui (`crates/vibe-editor/src/window/viewport_target.rs`). A texture made from another one, with the same format, is shown the same way.
- `wgpu` is 31.0.1 (`Cargo.lock`).

### Measurements

On the M5 (10 cores), `dev` profile, the demo (`demo/project`, scene `Courtyard`) already built. The machine was shared with other sessions that compiled and ran their own copies of the demo: the load average was between 50 and 300 during the runs, and it is given with each number. The scripts, their logs and the prototype below are kept outside this repository, with the study of issue #796. A run is timed from the start of the first command to the line `VIBE_REPORT_SHOWN` waits for.

**Play when nothing has to be built.**

| How the program is started | Types run | Play run, to the first picture | Play in all | Load |
|---|---|---|---|---|
| `cargo run`, as today, project without its fetched content | 0.67–1.06 s | 0.93–1.33 s | 1.75–2.40 s (3 runs) | 130–140 |
| `cargo run`, as today, the demo with its content | 1.20–1.33 s | 2.21–2.72 s | 3.42–4.05 s (3 of 5 runs; one built 99 units first, one is among the slow runs below) | 200 |
| the built program, project without its content | 11–31 ms | 0.39–0.43 s | 0.40–0.46 s (3 runs) | 120 |
| the built program, the demo with its content | 13–27 ms | 1.09–1.24 s | 1.10–1.27 s (4 of 5 runs; one is among the slow runs below) | 200 |
| the built program, the demo with its content | — | 0.54 s | — (1 run) | 50 |

- Cargo's check that nothing has to be built takes 0.2 to 0.9 seconds before each of the two runs, by the time at which Cargo writes `Running`. Two runs pay it twice.
- Where the 0.54 seconds of the built program go, from its log: the process to `main` and the plugins 14 ms; the window 170 ms; the scene, 55 entities, 30 ms; the renderer 25 ms; the first frame, with the table of the BRDF and the pipelines, 300 ms. The textures and models arrive after the first picture: the first frame is drawn without them, frame 10 has the textures and frame 20 the models, so the full picture is about 0.2 seconds later.
- A program that was just linked starts about half a second later once: 1.95 s to the first picture in the first run after a link of the game, against 1.21 to 1.50 s before and after, at a load of 170 to 180; its log starts 0.57 s after the start, against 0.01 to 0.03 s.
- In 3 of the 22 runs the first picture took 22 to 35 seconds, all of it between the renderer's start and its first picture, while other sessions ran up to ten copies of the demo on the same GPU. It was not seen when the machine was quieter, and its cause is not established.

**Play after a change.** Time of `cargo build -p vibe-demo` after one function was added to one crate:

| Changed crate | Units compiled | Time |
|---|---|---|
| the game, `demo/game` | 1, and the link | 0.6 s |
| `vibe-engine` | 2 | 4.5 s |
| `vibe-renderer` | 4 | 17.0 s; 7.5 s for the change back |
| the workspace's dependencies, after an upgrade of the ECS library | 99 | 360 s |
| nothing built yet | 392 | 11 min 33 s, at a load of 300 |

The 8 to 14 seconds of the review fit a change in one of the engine's crates between two Plays, as when `develop` moved, and not a Play with nothing to build. A build of the editor and a build of the demo in the same target folder do not undo each other: after the editor's build, which compiled 149 units with its own features, the demo's build compiled nothing, and the editor's again nothing. A program started by `cargo run` (with the variables that Cargo gives it) does not make Cargo build the game again either.

**A texture shared between two processes.** A throwaway prototype on macOS: a "game" process renders 1920×1080 frames at 120 Hz into three IOSurfaces, each wrapped as a `wgpu` texture, and writes a line on its output when a frame is done; an "editor" process opens the same IOSurfaces by their id, wraps them as `wgpu` textures on its own device, and shows the newest one in an egui panel. It worked on the first try, at a load of about 150:

| What | Time |
|---|---|
| A frame drawn into an IOSurface texture, against the game's own texture (submit and wait) | 0.476 ms against 0.486 ms: no difference |
| The same frame drawn into the game's own texture and copied into an IOSurface | 0.747 ms: the copy costs about 0.26 ms |
| The same frame read back to the CPU, for frames through shared memory | 1.17 ms, and 2.75 ms to upload it into a texture of the editor |
| The game's line "frame done" to the editor's thread | median 0.02 ms, p95 0.19 ms |
| The frame done to the editor's next frame that draws it | median 5.7 ms, p95 6.6 ms, at the editor's 120 Hz |
| Distinct frames of the game shown, of those made | 1,353 of 1,493 |

The editor shows the game's frame on its next frame: the same latency as the editor's own Viewport, at most one refresh more than a window of the game's own. Frames through shared memory cost about 4 ms of GPU round trips and two copies of 8 MB for each 1080p frame, four times as much at 4K, and add a frame of latency.

### What `wgpu` 31 offers

`wgpu` has no API for a texture shared between processes. It can wrap a texture of the backend that the caller made (`Device::create_texture_from_hal`, unsafe), and each backend can import:

- **Metal (macOS).** `wgpu_hal::metal::Device::texture_from_raw` takes an `MTLTexture`; `MTLDevice::newTextureWithDescriptor:iosurface:plane:` makes one over an IOSurface, in both processes. The IOSurface is created with `IOSurfaceCreate`; the other process opens it by a Mach port (`IOSurfaceCreateMachPort`, `IOSurfaceLookupFromMachPort`) or an XPC object. The prototype opened it by its global id (`kIOSurfaceIsGlobal`, `IOSurfaceLookup`), which works but is deprecated as insecure. The crates `objc2-metal` and `objc2-io-surface` are in `Cargo.lock` already, through `wgpu-hal`.
- **DirectX 12 (Windows).** `wgpu_hal::dx12::Device::texture_from_raw` takes an `ID3D12Resource`, which the other process gets from a shared NT handle (`ID3D12Device::CreateSharedHandle`, `OpenSharedHandle`) of a resource made with `D3D12_HEAP_FLAG_SHARED`. The Vulkan backend can import the same handle (`texture_from_shared_handle`, with `VK_KHR_external_memory_win32`).
- **Vulkan (Linux).** `wgpu_hal::vulkan::Device::texture_from_dmabuf_fd` imports a single-plane dma-buf (`VK_EXT_external_memory_dma_buf` and `VK_EXT_image_drm_format_modifier`); `texture_from_raw` wraps an image whose memory was imported otherwise, such as an opaque file descriptor (`VK_KHR_external_memory_fd`). The descriptor goes to the other process over a Unix socket (`SCM_RIGHTS`).

On every system the exporting side, the shareable texture and its handle, is code of the backend's API outside `wgpu`, and both processes must use the same GPU. `wgpu` does not order work across processes: the editor must not read a texture that the game still draws into. The prototype waited for the GPU before it said that a frame was done; a shared event or fence of the backend, or a ring of three textures with a message when one is done and when it is free again, avoids the wait.

### Running the game in the editor's process

The editor would load the game as a dynamic library and run it in a world of its own. What it costs, in Rust:

- A panic that is not caught, an abort, a stack overflow or a bad pointer of the game ends the editor with the user's unsaved scenes.
- Rust has no stable ABI ([type layout](https://doc.rust-lang.org/reference/type-layout.html)). The library and the editor must be built by the same compiler with the same flags and the same versions and features of every crate whose types cross between them; the engine's crates would have to be one dynamic library for both, built with `-C prefer-dynamic`, so that the game's `vibe-engine` is the editor's.
- macOS never unloads a library that has thread-local variables or Objective-C classes (`dlclose(3)`). The standard library has thread-local variables, so a reload loads another copy beside the old one, with its own statics. A function pointer or trait object that points into an unloaded library crashes when it is called.
- Statics are per copy: the logger, the allocator's state, the GPU instance and the registry of components.
- Patching the running code through a table of functions avoids unloading, but a change of the layout of a type crashes, and the projects that do it call it experimental.

## Options considered

### 1. How the picture of the game reaches the Viewport

1. **A texture shared between the processes.** The game renders into textures that the editor owns or opens, at the size of the Viewport; the editor shows the newest one where it shows its own picture. No copy, no latency beyond the editor's next frame, and egui draws over it as over the editor's picture: the frame of play mode, the statistics, menus and toasts. Code per system: IOSurface on macOS, a shared NT handle on Windows, a dma-buf or a file descriptor of Vulkan on Linux, each unsafe and outside what `wgpu` tests.
2. **Frames through shared memory.** The game reads each frame back, writes it into memory that both processes map, and the editor uploads it. The same on every system and with every GPU, also two different GPUs or a software driver; about 4 ms of GPU work and 16 MB of copies per 1080p frame, and a frame more of latency.
3. **The game's native window inside the editor's window.** On Windows and X11 the game's window becomes a child of the editor's; on macOS a private API of Core Animation hosts the game's layer in the editor's view by the id of its context; Wayland needs a compositor inside the editor. No copy, but egui cannot draw over a native child, focus and keys are split between two windows, and the macOS way is a private API that can change with any release.
4. **The game in the editor's process,** as a dynamic library. The picture is a texture of the same device. The risks above: a crash of the game is a crash of the editor, no stable ABI, no unloading on macOS.
5. **The game's window as today, placed over the Viewport,** without a frame, following the editor's window. Little code; it is still another window to the system, which can show it on another desktop, behind the editor or in front of a dialog.

### 2. How input reaches the game

1. **The editor sends the Viewport's input to the game** over a channel of its own: keys, buttons, the pointer's position in the Viewport, the wheel, the focus and the size, in the form of the engine's input events. The game's input crate reads them as it reads its window's. While the game has the focus the Viewport hides and confines the pointer when the game asks; A key that the game cannot take, set in the editor's preferences, gives the pointer back to the editor.
2. **The game reads the system's input itself**, for a window that it does not have. Not possible without a window on macOS and Wayland.

### 3. How the game knows that it renders for the editor

1. **An environment variable,** as `VIBE_START_SCENE`: it names the channel to the editor. `Game` then makes no window, renders into the shared textures and reads its input from the channel. A shipped game is not started with it.
2. **An argument.** The arguments belong to the game (ADR-0028).

### 4. How Play starts in about a second

1. **Cargo builds, the editor starts the program.** The editor runs `cargo build` with Cargo's JSON messages and its progress line (ADR-0042), takes the path of the program from the message `compiler-artifact` (`executable`), and starts the program itself. One check of Cargo per Play in place of two, about 0.5 s less with nothing to build.
2. **The types run only when the program changed.** The editor keeps, in `.vibe/`, the size and time of the program that wrote `Components.vtypes`, and skips that run when they match. 0.7 to 1.3 s less with `cargo run`, 11 to 30 ms with the built program.
3. **Build in the background.** The editor watches the game's crate and the crates it depends on in the workspace, and runs `cargo build` a second after the last change, at a low priority, so that Play finds the program built. Play after a change in the game then costs what is left of that build; the CPU works while the user writes code.
4. **Keep the game running.** The program is started when the project opens, waits without a window, and Play only sends it the scene. Play is the time to load the scene; but the program is stale after every change of code, and it holds memory and a GPU device the whole time.
5. **As today**, two `cargo run`.

## Decision

Option 1 for the picture, with option 2 behind the same interface; option 1 for input; option 1 for how the game knows; options 1, 2 and 3 for the start. The maintainer accepted these on 2026-12-15 and asked for the points below on input going back to the editor, on the build time and on measuring again.

- **The picture.** The game renders into a ring of three textures that the editor shows in the Viewport, at the Viewport's size and pixel ratio. On macOS they are IOSurfaces, passed by Mach port (the editor registers a name with the system's bootstrap server for the game to look up, or an XPC connection); on Windows shared NT handles of DirectX 12; on Linux file descriptors of Vulkan memory. The same interface has frames through shared memory, the default where the shared texture cannot be made: another GPU, a software driver as in CI, a backend without the import. "Play in a window" stays as a setting of the editor, for a game that needs its own window, such as fullscreen.
- **Synchronising.** The game says on the channel which texture is done once its GPU work for it is done, and the editor says which texture it no longer reads; the game never draws into a texture that the editor may still read. The editor's frame paces the game: the game draws a new frame when the editor has taken the last one, so that no frame is made for nothing.
- **Input and size** go from the editor to the game on the same channel, as decision 2.1. A change of the Viewport's size makes the game make new textures and say so.
- **Input goes back to the editor.** The user can always take the pointer and the keys back from the game: a key that the game cannot take, Shift+F1 by default and set in the preferences; a click outside the Viewport; the editor losing the focus. A click into the Viewport gives them to the game again, and the Viewport shows which of the two has the input.
- **The start.** Cargo builds with its progress and the editor starts the built program (4.1); the types run is skipped when the program did not change (4.2); and the editor builds in the background when a source of the game changes (4.3), on by default, with a setting to turn it off. The goal: the first picture in the Viewport within one second of Play when nothing has to be built, measured on the M5 with the demo, as ADR-0042's line marks it.
- **Not the game in the editor's process.** The risks of option 1.4 hold for every game that a user writes, and the shared texture gives the same picture without them.

The work in steps, each its own issue and pull request:

1. The start (4.1 and 4.2): no change of what the user sees but the time.
2. The channel, the game without a window, input from the editor, and frames through shared memory: Play in the Viewport on every system, at the cost measured above.
3. IOSurface on macOS, with its measurement against step 2.
4. DirectX 12 on Windows and Vulkan on Linux.
5. The build in the background (4.3).

The public names, the environment variable of decision 3 and the form of the messages of the channel are chosen in step 2's pull request; the maintainer left them to the recommendation. They are in [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md).

Also asked by the maintainer:

- The measurements are taken again on a quiet machine, with step 2 and step 3: the 22 to 35 s first pictures above were measured while other sessions ran up to ten copies of the demo. Those first pictures are their own issue (#863).
- The build time is a problem in general. After steps 2 to 5, a study looks at how a change to a scene in the editor reaches the running game at once, without building the project (#864).

## Consequences

- The game keeps its own process: a crash of the game is a message in the Console and the end of play mode, not the end of the editor (ADR-0028).
- The engine gets a way to render without a window into textures that it is given, and a source of input that is not a window. Both serve tests and tools as well.
- New unsafe code per system, outside what `wgpu` tests: Metal and IOSurface on macOS, DirectX 12 on Windows, Vulkan on Linux, in the engine (the game's side) and in the editor (the other side). The crates it needs (`objc2-metal`, `objc2-io-surface`, `windows`, `ash`) are in `Cargo.lock` already through `wgpu-hal`; none of them depends on `wgpu`, so the rule of CONTRIBUTING.md 8.3 holds. An upgrade of `wgpu` checks these imports too.
- The game and the editor share the GPU. A heavy game makes the editor's frames slower while it plays, as it does with its own window.
- Play after a change in the engine's crates still costs their build: 4.5 s for `vibe-engine`, 17 s for `vibe-renderer` on the M5. The build in the background hides it when the change was made a while before Play.
- The CPU builds while the user edits code, when the build in the background is on.
- A game that is not made with `Game` cannot render into the editor's textures; it plays in its own window.

## Not decided here

- Seeing and changing the values of the running game in the editor.
- Pausing the game and stepping a frame from the editor (ADR-0033): the channel of this record can carry it.
- Several running games at once, such as a server and clients.
- A build profile for Play, such as `--release` (ADR-0033).
