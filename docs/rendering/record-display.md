# Tone Mapping and the Display

This page belongs to the [Renderer Record](record.md). It covers the last steps of a frame: tone
mapping, fast smoothing (FXAA) and the output to the screen, including HDR displays. The passes
before them, which work on the picture in HDR, are on [Post-Processing in HDR](record-post.md). It
was read from `develop` at commit `6f12e7e` (22 December 2026). Paths are relative to
`crates/vibe-renderer/src/` unless they start with `crates/`; `docs/`, `devlog/` and `tools/` are at
the root of the repository.

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  dhdr(["display_hdr"]):::res ==> tonemap["tonemap"]
  ins(["exposure buffer, local-exposure grid,<br/>bloom (previous page)"]):::res --> tonemap
  tonemap ==> out(["output<br/>swapchain"]):::res
  tonemap -.-> ldr(["ldr_output<br/>Rgba16Float"]):::res --> aa["aa (FXAA)<br/>or to_display"]:::optional --> out
```

The dashed box is added by a setting. The dotted arrow is taken only when FXAA or a game feature
after tone mapping needs `ldr_output` (`pipeline_builder/post.rs:252-404`). The
[frame page](record-frame.md#passes-in-frame-order) gives the order of all features.

## Tone mapping

### How it works

- **Curve.** The scene is read with `textureLoad`, bloom with a linear sampler; then
  `curve(max(light·exposure·auto, 0))` per RGB channel, clamped to [0, 1]
  (`shaders/tonemapping.wgsl:247-284`). Curves: Reinhard, Reinhard extended, the ACES fit of
  Narkowicz (a 2.51, b 0.03, c 2.43, d 0.59, e 0.14), Hable "Filmic" (`uncharted2`), AgX (Rec.2020,
  inset, log2 over -12.47393..4.026069, a 6th-order polynomial, outset, power 2.2) and Linear
  (`shaders/tonemapping.wgsl:104-208`). An unknown mode falls back to ACES (`:235-238`).
- **Grading.** With a `SceneGrade` in the scene, `graded` in `shaders/tonemapping.wgsl` runs on the
  exposed light directly before the curve: a white balance by one Bradford matrix (`grading/white.rs`),
  tints for three zones in stops around 0.18, a power of the brightness, and saturation. Colours that
  would leave sRGB are drawn towards grey. Without it, or at its defaults, only one number is tested
  (ADR-0178).
- **Vignette.** With one in the scene, `vignette.wgsl` multiplies the exposed light by the fourth power
  of the cosine of the angle to the middle of the view, before the grading. Without it
  `vignette_none.wgsl` stands in its place (ADR-0180).
- **Film grain.** `grain.wgsl` belongs to the pass that writes the output: tone mapping, or else
  `aa` or `to_display`. It reads one texel of a 256 × 256 `Rgba8Snorm` tile per pixel, in blocks of 128
  from random places, and adds it to the root of the light. The tile is made on the processor for the
  height of the display, in four steps over four frames (`film/tile.rs`, `film/grain.rs`, ADR-0180).
- **Sharpness.** `sharpen.wgsl` is part of tone mapping and works on the light of the picture before
  the glow, with the weight of RCAS (ADR-0207). At 0, the default, it reads nothing.
- **Dithering.** `rounding.wgsl` is the last step of the pass that writes the output, after the
  grain: of tone mapping, or else of `aa` or `to_display`, and tone mapping then writes light as
  floats without it (`rounding/last.rs`, ADR-0188, amendment of 2026-12-26). It
  adds triangular noise of one step of the target to each side to the encoded colour, and rounds
  the colour to a whole step itself, so that the rounding of the target changes nothing. The noise is one
  texel of a 64 × 64 `R8Unorm` tile per pixel, the same for red, green and blue; the tile was made by
  the void-and-cluster method and is kept as its 4096 bytes (`rounding/mask.rs`). `Still`
  reads the tile at the same place in every frame, `NewEachFrame` at another, `Off` rounds to the
  nearest step. A target of floats and a debug view have none (`rounding.rs`, ADR-0188).
- **Encode.** `linear_to_srgb` runs only for a target without the sRGB suffix
  (`pass/tonemap_pass.rs:99-103`, `shaders/tonemapping.wgsl:261-275`).
- **Target.** `ldr_output` when FXAA or a late game feature follows, else the output
  (`pipeline_builder/post.rs:257-300`). Into `ldr_output` it writes light after the curve, from 0 to
  1, not encoded and not rounded (`pass/tonemap_pass.rs`, `before_a_last_pass`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `tonemapping` | `ACES` (`pipeline_config.rs:249`); `for_2d()`: `None` (`:324`) | `ACES` (`render_choices.rs:140`) | none |
| `dithering` | `Still` (`rounding.rs`, the mark `#[default]`); `for_2d()`: `Off` | `Still` | none |
| `sharpness` | 0 (`pipeline_config.rs`) | 0 | none |

`SceneGrade` (the grading, and a tone curve other than the project's: `tone_curve`, `AsProject` by
default) and `SceneFilm` (grain, vignette, and a dithering or a sharpness other than the project's) are settings
of the scene, with none by default and no tiers.

Options: `None`, `Reinhard`, `ACES`, `Filmic`, `AgX` (`pipeline_config.rs:22-34`).

### Inputs, outputs and limits

Reads `display_hdr`, bloom, the grid and the exposure buffer; one full-screen draw into the surface
format at display size (`pipeline_builder/post.rs:244-277`). The result is SDR in [0, 1]
(`shaders/tonemapping.wgsl:259`).

### Requirements and decisions

REQ-RND-119 "A scene chooses its tone curve", Implemented; ADR-0197 (#1336), proposed: the scene's
choice, `AgX` as the curve that keeps the hue, and the numbers by kind of scene. No requirement
for the curves themselves. REQ-RND-098 "A scene sets the colours of its picture",
Implemented; ADR-0178 (#1340), accepted 2026-12-25 (#1352). REQ-RND-101 "A scene has film grain and a vignette",
Implemented; ADR-0180 (#1351), accepted 2026-12-25 (#1352). ADR-0125 calls the default "the fit of Narkowicz (2016), per
channel and clamped" (`docs/decisions/ADR-0125-local-exposure-from-a-bilateral-grid.md:14`).

### Tests and measured costs

`agx_keeps_the_hue_of_bright_colours`, `tone_mapping_keeps_detail_in_bright_areas`,
`colours_stay_neutral` (`crates/vibe-engine/tests/render_features/post_processing.rs:239-272`), unit
tests in `tonemapping.rs`. The curve of a scene: `req_rnd_119_*` (`…/scene_tone_curve.rs`); the pass
took 0.075 ms with ACES and 0.078 ms with AgX in a street at night, and 0.055 and 0.070 ms on a
colour chart by day, at 2560×1440 on an RTX 2080 Super (25 December 2026, ADR-0197). Grading: `req_rnd_098_*` (`…/scene_grade.rs`, `grading/tests.rs`); it adds
0.013 to 0.023 ms to 0.066 ms at 2560×1440 on an RTX 2080 Super (24 December 2026, ADR-0178). Film: `req_rnd_101_*` (`…/scene_film/`, `film/tests.rs`); grain and
vignette add 0.022 to 0.030 ms in the same setting (ADR-0180). RTX 2080 Super, Vulkan, 1920×1080, Sponza: 0.17 ms; the M5 in the same
table 0.33 / 0.31 ms (`devlog/measurements/2026-12-rtx-2080-super/README.md:169`). M5, 1920×1080:
0.29 ms (`devlog/measurements/2026-12-m5-lamps/README.md:126`). RTX 2080 Super, 21 December 2026:
30.7 µs (`devlog/measurements/2026-12-activation/README.md:57`).

### Known limits

- `Tonemapping` offers no Reinhard extended, which the shader has (`pipeline_config.rs:22-34`,
  `shaders/tonemapping.wgsl:114-119`). The enum's own default is `None` (`pipeline_config.rs:23-25`);
  `RenderConfig::default()` sets ACES.
- The uniform says modes "0-4", but AgX is 5; `gamma` is never read (`shaders/tonemapping.wgsl:16-29`).
- The shader says the ACES fit "Provides excellent color preservation" (`shaders/tonemapping.wgsl:123-124`);
  its author writes that it "over saturates brights" [Narkowicz 2016](record-sources-m-z.md#narkowicz2016).

### Research

- **Technique and its age.** `L/(1+L)` and its extended form [Reinhard 2002](record-sources-m-z.md#reinhard2002);
  the Hable curve with the engine's constants [Hable 2010](record-sources-e-l.md#hable2010); the ACES
  fit, a "very simple luminance only fit" applied per channel, with "max fit error: 0.0138"
  [Narkowicz 2016](record-sources-m-z.md#narkowicz2016); AgX [Sobotka 2022](record-sources-m-z.md#sobotka2022).
  The engine's AgX range spans 16.5 stops, the exposure range stated for one AgX variant
  [Chow 2022](record-sources.md#chow2022) (inference: same line). The source the code names for the
  AgX polynomial could not be read.
- **State of the art.** ACES 2.0 (2024-09-05, 2025-04-04) maps tone on J in a colour appearance
  space with chroma and gamut compression, its curve set by the peak luminance
  [ASWF 2025](record-sources.md#aswf2025), [ASWF 2026a](record-sources.md#aswf2026a),
  [ASWF 2026b](record-sources.md#aswf2026b); OCIO 2.4 has it as a "Preview Release"
  [OpenColorIO 2024](record-sources-m-z.md#opencolorio2024). Khronos PBR Neutral keeps base colours, less an
  offset of 0.04, for 0.08 ≤ R,G,B ≤ 0.8 without hue shift and "only supports output to sRGB"
  [Khronos 2026](record-sources-e-l.md#khronos2026), [Lalish 2026](record-sources-e-l.md#lalish2026). A 48³
  LUT is "intentionally boring" [Stachowiak 2023](record-sources-m-z.md#stachowiak2023-tony-mc-mapface). A curve
  can be solved from an input mid-level, an output mid-level and the brightest input, keeping the
  display peak for HDR and lowering the mid-level [Lottes 2016](record-sources-e-l.md#lottes2016). One curve
  serves SDR, HDR and EDR with the display's maximum as input, and "Changes to the output dynamic
  range have no influence on dark-to-mid values" [Pestaluky 2025](record-sources-m-z.md#pestaluky2025).
  A shipped game, as described in [Yasutomi 2025](record-sources-m-z.md#yasutomi2025), maps tone in a
  uniform colour space for display peaks that differ widely (357 nits on some displays, 5,436 on
  others) and bakes the result into a 3D LUT indexed with `pow(x, 4)`; in a sample without
  interpolation, a table of 32 with it shows less banding than a linear table of 64. With correct
  exposure the curves compared show "few noticeable differences". ACES maps mid-grey 0.18 to 10–15 nits by output transform (ACES 1.3: 10
  nits; ACES 2.0: set by the display peak), other operators to 18 nits on an SDR display.
- **Gap to 2027–2030.** Per-channel curves, no gamut handling, no peak or paper-white parameter and
  no LUT, while ACES 2.0, AgX, PBR Neutral and the 2025 talk leave plain per-channel curves (inference).
- **Directions.**
  1. Make AgX, PBR Neutral or a peak-parameterised curve the default and fix the comment; this
     changes every picture and its tests.
  2. A colour-volume transform (ACES 2.0 or one in a uniform colour space) baked by compute into a
     32³–64³ `Rgba16Float` 3D LUT; ACES 2 in OCIO may change, and 10-bit precision was not reached
     at 32³ [Lottes 2016](record-sources-e-l.md#lottes2016).
  3. Dither before quantisation as a companion [Lottes 2016](record-sources-e-l.md#lottes2016).

  The maintainer decides.

## Fast smoothing (FXAA)

### How it works

`aa` runs last; it reads `ldr_output` (`Rgba16Float`, light, display size) with a linear sampler and
writes the output (`pipeline_builder/post.rs:366-404`). After the smoothing it adds the film grain,
then the noise of the output's steps, and rounds (`shown` in `shaders/rounding.wgsl`). The shader takes the centre and 4 diagonal taps in
Rec.709 luma, exits below `max(min, max·threshold)`, takes a direction from the diagonal luma,
reduced by `luma_sum · 0.125 · subpixel` and clamped to `span_max`, and keeps a four-tap blend only
if its luma stays in range, else a two-tap one (`shaders/fxaa.wgsl:78-80`, `:107-172`). There is no
search for the end of the edge. Without FXAA, a late game feature's `ldr_output` is taken to the
output by `to_display`: the same pass without the smoothing (`fs_unsmoothed`), with the grain, the
noise and the rounding (`pipeline_builder/post.rs:321-345`, `pass/aa_pass.rs:82-100`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `smoothing = Fast(_)` | not chosen (`pipeline_config.rs:245`) | not chosen | none |
| `FxaaSettings` | Medium, edge 0.166, minimum 0.0833, subpixel 0.75 (`fxaa.rs:152-161`) | same | presets (`fxaa.rs:176-195`) |

Quality sets only `span_max`: 6, 8, 10, 12 (`shaders/fxaa.wgsl:93-101`).

### Inputs, outputs and limits

`ldr_output` exists only when FXAA or a late feature needs it (`pipeline_builder/frame.rs:375`,
`feature.rs:38-39`; FXAA asks for it at `pipeline_builder/post.rs:359-364`; made at
`pipeline_builder/frame.rs:432-445`). It takes 8 bytes a pixel, 29.5 MB at 2560 × 1440.

### Requirements and decisions

REQ-RND-108, criterion 8, and REQ-RND-101, criterion 10: the pass that writes the output rounds
the picture once, after the grain (ADR-0188 and ADR-0180, amendments of 2026-12-26, #1452).

### Tests and measured costs

`fxaa_softens_edges` (`crates/vibe-engine/tests/render_features/post_processing.rs:214`),
`anti_aliasing_pass_exists_only_when_enabled` (`pipeline_builder.rs:266`), unit tests in `fxaa.rs`;
the one rounding: `rounding/tests/last_pass.rs`. Tone mapping and `aa` together took 0.30 to 0.34 ms
at 2560×1440 on an RTX 2080 Super on the night street of the stability tool, on a machine that
other work loaded (26 December 2026, ADR-0188).

### Known limits

- The code claims "Timothy Lottes' FXAA 3.11" (`fxaa.rs:3-4`), but has no edge-end search;
  `FxaaQuality::iterations()` is used only in a test (`fxaa.rs:80-87`). The shader comments give
  other defaults, 0.125 and 0.0312 (`shaders/fxaa.wgsl:19-24`).
- FXAA reads light, on every kind of output; the whitepaper asks for
  perceptually encoded input [Lottes 2009](record-sources-e-l.md#lottes2009). The effect is not measured.
  Before the amendment of ADR-0188 it read light with the preferred `Bgra8UnormSrgb` surface and
  encoded values with an output that does not encode on write.

### Research

- **Technique and its age.** Edge smoothing on the finished picture: FXAA checks local contrast,
  classifies the edge, searches for its ends and samples again at a sub-pixel shift, "under 1ms for
  FXAA preset 2" at 1920×1200 on a GTX 480 [Lottes 2009](record-sources-e-l.md#lottes2009). The FXAA 3.11
  source header could not be read.
- **State of the art.** No 2022–2026 spatial-only method was found; the newest read is CMAA2 (2018).
  At 1920×1080 on a GTX 1080, FXAA added 0.11 ms, CMAA2 0.15 ms and SMAA 0.30 ms. Their PSNR against
  a supersampled reference, at 1920×1080 on a GTX 1070, was 36.75, 36.86 and 36.67 dB against 35.28 without
  [Intel 2018](record-sources-e-l.md#intel2018). SMAA adds
  diagonal patterns and temporal modes [Jimenez 2012](record-sources-e-l.md#jimenez2012). Inside TAA, a
  morphological pass can treat pixels with little history [Yang 2020](record-sources-m-z.md#yang2020).
  WebGPU allows MSAA counts of 1 or 4 [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026).
- **Gap to 2027–2030.** A cheap spatial mode stays useful for 2D, fixed views and weak GPUs
  (inference); the engine's lacks the edge search of its named source.
- **Directions.**
  1. Match the source: edge-end search, perceptual input through a non-sRGB view or an encode in
     the tone map, a measured cost; core WebGPU suffices.
  2. CMAA2: slightly higher PSNR; slightly slower than FXAA at 1080p, as fast or faster at higher
     resolutions [Intel 2018](record-sources-e-l.md#intel2018); storage writes to `bgra8unorm` need an
     optional WebGPU feature [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026), and Intel has
     discontinued it [Intel 2026](record-sources-e-l.md#intel2026-cmaa2).
  3. SMAA 1x as a quality option, about 3× the cost of FXAA on average (2–4× by content) [Intel 2018](record-sources-e-l.md#intel2018).
  4. MSAA ×4 plus a morphological pass for forward content.

  The maintainer decides.

## Display output

### How it works

The surface takes `Bgra8UnormSrgb` if offered, else the first format, with
`color_space: wgpu::SurfaceColorSpace::Auto` and two frames of latency (`context.rs:96-122`); the
headless path does the same with `Bgra8UnormSrgb` (`context.rs:139-186`). The present modes are on
the [frame page](record-frame.md#resources-and-formats).

### Defaults and settings

No setting chooses the output format, the colour space or the display's brightness. The workspace
uses `wgpu = "31"` (root `Cargo.toml:59`).

### Inputs, outputs and limits

The output is sRGB with 8 bits per channel: tone mapping clamps to [0, 1] and applies only the sRGB
curve, in hardware or in the shader (`shaders/tonemapping.wgsl:257-277`). HDR display output is not
implemented; `docs/rendering/design.md:339` plans it ("What `wgpu` offers for this on each platform
has to be checked first") and `devlog/roadmap/render-engine.md:140` says "No source was studied yet".

### Requirements and decisions

REQ-RND-043 "A frame without 3D objects shows colours as they are stored", Verified. No ADR on HDR
output.

### Tests and measured costs

`req_rnd_043_a_picture_reaches_the_screen_with_the_bytes_of_its_file` and
`req_rnd_043_the_bytes_are_the_same_on_a_display_without_the_curve`
(`crates/vibe-engine/tests/render_features/without_surface.rs:233`, `:249`). No measurement applies.

### Known limits

If a platform offered no `Bgra8UnormSrgb` and listed `Rgba16Float` first, `Auto` would give extended
linear scRGB "where supported" [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026) while the tone map encodes sRGB for a format
without the suffix (`pass/tonemap_pass.rs:99-103`): too bright (inference; not seen on a device).

### Research

- **Technique and its age.** SDR output is the sRGB curve. HDR output is an absolute PQ signal on
  Rec.2020 primaries (BT.2100, HDR10) or a linear extended-range float surface that the system
  composites (scRGB, EDR). BT.2100-3 gives the PQ constants and puts HDR reference white at
  "203 cd/m2" [ITU 2025](record-sources-e-l.md#itu2025).
- **State of the art.**
  - Windows: FP16 scRGB, "the only option that works for all types of Advanced Color displays",
    where (1,1,1) is 80 nits on an HDR display and the display's reference white on an SDR one; or
    10-bit HDR10, for HDR displays only. SDR content is scaled by `SdrWhiteLevelInNits / 80`, and
    display changes are handled at run time [Microsoft 2026](record-sources-m-z.md#microsoft2026).
  - Apple: `RGBA16Float` in extended linear sRGB, 1.0 = SDR white, with a headroom
    (`maximumExtendedDynamicRangeColorComponentValue`) read every frame; PQ with `bgr10a2Unorm`
    [Apple 2026](record-sources.md#apple2026).
  - wgpu 30.0.0 (2026-07-01) added `SurfaceConfiguration::color_space`, colour spaces per format and
    `Surface::display_hdr_info`; `Auto` stays "never a wide-gamut or HDR color space"
    [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026). By backend, from the same entry:

    | Colour space | Vulkan | DX12 | Metal | WebGPU | GLES |
    |---|---|---|---|---|---|
    | `Srgb` | yes | yes | yes | yes | yes |
    | `ExtendedSrgb` | yes¹ | no | yes | yes | no |
    | `ExtendedSrgbLinear` (scRGB) | yes¹ | yes | yes | no | no |
    | `DisplayP3` | yes¹ | no | yes | yes | no |
    | `Bt2100Pq` (HDR10) | yes¹ | yes | yes | no | no |

    ¹ "Vulkan support for extended color spaces depends on the driver/platform."
  - Web: the canvas has `colorSpace` and `toneMapping` and accepts `rgba16float`
    [WebGPU CR 2026](record-sources-m-z.md#webgpu-cr-2026); mode "extended" shows values above 1 up to the display's
    headroom [WHATWG 2026](record-sources-m-z.md#whatwg2026). Browser data lists `toneMapping` in full
    for Chrome 144, not for Firefox or Safari [MDN 2026](record-sources-m-z.md#mdn2026). There is no PQ
    canvas; wgpu 31.0.1 maps `ExtendedSrgb` to an extended fp16 canvas and reports scRGB and PQ as
    not representable [wgpu source 2026](record-sources-m-z.md#wgpu-surface-source-2026).
- **Gap to 2027–2030.** System guidance, ACES 2.0 and the 2025 game talk treat SDR as one case of a
  display transform with the peak as a parameter, and wgpu offers HDR surfaces since 30.0.0; the
  engine is SDR only (inference).
- **Directions.**
  1. Stay SDR; add a paper-white setting and dithering first (inference).
  2. HDR through wgpu 31: `Rgba16Float` with `ExtendedSrgbLinear`, or `Bt2100Pq` with a 10-bit
     format, chosen from the surface capabilities and fed by `display_hdr_info`. Needs a display
     transform with peak and paper white, the interface at SDR white, FXAA before the encode and HDR
     captures for tests. Risk: scRGB (1.0 = 80 nits on an HDR display), EDR (1.0 = SDR white) and
     BT.2100 (203 cd/m²) differ, so one internal convention is needed.
  3. On the web, `ExtendedSrgb` only, and only in Chrome by the browser data above.

  The maintainer decides.
