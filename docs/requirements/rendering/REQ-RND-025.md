# REQ-RND-025: Textures stay compressed in the memory of the GPU

| Field | Value |
|---|---|
| ID | REQ-RND-025 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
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

Criteria 1, 2 and 8 to 10 with `vibe-benchmark`, which reports the memory of the textures. Criteria 3 to 6 with `vibe-reference`. Criteria 7, 11 and 12 with tests. The tests are named here when they exist.

## Notes

The test set of criteria 3 to 5 is all textures of the base scene of Sponza, and the materials `Rock051` and `Wood051` of ambientCG, which are not used for tuning.

Where the limits come from:

- Pranckevičius gives more than 42 dB for formats of high quality, for the brightness alone. The average over the test set has to be above that.
- The limits for single textures are lower, because no format with 1 byte per pixel reaches 42 dB in `roof_tiles_01`, or 2° in four normal maps, with any encoder that was tried. The study has the numbers. The alternative is to keep such textures uncompressed, which costs about 0.2 GiB in Sponza.
- No published limit was found for normals and roughness. Those limits are what the best format of the study reaches, with little room.
- The limits for memory, time and picture come from the measurements of the study, with some room. Criterion 2 is an estimate: 1.5 GiB for textures, and up to 1.5 GiB for the rest.

Not covered: loading in the background, streaming, HDR textures, phones and the web.
