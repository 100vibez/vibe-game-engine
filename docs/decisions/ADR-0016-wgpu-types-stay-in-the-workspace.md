# ADR-0016: No dependency from outside the workspace takes the engine's wgpu types

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Serves | No requirement. Issue #425; it unblocks the upgrade to wgpu 31 (#399). It changes one consequence of [ADR-0008](ADR-0008-compressed-textures.md), and makes the choice of [ADR-0015](ADR-0015-editor-egui-painter.md) a rule |

## Context

The engine draws with `wgpu`. A crate from outside the workspace that receives a `wgpu::Device`, a `wgpu::Texture` or any other type of `wgpu` from the engine has to be built on the same `wgpu` crate. Each of its versions then belongs to one version of `wgpu`, and the engine can move to a new `wgpu` only after that crate has a release for it.

Two such crates held back the upgrade to wgpu 31 (#399):

- **`egui-wgpu`** drew the editor's interface, with the editor's device and textures. [ADR-0015](ADR-0015-editor-egui-painter.md) replaced it with a painter in the editor (#417).
- **`block_compression`** compresses colour textures on the GPU, the default encoder of [ADR-0008](ADR-0008-compressed-textures.md). Its `wgpu` feature requires `wgpu = "30"`, and the engine handed its `wgpu::Device` and `wgpu::Queue` to the library's `GpuBlockCompressor`.

How long they took:

| wgpu | Released | First `egui-wgpu` on it | First `block_compression` on it |
|---|---|---|---|
| 26 | 2025-07-10 | not counted | 0.6.0, 13 days later |
| 27 | 2025-10-01 | not counted | 0.7.0, 1 day later |
| 28 | 2025-12-18 | none: egui went from 27 to 29 | 0.8.0, 16 days later |
| 29 | 2026-03-19 | 0.34.0, 7 days later | 0.9.0, the same day |
| 30 | 2026-07-01 | 0.36.0, 5 weeks later | 0.10.0, 7 weeks later |
| 31 | 2026-12-04 | not yet | not yet |

In both cases the part that touches the GPU is small next to the rest of the crate: a shader and the code that runs it.

## Options considered

### 1. Wait for each crate at each upgrade

- Nothing to write or maintain.
- An upgrade waits for the slowest of these crates: from the same day to never (`egui-wgpu` on wgpu 28). Each new crate of this kind adds one more wait.

### 2. Fork a crate when an upgrade needs it

- Unblocks an upgrade on the day it is needed.
- A fork is a `[patch]` in the root `Cargo.toml` for the whole workspace, and has to be kept in step with its original or dropped again at every upgrade. ADR-0015 rejected it for `egui-wgpu`.

### 3. For `block_compression` only: make `texture-compressor` the default

- ADR-0008 named it as the fallback: it makes the same formats, on the processor.
- The first start with Sponza on an Apple M5 takes 9.6 to 10.3 s longer than a later one with it, against 4.9 s with the GPU (REQ-RND-025, criterion 8, not met reliably).
- It solves this case and not the next one.

### 4. A rule: the engine's wgpu types stay in the workspace

- No crate from outside the workspace takes a type of `wgpu`. When one would, its GPU part (shaders and the code that runs them) is brought into the workspace, or the crate is not taken.
- The project maintains the parts it brings in, and changes them with every `wgpu` upgrade.

## Decision

Option 4. The maintainer chose it on 2026-12-11 over waiting for a release of `block_compression` and over making `texture-compressor` the default (#425).

- **The rule.** No dependency from outside the workspace depends on `wgpu`. `cargo tree -i wgpu --all-features -e normal,build,dev` lists only crates of the workspace.
- **A new dependency that would need the engine's `wgpu`:** its GPU part comes into the workspace, next to the code that uses it, or the dependency is not taken. The rest of the crate can stay a dependency, if it does not depend on `wgpu`. The adapted files keep the crate's licence notice at the top and name the files they come from, as `crates/vibe-editor/src/window/egui_painter/mod.rs` does. A shader is copied unchanged where it can be, so that the result is the same and a later version can be compared with it.
- **`block_compression`** stays a dependency without its `wgpu` feature: the encoder on the processor, the decoders, `CompressionVariant` and `BC7Settings`. `crates/vibe-engine/src/render/gpu_encoder/` runs the library's `bc7.wgsl`, copied unchanged from 0.11.0, with a dispatcher adapted from its `block_compressor.rs`. Only BC7 is there: the engine compresses only colours on the GPU, and BC4 and BC5 come from `vibe-assets` on the processor. `bc1_to_5.wgsl` and `bc6h.wgsl` were not copied.
- **The bytes did not change.** Before the library's `wgpu` feature was removed, the encoder's output for seven test pictures (opaque and transparent, waves and noise, the fast setting and the careful one, levels split into several commands and levels finished on the processor) was saved on an RTX 2080 Super with Vulkan. The new encoder gives the same bytes, with and without that feature. `scripts/same_pictures.sh` gives all 29 pictures, Sponza among them, equal in every byte to those drawn before the change. The encoder's ID string (`block_compression_encoder::ID`) did not change, so compressed files that are kept stay valid. A test (`gpu_encoder/tests.rs`) keeps the hash of the bytes for that GPU, so that an upgrade that changes them is seen.
- **The check.** The weekly dependency report (`scripts/dependency_report.py`, CONTRIBUTING.md section 8.3) has a section that names every package from outside the workspace that depends on `wgpu`. It is empty while the rule holds.

## Consequences

- A `wgpu` upgrade waits for no crate outside the workspace. This replaces the consequence of ADR-0008 that `block_compression` has to follow when `wgpu` is updated.
- The project maintains the parts it brought in: for the encoder, a shader of 1,376 lines that is not changed, about 190 lines of Rust that run it and 120 lines of tests. Every `wgpu` upgrade changes them in the same pull request as the renderer, and the tests check that the bytes and the pictures stay the same.
- A fix of `block_compression`'s shader reaches the engine only when someone copies it. Moving to a new version of the shader changes the encoder's ID string, which names `block_compression 0.11.0`, so the kept files are compressed again.
- Choosing a dependency has one more question: does it take a type of `wgpu`?
- The rule is about `wgpu` only. winit stays linked to `egui-winit` (ADR-0015, "Not decided here").
