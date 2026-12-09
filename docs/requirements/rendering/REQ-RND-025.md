# REQ-RND-025: Textures stay compressed in the memory of the GPU

| Field | Value |
|---|---|
| ID | REQ-RND-025 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #163; step 6 of the Renderer Design; `devlog/research/study-texture-compression.md` |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

Textures of materials SHALL be kept in a compressed format in the memory of the GPU, without a visible change of the picture.

## Rationale

Textures take 4 bytes per pixel. Intel Sponza needs 6.00 GiB for them, and does not start on a GPU with 8 GB.

## Acceptance criteria

Memory:

1. The textures of the base scene of Sponza take at most 1.6 GiB.
2. The base scene is drawn at 1920×1080 on an RTX 2080 Super with 8 GB while a desktop is in use, and the engine uses at most 4 GiB of the memory of the card.

Quality, against the same texture or picture without compression:

3. Colours (PSNR over red, green and blue): at least 45 dB on average over the test set, and at least 37 dB for each texture.
4. Normals (average angle of a texture): at most 2° on average over the test set, and at most 4° for each texture.
5. Roughness (PSNR): at least 42 dB on average over the test set, and at least 38 dB for each texture.
6. Sponza from two cameras, one of which was not used for tuning: a mean difference of at most 1%, and FLIP of at most 0.02.
7. Transparent and cut-out textures keep their transparency.

Time, on an Apple M5:

8. The first start with Sponza takes at most 10 s longer than a later one.
9. At a later start, the textures of Sponza are read and decoded in at most 0.5 s, when the files are in the memory of the system. The source images are not decoded.
10. Sponza is not drawn more slowly than without compression.

Behaviour:

11. When a source image changes, the new one is seen at the next start, without deleting files by hand.
12. Textures with sides that are not multiples of 4, and all textures on a GPU without the BC formats, are drawn uncompressed and look the same.

## Verification

Measured on an Apple M5 with both encoders of the engine, and criteria 3 to 6 again on an RTX 2080 Super (Linux, Vulkan) after issue #181. Tests of pictures are in `crates/vibe-engine/tests/render_features/textures.rs`, and tests of the importer in `crates/vibe-assets/src/gpu_texture/importer/tests.rs`.

| Criterion | How | Result |
|---|---|---|
| 1 | `vibe-benchmark sponza` | 1,678 MB, which is 1.56 GiB |
| 2 | `vibe-benchmark sponza` on that card, issue #170 | At most 3,437 MiB on the card, of which the desktop held 701 MiB before the start, so about 2.7 GiB for the engine. See `devlog/measurements/2026-12-rtx-2080-super/README.md` |
| 3 to 5 | `vibe-reference textures`, which fails when a limit is missed | Colours 47.9 dB and 40.1 dB, normals 1.6° and 3.5°, roughness 42.6 dB and 38.3 dB. `texture-compressor`: 48.0 and 39.5, 1.5° and 3.2°, 43.5 and 39.1. RTX 2080 Super, Sponza only, after #181: colours 48.0 dB and 40.1 dB, normals 1.53° and 3.19°, roughness 43.3 dB and 39.4 dB. `texture-compressor`: 48.0 and 39.5, 1.56° and 3.24°, 43.1 and 39.1 |
| 6 | `vibe-reference textures` | 0.78% and 0.92%, FLIP 0.017 and 0.018. `texture-compressor`: 0.75% and 0.89%, FLIP 0.017 and 0.018. RTX 2080 Super after #181: 0.75% and 0.93%, FLIP 0.0179 and 0.0194. `texture-compressor`: 0.78% and 0.97%, FLIP 0.0185 and 0.0199 |
| 7 | `every_encoder_draws_what_the_uncompressed_texture_shows` | |
| 8 | `vibe-benchmark sponza --first-start`, and again without the option | 4.9 s longer. `texture-compressor`: 9.6 s, and 10.3 s in one of three runs, so **not met reliably** with it |
| 9 | The time of the textures in the same report | 0.43, 0.45 and 0.47 s, and 0.66 s in a run while other work used the machine. **Not met reliably** |
| 10 | `vibe-benchmark sponza`, and with `--textures=off` | 82 to 86 FPS, and 72 to 78 without compression |
| 11 | `a_changed_image_or_encoder_is_compressed_again`, `an_image_is_compressed_once` | |
| 12 | `a_size_that_has_no_whole_blocks_is_drawn_as_it_is`, `sizes_that_are_not_whole_blocks_stay_uncompressed`. A GPU without the BC formats was not available | |

Criterion 2 is measured (issue #170). On the same RTX 2080 Super, criterion 6 is missed by a little with `block_compression`, which the engine uses by default: the picture from the camera that was not used for tuning gives a mean difference of 1.01% and FLIP 0.0201, while `texture-compressor` gives 0.97% and 0.0199 (issue #181). The status becomes `Verified` when criterion 6 is met on that card, and criteria 8 and 9 on a machine that does nothing else.

The numbers of the Apple M5 were measured before #181, which changed the BC4 and BC5 blocks of `block_compression` (see Notes). Criteria 8 and 9 have not been measured since: the first start with `block_compression` may take longer, because the new BC4 and BC5 encoder searches more.

## Notes

The test set of criteria 3 to 5 is all textures of the base scene of Sponza, and the materials `Rock051` and `Wood051` of ambientCG, which are not used for tuning.

Where the limits come from:

- Pranckevičius gives more than 42 dB for formats of high quality, for the brightness alone. The average over the test set has to be above that.
- The limits for single textures are lower, because no format with 1 byte per pixel reaches 42 dB in `roof_tiles_01`, or 2° in four normal maps, with any encoder that was tried. The study has the numbers. The alternative is to keep such textures uncompressed, which costs about 0.2 GiB in Sponza.
- No published limit was found for normals and roughness. Those limits are what the best format of the study reaches, with little room.
- The limits for memory, time and picture come from the measurements of the study, with some room. Criterion 2 is an estimate: 1.5 GiB for textures, and up to 1.5 GiB for the rest.

Four normal maps of Sponza stay uncompressed, because compressed they would be more than 2.5° away on average, and the picture would miss criterion 6 (ADR-0008). On the RTX 2080 Super, the measure of the importer found three of them, with both versions of the BC5 encoder of #181: `arch_stone_wall_01`, `col_1stfloor` and `stone_01_tile`. `col_1stfloor` is at 2.501° with the new one, just above the limit.

Issue #181: on the RTX 2080 Super, `block_compression` missed criterion 6 from the second camera with 1.01% and FLIP 0.0201, while `texture-compressor` met it with 0.97% and 0.0199. Mixing the two encoders showed the cause: with the BC5 normal maps of `block_compression` and everything else of `texture-compressor`, the picture gave 1.01% and 0.0203, and with only its colours or only its roughness, it met the limit. The library takes the smallest and the largest value of a block as the ends of BC4 and BC5. The engine now makes these blocks itself: it moves the ends by least squares, tries a few ends around them, and tries the form with 0 and 255. Normal maps came from 1.68° to 1.53° on average, roughness from 42.3 dB to 43.3 dB, and the picture from the second camera from 1.01% to 0.93%, FLIP from 0.0201 to 0.0194. Colours did not change. Why both encoders give higher numbers on that card than on the Apple M5 is not known.

Not covered: loading in the background, streaming, HDR textures, phones and the web.
