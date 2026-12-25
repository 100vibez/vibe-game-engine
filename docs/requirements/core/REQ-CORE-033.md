# REQ-CORE-033: The web is a target of the engine, and the engine draws with four graphics APIs

| Field | Value |
|---|---|
| ID | REQ-CORE-033 |
| Area | Core |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1264, [maintainer decision, 25 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1264#issuecomment-8073954621); issue #1268 |
| Crates | `vibe-renderer`, `vibe-core`, `vibe-engine` |

## Requirement

The crates of the engine SHALL compile for a browser (`wasm32-unknown-unknown`), and the engine SHALL draw with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser, and with no other graphics API.

## Rationale

The repository looked as if it supported the web: the root manifest has a profile `wasm-release` and the Cargo settings name the target. No workflow or script built it, and `vibe-core` and every crate above it did not compile for it (issue #1264). The maintainer decided that the web is a target. A target that nothing checks stops compiling with the next change, so the first step is that it compiles and that CI keeps it so.

No requirement said which graphics APIs the engine draws with. Since issue #1268 no instance of the engine offers OpenGL, but a program still carried the OpenGL code of `wgpu`. In a browser this fixes the answer too: WebGPU only, with no second way through WebGL.

## Acceptance criteria

1. Every `wgpu` instance of the engine, the editor and the tools comes from `RenderContext::instance` or `RenderContext::instance_descriptor`, and offers Vulkan, DirectX 12, Metal and WebGPU in a browser, and no other API. So do the tests, except a test that asks for one API on purpose.
2. The variable `WGPU_BACKEND` narrows the choice to those of the four that it names. A value that names none of them is `RenderError::UnsupportedBackend`, before any driver is asked, and the message names the four and says that OpenGL is not supported.
3. A program built from the engine has no OpenGL code of `wgpu`: `wgpu::Instance::enabled_backend_features()` is Vulkan on Linux, Metal on an Apple system, Vulkan and DirectX 12 on Windows, and has no OpenGL. A back end that only tests are built with does not count.
4. These packages compile for `wasm32-unknown-unknown` without a warning: `vibe-ecs`, `vibe-core`, `vibe-renderer`, `vibe-input`, `vibe-physics`, `vibe-physics-2d`, `vibe-audio`, `vibe-assets`, `vibe-scene`, `vibe-text`, `vibe-engine`, `vibe-engine` with every feature, and the example `simple-scene`. CI checks it for every pull request that changes a crate, an example, a manifest, the lock file, the toolchain file or the Cargo settings, and for every push to `develop` and `main`.
5. A build for a browser has one thread (ADR-0185). It has no code that reads shader files again from the disk and no report of their errors: `vibe_renderer::shader_files::READS_SHADER_SOURCES` is `false` in it, also with debug assertions.

## Verification

- Criteria 1 and 2: the tests `issue_1268_*` in `crates/vibe-renderer/src/backends.rs`.
- Criterion 3: `req_core_033_the_program_is_built_without_opengl_code` in the same file. It fails when the feature `gles` of `wgpu` is on again.
- Criterion 4: the workflow `.github/workflows/web-target.yml`, job "Web target (cargo check, wasm32)". It is an inspection by the compiler, not a test: nothing is run.
- Criterion 5: by the same job. The code that reads shader files again names the WGSL reader of `wgpu`, which a web build does not have, so the job fails when that code is compiled into it. The one thread is the choice of ADR-0185, checked by reading: see the record for what holds it.

The status is `Implemented` and not `Verified`, because criteria 4 and 5 are checked by a compilation and not by a test.

## Notes

**What is not required yet.** Nothing runs in a browser. The job compiles the libraries and one example; it does not link a page, and it builds no test for this target. The plan on issue #1264 names what a game in a browser still lacks (a start that does not block, the loop of the frame, the clock, files, work without threads, sound, the log) and the steps after this one, each as an issue of its own. Each step adds its criteria here or brings a requirement of its own.

**Limits of a web build that are known today**, from the same plan: one thread; no ray queries of the hardware; no GPU timer for each pass; no reading of shader files again; no Play from the editor; the editor is not a web program.

**The test of REQ-CORE-029 for a game on another API.** `req_core_029_another_backend_uses_the_file_store` made an OpenGL device, which a program of the engine no longer has code for. It now makes a device of the back end of `wgpu` that draws nothing, which is built into the tests of `vibe-engine` only, so the test runs on every computer instead of only where an OpenGL driver is.

**Where the settings are.** The APIs are the features of `wgpu` in the root `Cargo.toml`. The two settings that only a web build needs are in the manifests of the crates that need them, for this target only: the source of random ids for `uuid` in `vibe-core`, and the switch of ADR-0185 in `vibe-renderer`.
