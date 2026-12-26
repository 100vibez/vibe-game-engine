# ADR-0185: One thread in a browser, as the first step

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1381 on 2026-12-25 |
| Date | 2026-12-25 |
| Serves | [REQ-CORE-033](../requirements/core/REQ-CORE-033.md) (criterion 2), issue #1264 |
| Supersedes | Nothing |

## Context

The web is a target of the engine (maintainer decision on issue #1264). The first step is that the crates of the engine compile for `wasm32-unknown-unknown`.

Of the four errors of that build, one is a choice and not a repair. The renderer keeps the GPU in resources of the ECS: the render context, the pipelines, the passes. A resource has to be `Send` and `Sync` (`resource!` in `crates/vibe-ecs/src/lib.rs`). On a desktop system the types of `wgpu` are both. In a browser they are not: there they are objects of the page, and `wgpu` says in its manifest that "WebGL/WebGPU objects can not be shared between threads". The build stopped with 266 errors of this kind in 39 files of `vibe-renderer`.

What was read and tried for this record:

- `wgpu` 31.0.1 has a feature `fragile-send-sync-non-atomic-wasm`. Its manifest says: "Implement `Send` and `Sync` on Wasm, but only if atomics are not enabled", and that this is "technically *very* unsafe in a multithreaded environment, but on a wasm binary compiled without atomics is a definitionally single-threaded environment". Its `build.rs` applies it under the condition `not(target_feature = "atomics")`.
- The page of the target in the book of the compiler (1.100.1) says that on this target `std::thread::spawn` panics, and that this cannot be overridden.
- The repository pins the channel of the compiler, `stable`, and not a version (`rust-toolchain.toml`). Tried with the two versions in use on 25 December 2026, 1.100.1 on a developer's computer and 1.101.0, which CI ran: `-C target-feature=+atomics` is taken with a warning that the feature is unstable and will become a hard error, and conditional code does not see it. `rustc --print cfg` lists the same six target features with the flag and without it. A nightly compiler lists `atomics`. So on these stable compilers the condition of `wgpu` is always true: the switch is carried into a build with that flag, the GPU types are `Send` and `Sync` in it, and no check in our code could see the flag either.
- Whether such a build can share its memory was tried once, with 1.100.1 and the example `simple-scene`. Built for this target as the repository is, it links. Built with `-C target-feature=+atomics,+bulk-memory,+mutable-globals` alone, it links too, and the memory of the module is not shared (read from the file). Built with the same flags and the linker arguments `--shared-memory`, `--import-memory` and `--max-memory`, every crate compiles, and the link stops: "rust-lld: error: --shared-memory is disallowed by std-[…].o because it was not compiled with 'atomics' or 'bulk-memory' features." The standard library that comes with the compiler is compiled without `atomics`. The page of the target in the book of the compiler says that compiling the standard library again is `-Zbuild-std` of Cargo, "a Nightly Rust feature". The link was not tried with 1.101.0, and nothing was started in a browser.
- The ECS runs its systems on one thread on every system: the library is built without its feature for several threads (`crates/vibe-ecs/Cargo.toml`). The threads of the engine are its own, for work beside the frame: loading, copies of textures, cooking of colliders, the build of indirect light.
- Shared memory in a browser needs a page that is in a secure context and is cross-origin isolated, and the same holds for the memory of a WebAssembly program that workers share (MDN, "SharedArrayBuffer", page last changed on 28 October 2026).

## Options considered

**1. The switch of `wgpu`, and one thread.** `vibe-renderer` asks for `fragile-send-sync-non-atomic-wasm`, for this target only. The types of `wgpu` are then declared `Send` and `Sync` in a web build, and the 266 errors are gone with no change of code. The declaration is not true of the objects: it is harmless because a program without shared memory has no second thread that could receive them. Chosen.

**2. The GPU as resources of one thread.** The ECS library has resources that stay on the thread that made them. The border to it (`vibe-ecs`) does not show them. This way needs a second kind of resource in the border, and every system that draws has to take the GPU as that kind: the 39 files, and the code of the engine and of games that reads the render context. It is the true shape for a build with threads, and on a desktop system it would forbid what is allowed today: handing a device to another thread, as the making of shaders does (`crates/vibe-engine/src/render/state/shader_making.rs`). So it is not one change for every target, or it takes that freedom from the desktop. Not chosen now.

**3. A wrapper of our own** around each type of `wgpu`, with `unsafe impl Send` and `Sync` in a web build. It says the same untrue thing as the switch, in our code and with `unsafe`, and `wgpu` would not take it back when threads arrive. Not chosen.

**The other way round: threads first.** A web build with threads would load without stops in the picture, and the engine's own threads would work as on the desktop. It was weighed and is not the first step, for what it needs today:

- a nightly compiler, while the repository builds with the stable one. The stable compiler takes the flag `atomics`, with a warning, but its standard library is compiled without it and the linker then refuses shared memory (Context); compiling the standard library again is a feature of the nightly compiler;
- threads that do not come from the standard library, which panics on this target: workers of the browser, started by code that the engine does not have;
- every place that serves a game has to send the page as cross-origin isolated, which a game on a plain file host cannot ask for;
- option 2 in full, because the objects of the GPU stay on the thread of the page.

None of this is needed for a first picture, and option 1 closes none of it for good.

## Decision

A web build of the engine has one thread, and `vibe-renderer` turns on `fragile-send-sync-non-atomic-wasm` of `wgpu` for `wasm32` only (`crates/vibe-renderer/Cargo.toml`). A desktop build is not changed: the switch is not in the root manifest, and `wgpu` gives it no meaning outside WebAssembly.

What makes the one thread hold. A second thread needs memory that the module shares with a worker, so the question is whether a build can have shared memory.

- **On the stable compiler, which the repository builds with: the linker.** The switch does not help here: `wgpu` cannot see the flag `atomics`, so the declaration stays in a build that has it. What stops such a build is the link, as tried in the Context: shared memory is refused because the standard library of the compiler is compiled without `atomics`. A build with the flag and without shared memory links, and has one thread like any other. This is the guard today, and it is a property of the compiler as it is distributed, not of our code. The compiler only warns about the flag, with a warning that has no name, and has announced that it becomes an error.
- **On this target the standard library starts no thread**, on any compiler: `std::thread::spawn` panics.
- **On a nightly compiler with `atomics`**, `wgpu` takes the declaration back, and the build stops with the errors of the Context. There the switch cannot be carried into a build with threads by mistake.
- **A check when the program starts, which is not there yet.** Nothing runs in a browser today. The step of the plan on issue #1264 that first starts a program in a browser adds a check at the start that the memory of the module is not shared, and stops with a message when it is. From then on the one thread is checked where it matters, whatever built the program.

The code that reads shader files again from the disk is compiled out of a web build (`shader_files.rs`), with its report of errors. It needs files and a thread that looks at them, and a browser gives neither.

## Consequences

- The engine compiles for the web with no change to the renderer's code, and a desktop build is as before.
- **What becomes harder: a web build with threads.** It is not a setting. It needs option 2 first, and the four things of "the other way round". Until then work beside the frame has to be done in slices on the one thread: loading is spread over frames, and long work stops the picture and the sound. The engine's own threads do not start in a browser today, as the plan on issue #1264 found by reading the code (its step 4): models, textures, worlds and colliders do not arrive there yet.
- The declaration is untrue of the objects. Code of the engine or of a game that is written against it, such as a thread that takes a device, compiles for the web and cannot run there. The compiler does not help with this in a web build; the check is that the standard library panics when the thread starts.
- On the stable compiler the declaration is in every web build, also in one that was given the flag `atomics`. Until the check at the start exists, what keeps such a build from sharing its memory is the linker and the standard library of the compiler, not the engine. A stable compiler whose standard library is compiled with `atomics`, or a way to link past the refusal, takes that guard away without any sign in our code: GPU objects could then cross to a worker with no compile error.
- A change of the pinned compiler to a nightly one, or a stable compiler that shows `atomics` to conditional code, makes the condition of `wgpu` live. A web build with that feature then stops compiling, and this record has to be read again.
- The switch is a feature of `wgpu` 31. An update of `wgpu` has to check that it is still there and still means the same.
- The live reading of shader files is not there in a web build, also in a build with debug assertions.

## Not decided here

- Whether a web build gets threads later, and when. Option 2 is the work it starts with.
- How loading is spread over frames (step 4 of the plan on issue #1264), and the start that does not block (step 3).
