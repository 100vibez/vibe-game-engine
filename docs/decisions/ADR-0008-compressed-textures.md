# ADR-0008: Textures are compressed once, and stay compressed on the GPU

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Serves | REQ-RND-025, REQ-RND-026 |

## Context

Textures are stored with 4 bytes per pixel. Intel Sponza needs 6.00 GiB for them and does not start on a GPU with 8 GB. Each start decodes every file again.

The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-texture-compression.md) has the sources, the candidates and the measurements.

## Options considered

### Format

1. **BC1 for everything:** 0.76 GiB for Sponza. The colours change visibly (FLIP 0.066 to 0.071).
2. **BC7 for everything:** 1.50 GiB. Normals are worse than with BC5 (1.5° in place of 1.1°), and good encoders take long for data.
3. **BC7 for colours, BC5 for normals, BC5 for roughness with metalness:** 1.50 GiB. The picture cannot be told from the uncompressed one (FLIP 0.012 to 0.013).
4. **ASTC 4×4:** as good as 3. Desktop GPUs of NVIDIA and AMD do not read it.

### When

1. **At each start.** No files to manage. 6 s more for Sponza on an Apple M5, each time.
2. **Once, and kept in a file.** Later starts are faster than today.
3. **Only by a separate program.** A model could not be dropped into a project and drawn.

### Encoder

1. **The `ctt` library,** a Rust interface to encoders in C++ (BC7F, AMD Compressonator, Intel, bc7e). The build needs a C++ compiler, or prebuilt binaries. It changed the colour below transparent pixels of one texture of Sponza (19 dB).
2. **`block_compression`,** in Rust and WGSL: the encoder of Intel as compute shaders for `wgpu`, and the same on the processor. MIT. Since January 2025. Each of its versions belongs to one version of `wgpu`.
3. **`texture-compressor`,** in Rust, on the processor. MIT or Apache 2.0. Five weeks old when it was tried, with one author. More exact for normals and roughness, and independent of GPU and driver.
4. **Our own encoders.** BC5 is simple, and BC7 is not.
5. **Options 2 and 3 behind one interface,** with a default, and open for an encoder of the game.

## Decision

Option 3 for the format, option 2 for the time, option 5 for the encoder.

The maintainer decided on 2026-12-04 against a dependency that needs a C++ compiler, and for both encoders behind one interface: the engine is to be modular, and a choice like this one is a setting with a default.

| What the texture holds | Format | Without BC formats |
|---|---|---|
| Colours, with or without transparency | BC7, sRGB | RGBA8, sRGB |
| Normals: X and Y, and the shader calculates Z | BC5 | RG8 |
| Roughness and metalness | BC5 | RG8 |
| Occlusion | BC4 | R8 |

- The first time a file is needed, it is decoded, gets its mipmaps, and is compressed. The result is kept as a KTX2 file in a folder of the project that git ignores. Its name depends on the content of the source, on what the texture holds, and on the version of this process. A changed file is therefore compressed again, and nothing has to be deleted by hand.
- Shaders read normals, roughness and metalness from the same two channels with every format. So there is one kind of shader.
- A texture whose sides are not multiples of 4 stays uncompressed, with a message in the log.
- The GPU is asked for the BC formats when the device is created. They are not a condition for running.
- **The encoder is a setting** (`TextureSettings`): `block_compression` (the default), `texture-compressor`, an encoder of the game (the trait `TextureEncoder`), or none. Each of the two is a Cargo feature, so a game that ships finished files needs neither. All of them make the same formats.
- The default compresses colours on the GPU, first with its fastest setting, and again with more care when the result is below 42 dB. Everything else is compressed on the processor.
- **A normal map that would be more than 2.5° away on average stays uncompressed.** In Sponza these are 4 of 23. With all of them compressed, the picture from a camera that was not used for tuning missed its limit (a mean difference of 1.2% to 1.3%, where 1% is allowed).

## Consequences

- Three new dependencies: `block_compression` 0.11.0, `texture-compressor` 0.2.4 and `ktx2` 0.5. None needs a compiler for another language.
- `block_compression` has to follow when `wgpu` is updated. If it does not, the other encoder becomes the default: the files are the same. Changed by [ADR-0016](ADR-0016-wgpu-types-stay-in-the-workspace.md) on 2026-12-11: the engine runs the library's BC7 shader itself, and uses `block_compression` without its `wgpu` feature, so a `wgpu` upgrade no longer waits for it.
- The encoder on the GPU was tried on Metal only when this was written. It ran on Vulkan since (`devlog/measurements/2026-12-rtx-2080-super/README.md`). If a GPU cannot run it, the processor does the work, with a message.
- The first start with a large scene is slower than today, and all later ones are faster.
- An image that holds occlusion, roughness and metalness becomes two textures with 1.5 bytes per pixel together.
- Phones and the web need ASTC or ETC2 later. The table above gets a column for them.
- A few very noisy textures lose more than the usual level of high quality: one colour texture and five normal maps of Sponza. No format of this size does better. In the picture, the difference stays below the limits on the Apple M5, where this record was measured. On an RTX 2080 Super the picture from the camera that was not used for tuning misses both limits of REQ-RND-025 by a little: a mean difference of 1.01% where 1% is allowed, and FLIP 0.0201 where 0.02 is allowed (#181, open).
- Loading still waits for all textures. Loading in the background and streaming come after this, and use the same files.
