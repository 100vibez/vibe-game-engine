# REQ-CORE-034: The engine draws with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser

| Field | Value |
|---|---|
| ID | REQ-CORE-034 |
| Area | Core |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1268; issue #1264, [maintainer decision, 25 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1264#issuecomment-8073954621) |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The engine SHALL draw with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser, and with no other graphics API.

## Rationale

No requirement said which graphics APIs the engine draws with. Since issue #1268 no instance of the engine offers OpenGL: where the choice was left to `wgpu`, the renderer got no device from an OpenGL driver, and beside a software Vulkan driver a hardware OpenGL driver was preferred (ADR-0171). A program still carried the OpenGL code of `wgpu`. Issue #1264 took it out, and that fixes the answer for a browser too: WebGPU only, with no second way through WebGL.

## Acceptance criteria

1. Every `wgpu` instance of the engine, the editor and the tools comes from `RenderContext::instance` or `RenderContext::instance_descriptor`, and offers Vulkan, DirectX 12, Metal and WebGPU in a browser, and no other API. So do the tests, except a test that asks for one API on purpose.
2. The variable `WGPU_BACKEND` narrows the choice to those of the four that it names. A value that names none of them is `RenderError::UnsupportedBackend`, before any driver is asked, and the message names the four and says that OpenGL is not supported.
3. A program built from the engine has no OpenGL code of `wgpu`: `wgpu::Instance::enabled_backend_features()` is Vulkan on Linux, Metal on an Apple system, Vulkan and DirectX 12 on Windows, and WebGPU and nothing else in a build for a browser. A back end that only tests are built with does not count.

## Verification

- Criterion 1, what an instance offers: `issue_1268_an_instance_offers_the_supported_apis_and_not_opengl` and `issue_1268_the_environment_cannot_ask_a_context_for_opengl` in `crates/vibe-renderer/src/backends.rs`.
- Criterion 1, where the instances come from: an inspection, not a test. A search for `Instance::new` of `wgpu` in `crates/`, `tools/`, `examples/` and `demo/` finds one call in code that is not a test, in `RenderContext::instance`. The four other calls are in tests: three take `RenderContext::instance_descriptor` (`crates/vibe-editor/tests/support/painter.rs`, `crates/vibe-engine/src/render/test_gpu.rs`) or ask for Vulkan alone (`vulkan_adapters` in `crates/vibe-engine/src/editor_channel/vulkan_tests/fallback.rs`), and one asks for the back end that draws nothing (the same file).
- Criterion 2: the other tests `issue_1268_*` in `crates/vibe-renderer/src/backends.rs`.
- Criterion 3, Linux, Apple and Windows: `req_core_034_the_program_is_built_without_opengl_code` in the same file. It fails when the feature `gles` of `wgpu` is on again.
- Criterion 3, a browser: an assertion that the compiler decides, in the same file. The job "Web target (cargo check, wasm32)" of `.github/workflows/web-target.yml` compiles it, and fails when a feature of `wgpu` adds an API to a web build or takes WebGPU away.

The status is `Implemented` and not `Verified`: CI runs the tests on Linux only, so the clauses of criterion 3 for an Apple system and for Windows are run where a developer has such a computer, and for Windows by nobody today (`docs/getting-started/specs.md`).

## Notes

**The test of REQ-CORE-029 for a game on another API.** `req_core_029_another_backend_uses_the_file_store` made an OpenGL device, which a program of the engine no longer has code for. It now makes a device of the back end of `wgpu` that draws nothing, which is built into the tests of `vibe-engine` on Linux only, so the test runs on every Linux computer instead of only where an OpenGL driver is.

**Where the setting is.** The APIs are the features of `wgpu` in the root `Cargo.toml`.

**That the crates compile for a browser at all** is REQ-CORE-033.
