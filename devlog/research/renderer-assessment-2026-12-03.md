# Renderer Assessment, 2026-12-03

> Historical assessment. For current implementation and tests see the [subsystem map](../architecture/README.md).

Does the renderer have the right foundations for large, high-end games? This page answers that from the code at `develop` `4d28695` and from measurements. The design that follows from it is [Renderer Design](../../docs/rendering/design.md).

It updates the renderer part of the [engine review of 2026-12-02](engine-review-2026-12-02.md). Many of that review's findings about wrong pictures are fixed since (pull requests #7, #27, #30, #31, #32 and #40).

## Answer

**The picture is a good base. The way a scene reaches the GPU is not.**

- The shading, the effects and the automated picture tests are worth keeping.
- The path from the game world to the GPU, the frame graph's resource model, the organisation of shaders and the loading of assets do not scale. They have to be replaced, one after the other.
- A rewrite from zero is not needed. The passes keep their algorithms and get new inputs.

## Measurements

Machine: Apple M5, macOS, release build. A scratch program used `HeadlessRenderer`, so the numbers include extraction, all passes and the GPU. Each value is the best of three runs of 60 frames. The program is not in the repository; step 1 of the design adds a proper one.

### Cost of objects

Cubes that share one mesh, each with its own colour, at 64×64 pixels so that pixels cost almost nothing:

| Objects | No effects | Shadows | All effects |
|---|---|---|---|
| 1,000 | 7.0 ms | 9.3 ms | 10.6 ms |
| 5,000 | 40.9 ms | 50.2 ms | 52.0 ms |
| 10,000 | 83.5 ms | 103.2 ms | 106.2 ms |

- A frame at 60 Hz has 16.7 ms. With no effects at all, that is spent at somewhere between 2,000 and 2,500 objects.
- With the camera turned away from 10,000 cubes, the frame takes the same time (83.5 ms). Nothing skips objects that cannot be seen.

### Where the time goes

A profile of the 10,000 cubes without effects:

| Part of the frame | Share |
|---|---|
| Creating and filling one GPU buffer per object | 55% |
| Destroying the buffers of earlier frames | 22% |
| Encoding and checking commands | 12% |
| Recording the passes, including one bind group per object and pass | 7% |

About three quarters of the frame is spent on creating and destroying buffers whose contents did not change.

### What the same machine can do

A second scratch program drew the same number of 12-triangle objects with 192 bytes of data each, kept in one GPU buffer:

| Objects | One draw per object | One instanced draw | One instanced draw, all data sent again every frame |
|---|---|---|---|
| 10,000 | 0.8 ms | 0.1 ms | 0.2 ms |
| 100,000 | 6.1 ms | 0.3 ms | 1.6 ms |

This is not a fair comparison with the engine: it has one pass and a trivial shader. It shows that the limit is the engine's data path and not the machine or `wgpu`.

### Cost of lights

One wall that fills a 3840×2160 image, lit by point lights that all reach it, without shadows:

| Point lights | Time |
|---|---|
| 0 | 2.1 ms |
| 8 | 4.7 ms |
| 32 | 13.8 ms |
| 64 | 26.0 ms |

Every pixel goes through every light. The cost grows in a straight line, and the fixed maximum is 4 directional, 64 point and 32 spot lights in the whole scene.

### Cost of effects

All effects with one cube: 3.4 ms at 1920×1080 and 10.6 ms at 3840×2160. This is a reasonable start, with room to improve.

## Part by part

| Part | State | Verdict |
|---|---|---|
| Surface shading (Cook-Torrance, image-based light, normal maps) | Correct and tested | Keep |
| Shadows | Stable cascades for one light, 24 maps for others. Every map draws the whole scene again every frame | Keep the filtering, change what is drawn and when |
| SSAO, SSR, bloom, tone mapping | Work and are tested | Keep |
| TAA | Works on still scenes. Runs after tone mapping on the 8-bit image, and does not know how objects move | Move before tone mapping, add object motion |
| Picture tests | Every feature is rendered and measured in CI | Keep. They make the replacement safe |
| Scene to GPU (`crates/vibe-engine/src/render/`) | All entities are cloned and all buffers are created again every frame | Replace |
| Visibility | None | Add |
| Frame graph (`crates/vibe-renderer/src/graph/`) | Orders passes. It does not know what they really use: passes find resources by name in a shared map (`PassResources`), and nine 4-byte buffers exist only to force an order (`pipeline_builder.rs`) | Replace the resource model, keep the idea |
| Extension | The list of passes is one long function. The engine always uses `ForwardPlusBuilder`, so a game cannot add a pass or an effect | Add |
| Views | One camera, one target. The editor has its own renderer | Add |
| Shaders | Copied text. The two PBR shaders share 33 functions with the same names, and the procedural sky is written six times. No variants, no reuse of compiled pipelines between rebuilds | Replace the organisation, keep the maths |
| Materials | One fixed material, with textures as file paths. Nothing can be shared or changed for a group of objects | Extend |
| Assets | Files are read and decoded on the main thread at first use, while the frame waits. The pack format and asset identifiers exist but the renderer does not use them | Connect and make asynchronous |
| Lights | A fixed array in a uniform buffer, all tried for every pixel | Replace the list, keep the light maths |
| Depth | Standard depth, 0 near and 1 far | Reverse it, for precision in large worlds |
| Resize and settings | Both build the whole graph and all its passes again | Change |
| Lost surface | `Lost` and `Outdated` skip the frame and do not configure the surface again | Fix |

## Code that no frame uses

About 7,000 of the 49,000 lines of `vibe-renderer` are compiled and exported, but nothing that draws a frame calls them: `scene/` and `culling/` (a first version of a GPU scene and GPU culling), `pbr/indirect.rs` with its shader, `graph/aliasing.rs`, `post_process.rs` and `render_world.rs`.

The GPU scene and the GPU culling do not fit together: each has its own `ObjectData` with a different layout. They show the right intention, but connecting them would take longer than writing the parts the design needs. `wgpu` also has no way to place two textures in the same memory, which `graph/aliasing.rs` assumes.

Recommendation: remove each of them in the step of the design that replaces it. The frustum maths in `culling/frustum.rs` can stay.

## Limits that come from wgpu

Checked in `wgpu` 28, and on the machine above where it says so:

| Capability | State |
|---|---|
| Large tables of textures in one binding | Vulkan, Metal and DX12. Present on the test machine. Not on the web |
| Indirect draws with the count on the GPU | Vulkan and DX12. Not on Metal |
| Ray queries | Experimental. *Corrected on 2026-12-04: on Vulkan, Metal and DX12, and present on the test machine. This table said "Vulkan only", from an outdated comment in `wgpu`* |
| Mesh shaders | Experimental. Shaders written in WGSL work on Vulkan only |
| Compiled pipelines stored on disk | Vulkan only |
| Second queue for background GPU work | Not available |
| Consoles | No backend |

None of these blocks the design. They decide which parts are required and which are optional.
