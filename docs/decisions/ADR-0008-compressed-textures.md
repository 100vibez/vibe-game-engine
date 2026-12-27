# ADR-0008: Textures are compressed once, and stay compressed on the GPU

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Serves | REQ-RND-025, REQ-RND-026, REQ-ASSET-031 (amendments of 2026-12-26) |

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

## Amendment of 2026-12-26 (issue #1308): a normal map with 16 bits is not compressed

**What was wrong.** Every picture was cut to 8 bits for each channel when it was decoded, before this record's process began. The table of the decision gives a normal map BC5 or RG8, which both have 8 bits for X and for Y. A direction then has steps of 1/127.5, and a nearly flat surface has two or three directions in all: a highlight on it shows them as lines. A file with 16 bits made no difference and gave no message.

**Decision.** A normal map from a file with 16 bits for each channel keeps them, and is not compressed (REQ-ASSET-031). The table gets a row:

| What the texture holds | Format | Without that format |
|---|---|---|
| Normals from a file with 16 bits: X and Y | RG16, whole numbers | RG16, floats |

- **The file decides, and the picture's settings can decide otherwise.** `"normal_bits": "eight"` in `import` of the picture's `.vmeta` file gives the map of before: 8 bits, compressed. The setting has two values, `"file"` (the default) and `"eight"` (`PictureSettings::normal_bits`, `NormalBits`). The line of the log that reports the memory of such a map names the setting. The editor has no place for the import settings of a picture, so the setting is written by hand like the others of that file.
- **A file with 16 bits that holds values of 8 bits** is taken as a file with 8 bits: when every value in it is a multiple of 257, it is a picture of 8 bits that a program wrote with 16, and 16 bits would cost four times the memory for nothing. It is seen in one pass when the file is decoded, and the log says so.
- **Only the normal map.** Colours, roughness, metalness and occlusion of a file with 16 bits are cut to 8 as before. No case was found in which they show steps, and each would cost the same memory.
- **Smaller sizes** are made from the exact directions, not from rounded pixels, and are kept with the full size in the same KTX2 file as the other textures, with the format of 16 bits. The name of that file says that the map has 16 bits, so a changed setting makes another file.
- **New in the public interface:** `GpuTexture::channel_bytes` (1, or 2 for such a map; a number with its low byte first), `GpuTexture::pixel_bytes`, `PictureSettings::normal_bits`, `ImportSettings::normal_bits`, `NormalBits`, and in the engine `TextureSettings::fine_normals` with `FineNormals`.

**On the GPU.** The format of whole numbers with 16 bits is an optional feature of a device. It is asked for when the device is created, like the BC formats, only of a device that has it and can mix the pixels of such a texture: a driver may offer the formats without that, and though no such desktop driver is known, a normal map that cannot be mixed is of no use. `wgpu` 31 has it on native devices only (`Features::TEXTURE_FORMAT_16BIT_NORM`), so no browser has it. A device without it gets the same numbers as floats of 16 bits, which every device reads and mixes. The floats are made by the thread that makes the texture, not by the one that draws. The shader reads a number from 0 to 1 from both, so there is still one kind of shader. A float of 16 bits has 11 bits between a half and one and 12 between a quarter and a half, so X and Y above zero have steps of 1/1,024 and those below zero steps of 1/2,048, where 8 bits have 1/127.5 and 16 bits 1/32,767.5.

`TextureSettings::fine_normals` is `Best` (the default) or `Floats`, which uses the floats on every device. A game that also ships for the browser sees on the desktop what the browser shows, and the picture test of the floats does not need a device without the format.

**Memory.** Four bytes for each pixel in both forms, and a third more with the smaller sizes. Calculated from the bytes of a pixel, not measured on a device, in millions of bytes as the log gives them:

| Map | 16 bits | 8 bits, BC5 | 8 bits, not compressed |
|---|---|---|---|
| 2,048 x 2,048 | 22.4 MB | 5.6 MB | 11.2 MB |
| 4,096 x 4,096 | 89.5 MB | 22.4 MB | 44.7 MB |

While such a map is made, its thread holds more than the map: the pixels of the file with 16 and with 8 bits, the full size as numbers with a point, and its bytes. For a map of 4,096 x 4,096 that is about 0.44 GB at the highest (calculated), for the time of the making. Each size becomes bytes as soon as it is made, so only one size is held as numbers with a point.

**Measured.** A shiny surface (roughness 0.07) with a map whose slope goes evenly from -0.0128 to 0.0128, the slope of the water of issue #1308, across 116 columns of the picture, on an RTX 2080 SUPER. The largest step of the highlight from one column to the next, as a part of its range of about 54 of 255 levels:

| Form | Largest step |
|---|---|
| Whole numbers of 16 bits | 3.7 %, the steepest part of the smooth highlight itself |
| Floats of 16 bits, as in a browser | 16.3 %: a step of 3 to 8 levels every five columns, on the side where X is above zero |
| 8 bits | 83 % of a range of only 20 levels: two flat bands, without the top of the highlight |

The floats were measured on the desktop with `FineNormals::Floats`, not in a browser.

**Options that were not taken.**

- *A warning, and 8 bits as before.* The issue names it as the smaller repair. An artist who saves a map with 16 bits has done what the surface needs; the engine should use it.
- *16 bits for every map.* Four times the memory for every normal map of a scene, where only gentle and shiny surfaces gain.
- *A third value that keeps 16 bits and compresses.* No format of the table has more than 8 bits for a channel.
- *Directions with a sign in the floats.* Not taken in this amendment, and taken in the next one below (issue #1437).
- *Floats of 32 bits.* They would show no steps. A device can mix their pixels only with an optional feature (`FLOAT32_FILTERABLE`), so they cannot be the form for every device, and they need twice the memory: 44.7 MB for a map of 2,048 x 2,048.

## Further amendment of 2026-12-26 (issue #1437): the floats hold the direction with its sign

**What was wrong.** The floats of the amendment above held the same numbers as the whole numbers, from 0 to 1. A float of 16 bits has 11 bits between a half and one, and that is where a level surface lies: half of the range, the coarsest part of it. Every browser takes the floats, and a shiny, gentle surface showed their steps.

**Decision.** The floats hold X and Y of the direction themselves, from -1 to 1: twice the number of the file less one, which is what the shader made of the number before. The steps of a float are finest around zero, and zero is a level surface. Within 0.03 of zero the floats are finer than the whole numbers of 16 bits; nowhere are they coarser than 1/2,048, which is half the step that they had before above zero.

**The shader has to know which form is bound.** A texture of whole numbers, of 8 or of 16 bits, compressed or not, still holds 0 to 1. The form is a property of the texture and not of the material, and is known only when the map arrives, so:

- The row of an object has one more bit in its texture flags, `TextureFlags::NORMAL_HAS_SIGN` (bit 5). The surface shaders of both paths read the map through one function, `normal_xy` in `texture_mapping.wgsl`, which takes the stored value as it is when the bit is set and makes twice the value less one when it is not. A material that hides the repeats of its maps mixes several reads of the normal map; each of them goes through the same function before they are mixed.
- The engine sets the bit where it binds the textures of a material, from the format of the normal map that it binds, and keeps it with the bound textures in both of its caches. The bound textures of a material are dropped when one of its pictures arrives or is made again, and the rows are written again with them, so a row never says one form while the other is bound.
- Only the format of the floats means a sign (`Fine::has_sign`). The default normal map and every packed map hold 0 to 1.

**Measured.** The surface of the amendment above, and the same with a roughness of 0.03, which is near a mirror. The largest step of the highlight from one column to the next, as a part of its range:

| Form | Roughness 0.07, RTX 2080 SUPER | Software driver | Roughness 0.03, RTX 2080 SUPER | Software driver |
|---|---|---|---|---|
| Whole numbers of 16 bits | 3.7 % | 3.6 % | 6.8 % | 6.9 % |
| Floats from 0 to 1, as before | 16.6 % | 13.9 % | 30.8 % | 26.1 % |
| Floats with a sign | 3.8 % | 3.6 % | 7.3 % | 6.9 % |

The range of the highlight is about 54 of 255 levels with a roughness of 0.07 and about 100 with 0.03. On an Apple M5 the whole numbers give 3.8 % and the floats 3.9 % with a roughness of 0.07, and 6.3 % and 7.0 % with 0.03. No browser was used: the floats were asked for on the desktop with `FineNormals::Floats`.

**Options that were not taken.**

- *A second set of shaders for the floats.* The form would then choose the pipeline of an object, and a map that arrives would change it. One bit in a row that is written anyway costs one test in the shader.
- *The sign as a property of the material.* The material does not know the form: the device decides it, and a picture can be replaced by one of another form.

**Limits.**

- The time of the test in the shader was not measured.
