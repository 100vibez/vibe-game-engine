# ADR-0008: Textures are compressed once, and stay compressed on the GPU

| Field | Value |
|---|---|
| Status | Proposed |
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

1. **The `ctt` library with BC7F and AMD Compressonator.** Built from C++ source. MIT and Apache 2.0.
2. **The `ctt` library with the encoders of Intel and bc7e.** They come as prebuilt binaries, or need another compiler. No visible gain.
3. **Our own encoders.** BC5 is simple, and BC7 is not.

## Decision

Option 3 for the format, option 2 for the time, option 1 for the encoder.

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
- The encoder is a feature of `vibe-assets`. A game that ships finished files does not need it.

## Consequences

- A new dependency, `ctt` 0.6.1, which needs a C++ compiler to build. It takes about 17 s to build on an Apple M5.
- The first start with a large scene is slower than today, and all later ones are faster.
- An image that holds occlusion, roughness and metalness becomes two textures with 1.5 bytes per pixel together.
- Phones and the web need ASTC or ETC2 later. The table above gets a column for them.
- A few very noisy textures lose more than the usual level of high quality: one colour texture and five normal maps of Sponza. No format of this size does better. In the picture, the difference stays below the limits.
- Loading still waits for all textures. Loading in the background and streaming come after this, and use the same files.
