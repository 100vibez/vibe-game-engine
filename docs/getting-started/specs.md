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
| Web | A target of the engine that does not run yet. The crates of the engine compile for WebAssembly (`wasm32-unknown-unknown`) and CI checks it (REQ-CORE-033); no game runs in a browser |
| iOS, Android | Not supported |

### Graphics APIs

The engine draws with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser. OpenGL is not supported: a computer whose driver offers only OpenGL cannot run a game, the editor or the tools, and a program of the engine is built without the OpenGL code of `wgpu` (REQ-CORE-034).

On Linux the API is Vulkan and on macOS it is Metal. On Windows `wgpu` offers DirectX 12 and Vulkan; neither is tested, as the table says.

The variable `WGPU_BACKEND` narrows the choice to the supported APIs that it names: `vulkan`, `dx12`, `metal` or `webgpu`, separated by commas. Another name, such as `gl`, is left out with a warning in the log. When the variable names no supported API, the program does not open the GPU.

When the graphics cannot start, the log gives the reason once and names the supported APIs:

| Message | Meaning |
|---|---|
| `No graphics adapter that the engine can draw with was found.` | The computer has no driver of a supported API. The message ends with what `wgpu` found for each API |
| `WGPU_BACKEND=gl names no graphics API that the engine draws with.` | The variable asks only for APIs that the engine does not draw with. Remove it or name a supported API |

A game also tells its player that the graphics could not start ([REQ-CORE-032](../requirements/core/REQ-CORE-032.md)). See [Troubleshooting](../reference/troubleshooting.md#the-program-will-not-start).

## Performance

`vibe-benchmark` measures the time of frames on generated scenes and on Intel Sponza, along a fixed camera path ([REQ-RND-015](../requirements/rendering/REQ-RND-015.md)). Limits of time are set per technique in the rendering requirements. The `stress-test` example exists for manual checks.
