# Technical Specifications

## Scope

Vibe is a game engine for 3D and 2D games, written in Rust, with an entity component system at its centre, a `wgpu` renderer and a native scene editor.

Not in scope today: networking, skeletal animation and a scripting language. Indirect light is computed with rays in compute shaders, off by default (see the [rendering guide](../rendering/overview.md)).

## Technology

Read `rust-toolchain.toml` for the toolchain. The root `Cargo.toml` defines shared dependencies, and each package manifest declares what it uses. `Cargo.lock` records the resolved versions for this checkout.

## Crates

Run these commands in the repository root to inspect the workspace members and actual dependency edges. Compare the default game facade with the editor, which enables additional features.

```bash
cargo metadata --locked --no-deps --format-version 1
cargo tree --locked -p vibe-engine --depth 1 -e normal
cargo tree --locked -p vibe-editor --depth 1 -e normal
```

For the role of each subsystem, see [Architecture](../architecture/overview.md#crates). For imports and optional features, see [API Documentation](../reference/api.md).

## Platforms

| Platform | State |
|---|---|
| Linux | Developed here. CI builds and runs the tests, including rendering tests on a software driver. The renderer is measured on an NVIDIA RTX 2080 Super with Vulkan |
| macOS | Developed here. The renderer is measured on an Apple M5 with Metal; not built or tested by CI |
| Windows | Expected to work through `wgpu` and `winit`; not built, tested or measured |
| Web | Not supported. No part of the engine is built for WebAssembly |
| iOS, Android | Not supported |

## Performance

`vibe-benchmark` measures the time of frames on generated scenes and on Intel Sponza, along a fixed camera path ([REQ-RND-015](../requirements/rendering/REQ-RND-015.md)). Limits of time are set per technique in the rendering requirements. The `stress-test` example exists for manual checks.
