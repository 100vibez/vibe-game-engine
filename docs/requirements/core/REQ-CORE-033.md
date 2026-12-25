# REQ-CORE-033: The crates of the engine compile for the web, and CI checks it

| Field | Value |
|---|---|
| ID | REQ-CORE-033 |
| Area | Core |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1264, [maintainer decision, 25 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1264#issuecomment-8073954621) |
| Crates | `vibe-renderer`, `vibe-core`, `vibe-engine` |

## Requirement

The crates of the engine SHALL compile for a browser (`wasm32-unknown-unknown`) without a warning, and CI SHALL check it.

## Rationale

The repository looked as if it supported the web: the root manifest has a profile `wasm-release` and the Cargo settings name the target. No workflow or script built it, and `vibe-core` and every crate above it did not compile for it (issue #1264). The maintainer decided that the web is a target. A target that nothing checks stops compiling with the next change, so the first step is that it compiles and that CI keeps it so.

## Acceptance criteria

1. These packages compile for `wasm32-unknown-unknown` without a warning: `vibe-ecs`, `vibe-core`, `vibe-renderer`, `vibe-input`, `vibe-physics`, `vibe-physics-2d`, `vibe-audio`, `vibe-assets`, `vibe-scene`, `vibe-text`, `vibe-engine`, `vibe-engine` with every feature, and the example `simple-scene`. CI checks it for every pull request, and every push to `develop` and `main`, that changes a crate, an example, a manifest, the lock file, the toolchain file, the Cargo settings or the workflow itself.
2. A build for a browser has one thread (ADR-0185). It has no code that reads shader files again from the disk and no report of their errors: `vibe_renderer::shader_files::READS_SHADER_SOURCES` is `false` in it, also with debug assertions.

## Verification

- Criterion 1: the workflow `.github/workflows/web-target.yml`, job "Web target (cargo check, wasm32)". It is an inspection by the compiler, not a test: nothing is run. `CONTRIBUTING.md`, section 10.1, has the command to run it on a developer's computer.
- Criterion 2, the shader files: by the same job. The code that reads shader files again names the WGSL reader of `wgpu`, which a web build does not have, so the job fails when that code is compiled into it.
- Criterion 2, the one thread: an inspection, and no test or job checks it. ADR-0185 says what holds it today: with the stable compiler a build with shared memory does not link, which was tried once and is recorded there. The step that first starts a program in a browser adds a check at the start that the memory of the module is not shared, and brings the criterion for it.

The status is `Implemented` and not `Verified`, because the criteria are checked by a compilation and not by a test.

## Notes

**What is not required yet.** Nothing runs in a browser. The job compiles the libraries and one example; it does not link a page, and it builds no test for this target. The plan on issue #1264 names what a game in a browser still lacks (a start that does not block, the loop of the frame, the clock, files, work without threads, sound, the log) and the steps after this one, each as an issue of its own. Each step adds its criteria here or brings a requirement of its own.

**Limits of a web build that are known today.** Among them, from the same plan: one thread; no ray queries of the hardware; no GPU timer for each pass; no reading of shader files again; no Play from the editor; the editor is not a web program. The plan has the whole list.

**Which graphics API a web build draws with** is REQ-CORE-034: WebGPU, and no other.

**Where the settings are.** The two settings that only a web build needs are in the manifests of the crates that need them, for this target only: the source of random ids for `uuid` in `vibe-core`, and the switch of ADR-0185 in `vibe-renderer`.
