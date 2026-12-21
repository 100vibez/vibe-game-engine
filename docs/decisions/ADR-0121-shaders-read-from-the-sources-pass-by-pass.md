# ADR-0121: Shaders are read from the sources by a build with debug assertions, and made again pass by pass

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#957) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-074, REQ-EDITOR-263. Issue #926, step 7 of [ADR-0115](ADR-0115-changes-to-a-scene-reach-the-running-game.md) (its option 7.4) |

## Context

ADR-0115 decided that a program built in the `dev` profile, started by the editor with a variable that names the folder of the shaders, reads each shader from there and makes its pipelines again when a file changes, while a shipped game keeps the shaders in the program. It left open which builds read the folder, what is made again after a change, and what happens to a shader that does not compile.

What exists, checked on `develop` at a5e080ae:

- **43 files of `crates/vibe-renderer/src/shaders/` are put into the program with `include_str!`**, in about 70 places; a module is often several files one after the other (`concat!`, `[..].concat()`, `format!`), and the shader of lit surfaces is joined from the files of the chosen versions of seven slots (`SurfaceShader::source`). There is no preprocessor and no `#include`. The text of the screen, the boxes of menus and the BRDF table have shaders outside that folder.
- **The passes of the frame make their pipelines when they first run.** A feature keeps the node of each pass across frames that are put together again (`KeptNode`, `KeptPass`); `PassParts::make` in `pipeline_builder/node.rs` makes every node, in the first frame of the pass, and since #779 a frame makes only the pipelines that it uses. The sky's maps are made outside the frame, by the engine (`SkyMaps`, `render/state/sky.rs`).
- **An error of `wgpu` that nobody catches ends the program**: its default handler panics, and the engine sets none. `wgpu` 31 catches errors in scopes of each thread (`Device::push_error_scope`), and gives naga, the compiler of its shaders, as `wgpu::naga`, so no dependency is new.
- **No crate that watches files is in `Cargo.lock`**; the build in the background looks at the times of the files twice a second (ADR-0114), and does not build while a program of the game runs or in play mode.
- **Play builds the game in the `dev` profile** with `--message-format=json-render-diagnostics` (ADR-0033); each `compiler-artifact` message of Cargo names the package, its manifest and the profile, with `debug_assertions`.

## Options considered

### 1. Which builds read the folder

1. **A build with debug assertions** (`cfg(debug_assertions)`): the `dev` profile has them, `release` has not. The code is not in a shipped program at all, and nothing is to be remembered when a game is built.
2. **A feature of Cargo** of `vibe-renderer`, which Play turns on. Play would build the engine with other features than `cargo build` in a terminal, so each would build the engine again after the other.
3. **Every build, when the variable is set.** A shipped game would read a folder that its player's environment names.

### 2. How a change is seen

1. **The size and the time of each file that was read, looked at ten times a second on a thread**, as the build in the background does twice a second (ADR-0114); a file is read again when they changed and then stayed as they are for 20 ms (an editor that writes a file may leave it empty or cut short for a moment, which would be an error that is gone a moment later), and is a change when its text differs. 43 files take well under a millisecond.
2. **A crate that asks the system.** A change of `Cargo.lock`, for a tenth of a second.

### 3. What is made again

1. **The pass that read a changed file.** Each pass is made in an attempt that notes the files that it read, with the number of the change of each; at each frame, a pass whose files changed since is made again. A change of the tone mapping makes one pass again; a change of `fog.wgsl` the passes that read it. A pass that is made again starts what it keeps over again: its history (temporal anti-aliasing), what it measured (exposure, probes).
2. **The whole frame**, with every pass, as a change of the size does. Simple, but every change starts every history again: the probes and the exposure take seconds to settle, after any edit.
3. **Only the shader modules.** A pipeline of `wgpu` holds its module; the pipelines are made again anyway, and they belong to the passes.

### 4. A shader that does not compile

1. **The attempt is made in error scopes of the GPU**: when the GPU reports an error, the new pass is dropped, the old one draws on, and the log says the file, the line, the column and naga's message, found by compiling each module of the attempt with naga and finding the place in the file that the module took it from. A pass that is made for the first time while a file does not compile (after a change of the size, say) is made from the copies in the program. A file that is read outside of an attempt is the copy in the program, so that nothing that is made later is made from a file that does not compile.
2. **Compile every changed file with naga first.** A file alone is not a module: most are parts of modules joined by the passes.

### 5. Which folder the editor gives

1. **The folder of the renderer that Cargo built for Play**: from Cargo's message of the library `vibe_renderer`, of a package given by a path (not from a registry or a repository), built with debug assertions: its manifest's folder and `src/shaders`. It is the folder of the sources that the program was built from, whatever the project.
2. **The folder of the editor's own workspace.** An editor built from another checkout than the game would give a folder that the game was not built from.

### 6. The build in the background while the game reads the shaders

1. **As it is**: the build does not start while a program of the game runs or in play mode (ADR-0114), so a change of a shader during Play starts no build; the change makes it due, and it runs a second after Stop, so that the program has the shaders that changed for the next Play and for a build of the project.
2. **Leave changes of shaders out of the watch** while a game reads them. The program would keep old copies; a shipped build would build them anyway.

## Decision

Option 1 for each. `VIBE_SHADER_SOURCES` (`vibe_renderer::shader_files::SHADER_SOURCES`, shown as `vibe_engine::SHADER_SOURCES`) names the folder; `READS_SHADER_SOURCES` says whether the build reads it, and `shader_folder()` gives the folder that it reads. Play sets the variable for the game in the Viewport and in a window, and removes it when it has no folder to give.

## Consequences

- A change of a shader is in the game's picture 0.05 to 0.25 s after the file is saved, with no build and no new start, against 2.1 to 2.7 s of a build and the start of the game before. Measured on the M5 with the demo's Courtyard: from the time of the saved file to the passes made again, the tone mapping 59 to 148 ms (6 changes, the first 91 ms of which 75 ms compiling), the shared part of the surface shader 65 to 126 ms (6 changes, two passes of 4 ms each), the sky in the editor's Viewport 229 ms (122 ms compiling) and 53 ms when put back; the frame that the pass then draws follows at once. Most of the rest is the wait for the next look (up to 0.1 s) and the 20 ms that a changed file must stay as it is.
- A pass that is made again starts its history over; the picture of that pass settles again.
- A shader with a mistake is one error in the Console, with its place; the game goes on with the shaders that it had. A pass that had none yet draws with the copy in the program until the file is mended.
- The shaders outside `src/shaders/` (text, boxes of menus, the BRDF table) are not read from the sources.
- A program built in the `dev` profile but not started by Play, without the variable, reads nothing.
