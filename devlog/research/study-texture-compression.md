# Study: Compressed Textures

| Field | Value |
|---|---|
| State | Done for desktop. Built, see section 7 |
| Started | 2026-12-04, issue #163 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md) and [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |
| Leads to | [ADR-0008](../../docs/decisions/ADR-0008-compressed-textures.md), REQ-RND-025, REQ-RND-026 |

## Question

In which form do textures lie in the memory of the GPU, so that large scenes fit, the picture stays the same, and loading is fast?

## Today

Every texture is stored with 4 bytes per pixel, whatever it holds. The 72 textures of the base scene of Intel Sponza take 6.00 GiB with their mipmaps. On an RTX 2080 Super with 8 GB the engine stops with `Out of Memory` ([measurement](../measurements/2026-12-rtx-2080-super/README.md)). At each start, all PNG files are decoded and all mipmaps are made again.

## 1. Sources

| Source | Read |
|---|---|
| Pranckevičius (Unity): [*Texture Compression in 2020*](https://aras-p.info/blog/2020/12/08/Texture-Compression-in-2020/) | The text. The numbers of each encoder are in an interactive chart that was not read |
| Unity manual: [*Choose a GPU texture format by platform*](https://docs.unity3d.com/Manual/texture-choose-format-by-platform.html) | The page |
| Reed: [*Understanding BCn Texture Compression Formats*](https://reedbeta.com/blog/understanding-bcn-texture-compression-formats), 2012 | The page. Without measurements |
| Castaño: [*Normal Map Compression Revisited*](https://www.ludicon.com/castano/blog/?p=1602), 2026 | The page. Without a comparison of BC5 and BC7 in numbers |
| [Basis Universal](https://github.com/BinomialLLC/basis_universal) 2.5 | The readme, about half |
| [`ctt`](https://github.com/cwfitzgerald/ctt) 0.6.1, a Rust library over six encoders | The readme, the interface, the build |
| `wgpu` 30.0.2 | The code about compressed formats |

**Not found:** the default formats of Unreal Engine. The page of Epic about formats does not name them.

### What they establish

- **BC7 and ASTC 4×4** (1 byte per pixel) are the formats of high quality, with more than 42 dB. BC1 and ASTC 6×6 are medium, with 35 to 40 dB (Pranckevičius).
- **BC5** (1 byte per pixel, two channels) is the usual format for normal maps on desktop. It stores X and Y with about 10 to 11 bits, and the shader calculates Z (Castaño, Reed).
- Unity recommends BC1 for colours without transparency, and BC7 for colours with it, on desktop.
- Desktop GPUs read the BC formats. ASTC belongs to phones and Apple. An Apple M5 reports all three families: BC, ETC2 and ASTC (asked with `wgpu`).

## 2. Candidates

| | Candidate | Bytes per pixel |
|---|---|---|
| 0 | RGBA8, as today | 4 |
| A | BC1 for everything | 0.5 |
| B | BC7 for everything | 1 |
| C | **BC7 for colours, BC5 for normals, and BC5 for roughness with metalness** | 1 |
| D | ASTC 4×4 | 1 |
| E | ASTC 6×6 | 0.44 |

Not compared here:

- **ETC2**, because it is for old phones.
- **Files that change their format while loading** (Basis Universal). They make one file serve all platforms. That matters for the web and for downloads, and not for memory.
- **An encoder on the GPU** (`block_compression`). The work is done once for each file, and the fastest encoder of the CPU is fast enough.
- **Neural compression, streaming and virtual textures.** They decide which part of a texture is in memory, or replace the format. They are topics of their own, and streaming needs the result of this study.

## 3. Comparison

Apple M5, all cores. The first three tables use six materials of Sponza at 4096×4096, and two of ambientCG at 1024×1024 (`Rock051`, `Wood051`), on which nothing was tuned. Candidate C was then measured on all textures. All programs were written for this study and are not in the repository.

### Colours

PSNR over red, green and blue, in dB. More is better.

| Format | Encoder | Sponza | Worst file of Sponza | Worst of the other two | Mpix/s |
|---|---|---|---|---|---|
| BC7 | BC7F | 50.0 | 45.7 | 42.1 | 156 |
| BC7 | Intel, fastest | 50.0 | 45.7 | 41.4 | 206 |
| BC7 | bc7e, normal | 50.3 | 45.8 | 41.7 | 29 |
| BC7 | Intel, normal | 51.3 | 46.2 | 43.6 | 8 |
| BC1 | Intel | 40.5 | 35.1 | 34.9 | 325 |
| ASTC 4×4 | astcenc, fast | 51.7 | 47.2 | 43.1 | 58 |
| ASTC 6×6 | astcenc, fast | 43.1 | 36.7 | 36.0 | 74 |

### Normals

Angle between the normal of the file and the one that the shader gets, in degrees. Less is better.

| Format | Encoder | Average, Sponza | Worst file of Sponza | Worst of the other two | Mpix/s |
|---|---|---|---|---|---|
| BC5 | Intel or AMD | 1.15 | 1.66 | 1.59 | 430 to 470 |
| BC7, X and Y | bc7e, normal | 1.51 | 2.16 | 2.00 | 8 |
| BC7, all three | bc7e, normal | 1.59 | 2.25 | 1.99 | 7 |
| ASTC 4×4 | astcenc, fast | 1.39 | 2.05 | 1.96 | 6 |

BC5 is the best and by far the fastest. Calculating Z costs 0.07° on average in Sponza, and 0.76° in `Rock051`. Single pixels are wrong by up to 130°, also without any compression: in some files of Sponza, up to 0.7% of the normals point into the surface, which two channels cannot store.

### Roughness and metalness

PSNR of the roughness in dB, and the largest error of a single pixel. Six files of Sponza.

| Format | Encoder | Roughness | Worst file | Largest error, of 255 | Mpix/s |
|---|---|---|---|---|---|
| BC5 | Intel | 43.4 | 38.4 | 17 | 476 |
| BC7 | BC7F | 44.1 | 36.7 | 88 | 146 |
| BC7 | bc7e, normal | 46.7 | 40.2 | 40 | 9 |
| BC1 | Intel | 36.1 | 30.9 | 129 | 328 |

BC5 has the smallest largest error, because no channel disturbs another one.

### All textures with candidate C

BC7F for colours, AMD Compressonator for the rest. 25 colour, 23 normal and 24 roughness textures of Sponza, and two colour and two normal textures of ambientCG.

| | Textures | Average | Worst | Textures beyond the usual level |
|---|---|---|---|---|
| Colours | 27 | 48.1 dB | 37.9 dB (`roof_tiles_01`), then 42.1 dB | 1 below 42 dB |
| Normals | 25 | 1.65° | 3.5° (`stone_01_tile`), 2.9°, 2.8°, 2.5°, 2.05° | 5 above 2° |
| Roughness | 24 | 42.5 dB | 38.4 dB | none was defined |

**The worst textures are a limit of the formats and not of the encoder.** They are nearly noise from pixel to pixel.

- `roof_tiles_01`: the slowest setting of Intel reaches 41.2 dB at 7 Mpix/s, bc7e at its slow setting 38.7 dB, and ASTC 4×4 40.7 dB. No format with 1 byte per pixel reached 42 dB.
- The four worst normal maps: BC5 is the best in each of them. BC7 and ASTC are wrong by 3.2° to 4.9° there.

Only a texture without compression would be better in these cases.

### The picture

Sponza with everything (`sponza-full`), at 1920×1080 with one point per pixel, against the same picture without compression. The second camera is the one of `occlusion-unseen`. The textures were compressed, decoded again and given to the engine of today. So the smaller mipmaps come from the decoded picture and are not compressed themselves, and BC5 loses its additional bits. The first makes the result look better than it will be, and the second worse.

| Textures | Encoder | Mean difference | FLIP | Memory |
|---|---|---|---|---|
| **C** | **BC7F and AMD** | **0.41%, 0.62%** | **0.012, 0.013** | **1.50 GiB** |
| C | bc7e and Intel | 0.40%, 0.61% | 0.011, 0.012 | 1.50 GiB |
| B, with BC5 for normals | bc7e and Intel | 0.40%, 0.61% | 0.011, 0.012 | 1.50 GiB |
| B, with BC5 for normals | Intel, fastest | 0.42%, 0.63% | 0.012, 0.013 | 1.50 GiB |
| A | Intel | 1.12%, 1.39% | 0.066, 0.071 | 0.76 GiB |

- Brightness changes by 0.05% with C, and by 0.8% with A. The picture of A has visibly other colours.
- The slow encoders make no difference that can be seen.
- For comparison: the engine is 16.3% away from the path tracer in this scene.

### Time and size

All 72 textures of Sponza with their mipmaps, with candidate C and the encoders BC7F and AMD:

| | Today | Compressed |
|---|---|---|
| Memory of the GPU | 6.00 GiB | 1.50 GiB |
| First time: compress | none | 6.2 s, after decoding |
| Each start: read the files and decode them | 1.2 s, and then the mipmaps | 0.2 s, with the mipmaps |
| Files | 1.89 GiB (PNG) | 1.13 GiB (`zstd`) |

The files were already in the memory of the system. A first read from the disk takes longer in both cases.

## 4. What was learned on the way

- **An encoder can drop transparency.** The decals of Sponza became opaque when the image was declared opaque, and the whole picture was 6.6% darker. Whether an image has transparency has to be found out from its pixels.
- **BC formats need a width and height that are multiples of 4.** `wgpu` refuses others. Such textures have to stay uncompressed, or be scaled.
- **The smaller mipmaps of normal maps** have to be brought back to length 1 before X and Y are stored, because Z is calculated from them. Today the average is stored as it is.

## 5. Not measured

- The roughness of the materials of ambientCG.
- Other machines. The time to compress on the Intel i7-9700K of the RTX machine is not known.
- The speed of drawing. Smaller textures need less traffic to the memory, but the engine cannot use them yet.
- Mipmaps that are compressed themselves, in motion.
- Light maps and HDR textures (BC6H). The engine has none that are loaded as a material.

## 6. Result

Candidate **C**. BC1 would save another 0.7 GiB, but changes the colours.

The encoders of this section were replaced, see below.

## 7. After the study: encoders without C++, and what the engine showed

The maintainer did not want a dependency that needs a C++ compiler. Two encoders in Rust were compared with `ctt` on all textures of the test set, on an Apple M5:

| | `ctt` (BC7F, AMD) | `block_compression` | `texture-compressor`, fast |
|---|---|---|---|
| Needs a C++ compiler | yes | no | no |
| All textures of Sponza, once | 6.1 s | 3.6 s | 6.7 s |
| Colours, average and worst | 46.9 dB, **19.4 dB** | 47.9 dB, 40.1 dB | 48.0 dB, 39.5 dB |
| Normals, average and worst | 1.65°, 3.5° | 1.65°, 3.5° | 1.54°, 3.2° |
| Roughness, average and worst | 42.5 dB, 38.4 dB | 42.5 dB, 38.4 dB | 43.3 dB, 39.2 dB |

- The 19.4 dB of `ctt` are the decals of Sponza: BC7F changes the colour below transparent pixels. The first comparison of this study had left transparency out of that number.
- `block_compression` compresses colours twice where it is needed: with its fastest setting, and again with more care below 42 dB. That happened for 2 of 25 colour textures of Sponza.
- Both are built into the engine behind one interface (ADR-0008).

**The picture with compressed mipmaps is further away than section 3 said.** There, the smaller mipmaps came from the decoded picture. In the engine, each level is compressed, and at 1920×1080 most of the screen shows smaller levels.

| Sponza, against uncompressed textures | Camera of `sponza-full` | Camera that was not used for tuning |
|---|---|---|
| Everything compressed, `block_compression` | 0.89%, FLIP 0.018 | **1.29%, FLIP 0.020** |
| Everything compressed, `texture-compressor` | 0.85%, FLIP 0.018 | **1.21%, FLIP 0.020** |
| Only colours compressed | | 0.55%, FLIP 0.016 |
| Only normals compressed | | 0.88%, FLIP 0.010 |
| Only normals, with the best setting | | 0.81%, FLIP 0.009 |
| Only roughness compressed | | 0.10%, FLIP 0.003 |
| Normal maps above 2.5° stay uncompressed, `block_compression` | 0.78%, FLIP 0.017 | 0.92%, FLIP 0.018 |
| The same, `texture-compressor` | 0.75%, FLIP 0.017 | 0.89%, FLIP 0.018 |

- The limit is 1% and 0.02. With everything compressed, the second camera misses it, with any setting of the encoders.
- Most of the difference comes from normal maps, and a slower encoder does not help: it is a limit of BC5 with very noisy maps.
- So a normal map that would be more than 2.5° away stays uncompressed: 4 of 23 in Sponza, for 67 MB more. The value was chosen with the textures and the first camera. The second camera only checked it.
- The room that is left at the second camera is small: 0.92% of 1%.

Measured with the engine, Apple M5, `block_compression`:

| | Uncompressed | Compressed |
|---|---|---|
| Textures of Sponza on the GPU | 4,340 MB | 1,678 MB (1.56 GiB) |
| Time for the textures at a start | 2.3 s | 0.43 to 0.47 s, and once 0.66 s while the machine was busy |
| The first start | | 5.4 s for the textures, 4.9 s longer than a later start |
| Frames per second, same session | 72 to 78 | 82 to 86 |

The uncompressed number is smaller than the 6.00 GiB of section 3, because the engine now keeps two channels of normals and of roughness with metalness also without compression.

With `texture-compressor`, the first start takes 9.6 s longer than a later one, and in one of three runs 10.3 s, where 10 s are allowed.
