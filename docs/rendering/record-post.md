# Post-Processing in HDR

This page belongs to the [Renderer Record](record.md). It covers the passes that work on the lit
picture in HDR after the last surface is drawn: temporal smoothing, scaling to the display, automatic
and local exposure, bloom and the debug views, and the lens of the camera before them. Tone mapping, fast smoothing and the output to the
screen are on [Tone Mapping and the Display](record-display.md). It was read from `develop` at commit
`6f12e7e` (22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start
with `crates/`; `docs/`, `devlog/` and `tools/` are at the root of the repository.

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  hdr(["hdr<br/>Rgba16Float, render size"]):::res ==> lens["lens<br/>compute"]:::optional ==> taa["taa<br/>compute"]:::optional
  mv(["depth, motion_vectors"]):::res --> taa
  taa ==> scale["scale"]:::optional ==> dhdr(["display_hdr<br/>display size"]):::res
  dhdr --> exposure["exposure<br/>compute"]:::optional --> ebuf(["exposure buffer"]):::res
  dhdr --> local["local exposure<br/>compute"]:::optional --> grid(["grid 64×32×64"]):::res
  dhdr --> bloom["bloom"]:::optional --> mips(["bloom mips"]):::res
  ebuf --> bloom
  dhdr & ebuf & grid & mips --> tonemap["tonemap<br/>(next page)"]
```

Dashed boxes are added by a setting. The [frame page](record-frame.md#passes-in-frame-order) gives
the order of all features. Exposure, local exposure and bloom read `display_hdr`; their results go to
[tone mapping](record-display.md#tone-mapping) (`pipeline_builder/post.rs:137-182`,
`pipeline_builder/local.rs:31-41`).

## Depth of field

Written with #1343 on 24 December 2026, after the rest of this page.

### How it works

- **Blur.** `LensSettings::blur` (`lens.rs`) gives the diameter in parts of the height of the picture:
  the one infinitely far away, the focus and the limit. The shader has the rest from the depth.
- **Tiles.** `measure` finds the largest and smallest blur of 16 × 16 pixels, `widen` that of the
  tiles around, and lists the tiles that have work. The later steps run from these lists.
- **Layers.** `halve` makes two pictures at half size, behind and before the focus. `gather` samples
  each in rings of 8 and 16, and 24 more without temporal smoothing. The samples turn between two
  frames.
- **Discs.** Light more than 4 times above the mean of its tile (between 2 and 6) leaves `halve` as a
  disc, one for each half pixel, and is drawn with additive instances (`pass/lens_pass/discs.rs`). A near thing cuts it: each pixel of
  a disc looks where that thing stands as its point of the lens sees it (`shaders/lens_discs.wgsl`).
- **Together.** `combine` makes small blur at full size and lays the layers over each other
  (`shaders/lens.wgsl`). The result takes the place of `hdr`, so nothing is copied.
- **Focus.** `render/state/focus.rs` in `crates/vibe-engine/src/` moves it from thing to thing.

### Defaults and settings

`CameraLens` on the camera: 5 m, f/2.8, no entity, a pull of 0.3 s, at most 4 % of the height. No
component means no pass. There is no `RenderConfig` setting and no quality tier.

### Inputs, outputs and limits

Reads `hdr` and `depth`; writes a new picture of the same size. 60 MB of textures at 2560×1440. At
most 32,768 discs in a frame. Glass has no distance of its own. Sprites are drawn
after the lens with a blur of their own ([Sprites](record-2d-text.md#sprites)).

### Requirements and decisions

REQ-RND-099, Implemented; ADR-0179 (#1343), accepted 2026-12-25 (#1352).

### Tests and measured costs

`req_rnd_099_*` (`crates/vibe-engine/tests/render_features/camera_lens/`). RTX 2080 Super, 2560×1440,
24 December 2026: 0.35 ms for a street at 60 degrees and f/2.8, 0.65 ms with the whole picture
blurred. The M5 is not measured.

### Research

- **Technique and its age.** Tiles, two layers and a gather at half size are of 2014
  [Jimenez 2014](record-sources-e-l.md#jimenez2014). Drawing bright points as discs is older practice;
  no origin was read.
- **Gap to 2027–2030.** What a near thing hides is filled in from around it. A hybrid of 2020 traces
  rays for it (Tan and others, read for ADR-0179). The engine has rays for shadows, not for this.

## Temporal smoothing (TAA)

### How it works

- **Pass.** `taa` is a compute pass with 8×8 workgroups that reads `hdr`, `depth` and
  `motion_vectors` and writes `hdr` (`pipeline_builder/post.rs:53-66`, `main` in `shaders/temporal.wgsl`).
- **Jitter.** Halton(2,3), 16 phases, whose order changes in each round (`sample_place`), offsets in [-0.5, 0.5) pixel, scaled by clip w so that
  orthographic projections work (`taa/jitter.rs:26-41`, `:65-94`, `:116-130`,
  `crates/vibe-engine/src/render/state.rs:383-398`). Motion vectors use the unjittered matrices
  (`crates/vibe-engine/src/render/state.rs:468-472`).
- **Neighbourhood.** The 3×3 pixels are clamped to 65504, squeezed as `light/(1+max channel)`, turned
  into YCoCg and weighted by `exp(-3 d²)` around the sample place; mean and standard deviation make
  the box. Motion is read at the pixel with the closest depth (`look_around` in
  `shaders/temporal.wgsl`).
- **History.** None after a pause, a gap in the frame index, or off the screen: the current frame is
  used alone (`main` in `shaders/temporal.wgsl`, `pass/temporal_pass.rs:190-199`). Otherwise a
  Catmull-Rom filter over 4×4 pixels without corners. Its 12 pixels are read one by one, because
  32-bit floats cannot be read through a filtering sampler on every device. They are squeezed before
  they are mixed, and the result is at most the brightest pixel read, so that bright lines do not
  grow in motion (`read_history`, #1297).
- **Clip and blend.** The limit is the spread × 1.5 when still and × 1.0 above 0.05 pixel of motion.
  A colour outside goes to the limit on a line toward the mean, and the frame count drops to
  `32/farthest`. The blend is `1/(frames+1)` with at most 32 frames still and 6 moving.
- **Thin things.** A still pixel has a mark for each sample place whose last frame found the history past
  the limit by more than a quarter. Where the marks were right for 15 frames, at no more than 14 places, and the history
  differs by 15 % or more, a sample has missed a thin thing, and the history stays (`judge`,
  REQ-RND-021, ADR-0186). A pixel with marks mixes at most 12 frames. The memory is in the last 7 bits
  of red and blue and the last 6 of green in the history.
- **True brightness.** Beside the picture, the pass averages the brightest channel in light that is
  not squeezed, over 64 frames still and 15 moving. The alpha of the history packs it with the frame
  count as two 16-bit floats (`keep`). A moving pixel also has the age of this mean there
  (`with_age`). Old light is cut at the brightest of the nine pixels around, and of the 16 around
  those that move with it (`brightest_two_away`, REQ-RND-112, ADR-0194). What it has more than the picture goes to bloom in the alpha of
  the result (REQ-RND-103, ADR-0182).
- **Output.** Rounded to the nearest 16-bit float and copied back into `hdr` (`store` in
  `shaders/temporal.wgsl`, `pass/temporal_pass.rs:237-243`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `smoothing` | `None` (`pipeline_config.rs:245`) | `Temporal` (`render_choices.rs:158`) | none |

Frames, falloff and phases are constants, not settings (the top of `shaders/temporal.wgsl`).

### Inputs, outputs and limits

History: two `Rgba32Float` textures in turn; output `Rgba16Float`; seven bindings
(`pass/temporal_pass.rs:26`, `:85-161`). Render size, before `scale`. Material debug views turn it
off unless the view is fixed (`pipeline_builder/features.rs:148-150`).

### Requirements and decisions

REQ-RND-021 "Temporal anti-aliasing is smooth in motion", Verified. REQ-RND-103 and ADR-0182 have
the true brightness of small lamps, which the smoothing keeps for bloom, and REQ-RND-112 and ADR-0194
keep it steady while the camera turns. ADR-0186 has the
memory of a pixel for thin things. ADR-0006 section 5, "Frames are
mixed before tone mapping"; its table lists Karis 2014, Salvi 2016 and Jimenez 2016 as "Named in the
code and not read for this work" (`docs/decisions/ADR-0006-light-and-frame.md:59-63`, `:73-79`).

### Tests and measured costs

- Nine tests in `crates/vibe-engine/tests/render_features/temporal.rs:59-361`, among them
  `req_rnd_021_taa_mixes_light_before_bloom_and_tone_mapping`;
  `what_is_seen_through_a_moving_hole_does_not_smear` (`…/render_features/changes.rs:210`);
  `req_rnd_021_a_still_picture_is_close_to_16_samples` (`tools/reference/src/still.rs:177`).
- RTX 2080 Super, Vulkan, 1920×1080, 4 December 2026: 0.51 ms in `objects-10000` and `lights-1024`,
  0.52 ms in Sponza; the M5 in the same Sponza table 1.29 / 1.28 ms
  (`devlog/measurements/2026-12-rtx-2080-super/README.md:98`, `:167`). M5, 1920×1080, 20 December
  2026: 1.49 ms (`devlog/measurements/2026-12-m5-lamps/README.md:123`). GPU pass times can overlap
  (`timing/mod.rs:24-29`).

### Known limits

- No depth test for disocclusion, no reactive mask, no upscaling. Sharpening is a choice in tone
  mapping, off by default (ADR-0207)
  (`main` in `shaders/temporal.wgsl`). Transparent objects have no motion of their own
  (`docs/rendering/post-processing.md:132`). Fine-detail flicker is not measured (REQ-RND-021).
- `devlog/research/study-temporal-upscaling.md:15` gives an older falloff than the code's 3.0, and
  `docs/rendering/design.md:318` says TAA "can also scale a smaller image up"; it cannot.

### Research

- **Technique and its age.** Amortised supersampling: jitter, reprojection and rectification of the
  history. From the sources the shader names (`shaders/temporal.wgsl:7-9`): Halton(2,3), a luminance
  weight, front-most motion and a YCoCg clip [Karis 2014](record-sources-e-l.md#karis2014), the weight
  written as `1/(1+luma)` in [Karis 2013](record-sources-e-l.md#karis2013-tone-mapping);
  variance clipping, "We typically use gamma = 1" [Salvi 2016](record-sources-m-z.md#salvi2016); the
  5-tap Catmull-Rom history [Jimenez 2016](record-sources-e-l.md#jimenez2016). The survey notes that
  "avoiding ghosting and flickering are often contradicting goals" [Yang 2020](record-sources-m-z.md#yang2020).
- **State of the art.** In a grass scene, clipping to a 32-DOP (16 axes) with variance lowered ghosting
  from 0.0538 to 0.0336 (FLIP) against a YCoCg box, at 0.665 against 0.452 ms on a GTX 1080 Ti, with
  more shimmer and no new input
  [Ikkala 2024](record-sources-e-l.md#ikkala2024). A small convolutional resolve "performs remarkably
  better than variance clipping TAA"; its model alone took 2.827 ms on an RTX 3060 at 1920×1080, in
  TensorFlow with 32-bit floats
  [Herveau 2023](record-sources-e-l.md#herveau2023). A vendor resolve adds a depth disocclusion mask,
  locks for thin features, a reactive mask and sharpening, and needs no separate TAA pass
  [AMD 2026](record-sources.md#amd2026). CAS adapts its sharpening per pixel and was designed to
  improve existing TAA [AMD 2025a](record-sources.md#amd2025a).
  Samples adapted to the moving average converge better than blue noise under TAA
  [Donnelly 2024](record-sources.md#donnelly2024).
- **Gap to 2027–2030.** The engine has the 2014–2016 core but no disocclusion test, reactive mask or
  anti-flicker term (inference); sharpening is off by default (ADR-0207). The survey measured 0.14 ms at 1920×1080 on an RTX
  2080 Ti [Yang 2020](record-sources-m-z.md#yang2020) against the engine's 0.51 ms on an RTX 2080 Super;
  the GPUs differ, so this only suggests headroom (inference). `rgba32float` is filterable in WebGPU
  only with the optional `"float32-filterable"` [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Upscaling:
  see the [architecture page](record-architecture.md#temporal-upscaling-and-frame-generation).
- **Directions.**
  1. Harden the resolve: depth test, reactive mask from transparent passes, anti-flicker. No new API feature; every change trades ghosting against flicker, so a flicker
     measure comes first.
  2. k-DOP clipping: on a GTX 1080 Ti, 60–80 µs more than a YCoCg box with a 16-DOP and about 200 µs
     more with a 32-DOP [Ikkala 2024](record-sources-e-l.md#ikkala2024).
  3. A neural resolve: WebGPU has no cooperative-matrix feature [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026),
     wgpu added cooperative load and store in shaders in v29.0.0 and a mixed-precision
     cooperative-matrix multiply-add for Metal in v30.0.0
     [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026);
     cost on the engine's GPUs and training data are open.
  4. Shape the inputs (dilated motion, masks, jitter) so that an upscaler can use them (inference).

  The maintainer decides.

## Scale to the display size

`scale` draws `hdr` into `display_hdr` when the sizes differ, with a linear filter, or with the
nearest pixel and a border for a fixed view (`pipeline_builder/post.rs:46-49`, `:69-78`,
`pass/scale_pass.rs:27-49`). It is a resample; `shaders/scale.wgsl:3-4` says "Temporal upscaling
will do this better". `output.scale` is 1.0 and must be 1 with a fixed view
(`pipeline_config.rs:137-140`, `:173-178`, `:380-398`). REQ-RND-064 and ADR-0077 cover the fixed view;
test `req_rnd_064_a_fixed_view_adds_one_pass_that_shows_it_with_the_nearest_pixel`
(`pipeline_builder/post.rs:394`). No measurement was found. Sizes are on the
[frame page](record-frame.md#resources-and-formats), research on temporal upscaling on the
[architecture page](record-architecture.md#temporal-upscaling-and-frame-generation), and research on
the fixed view's whole-factor scaling on the [2D page](record-2d-text.md#sprites).

### Research

- **Technique and its age.** Resampling through a reconstruction filter. `fs_main` is "a plain
  filter between the four nearest pixels" (`shaders/scale.wgsl:3`, `:27`); no origin publication for
  this filter was read. A 1988 study of reconstruction filters finds that a filter trades one
  defect for another, among them blurring, ringing and anisotropy, and that "the design of a single
  filter perfect for all applications is almost certainly impossible". From tests with nine expert
  observers and over 500 samples, it recommends the cubic with B = C = 1/3; Catmull-Rom is (0, 0.5)
  in the same family [Mitchell 1988](record-sources-m-z.md#mitchell1988).
- **State of the art.** Spatial upscalers adapt a filter to the edges and sharpen. FSR 1 is a
  "directionally and anisotropically adaptive radial Lanczos", released in 2021 under MIT
  [Hodes 2023](record-sources-e-l.md#hodes2023). Its documentation asks for a well anti-aliased
  input in [0, 1] in a perceptual space, places it after anti-aliasing and tone mapping, and offers
  a sharpening pass [AMD 2025, FSR 1](record-sources.md#amd2025-fsr1). NIS uses a 6-tap filter with 4
  directional filters and adaptive sharpening, after tone mapping; it also takes PQ input, or linear
  HDR with 1.0 at 80 nits [NVIDIA 2022](record-sources-m-z.md#nvidia2022-nis). SGSR 1 does both in
  one pass with a 12-tap Lanczos-like filter. From a 1240×576 input to 2340×1080 or 2400×1600 on
  three Snapdragon chips, it took 0.29 to 0.48 ms, against 0.16 to 0.25 ms for a bilinear scale;
  the README advises drawing 2D UI at device resolution
  [Qualcomm 2024](record-sources-m-z.md#qualcomm2024-sgsr). The system scaler on Apple platforms
  takes perceptual, linear or HDR input [Apple 2026, MetalFX](record-sources.md#apple2026-metalfx).
- **Gap to 2027–2030.** The pass is a bilinear scale in linear HDR, before exposure, bloom and tone
  mapping (see the diagram above). The spatial upscalers read add edge-adaptive filtering and
  sharpening; FSR 1 and NIS are placed after tone mapping. With `output.scale` at 1.0 the gap shows
  only when a game lowers the render scale (inference).
- **Directions.**
  1. Keep the bilinear scale as the fallback and make temporal upscaling the main path (see the
     architecture page). No new cost; the picture stays soft at a lower render scale (inference).
  2. A cubic filter in the same pass, such as B = C = 1/3 [Mitchell 1988](record-sources-m-z.md#mitchell1988).
     More taps; negative lobes can make HDR values negative, so a clamp is needed (inference).
  3. An edge-adaptive upscaler with sharpening under MIT or BSD terms. It needs `scale` after tone
     mapping, which moves exposure, bloom and local exposure to render size, or a scaler with an HDR
     mode (inference).
  4. The Apple system scaler on native Metal only; it needs Metal handles below `wgpu`, and nothing
     on the web (inference).

  The maintainer decides.

## Automatic exposure

### How it works

- **Count.** Every 4th pixel in each direction, Rec.709 luma, into 128 bins over -14..14 stops with
  `atomicAdd` in 8×8 workgroups; black is not counted (`shaders/exposure.wgsl:21-56`).
- **Choose.** One thread drops the darkest and brightest 10 %, takes the mean bin of the rest and
  maps it to `12.5/100/1.2`, a light meter with K = 12.5 at ISO 100, within the limits
  (`shaders/exposure.wgsl:28-33`, `:58-81`).
- **Adapt.** `part = 1 - exp(-speed·dt)`: `speed_to_bright` when the exposure falls because the
  scene got brighter, `speed_to_dark` when it rises; the first frame jumps (`pass/exposure_pass.rs:158-166`,
  `shaders/exposure.wgsl:82-84`). `hold_exposure` skips metering (`pass/exposure_pass.rs:145`).
- **Use.** A buffer `(factor, stops)` that bloom's threshold and the tone map multiply by; the
  picture is not changed (`shaders/bloom.wgsl:263`, `shaders/tonemapping.wgsl:282-284`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `exposure` | `Fixed` (`pipeline_config.rs:246`) | `Fixed` (`render_choices.rs:137`, `:150-163`) | none |
| `AutoExposure` | lowest -8, highest 4, `speed_to_bright` 3, `speed_to_dark` 1 (`pipeline_config.rs:161-170`) | same | none |
| `output.exposure` | 0 stops, as 2^x, added to the one found (`pipeline_config.rs:142-144`, `pipeline_builder/post.rs:211`) | same | none |

### Inputs, outputs and limits

Reads `display_hdr`, writes the buffer `exposure` (`pipeline_builder/post.rs:137-148`). A bin is
28/127 ≈ 0.22 stop (from `shaders/exposure.wgsl:21-24`). The pass is kept across rebuilds, so the
measured value survives a resize (`pipeline_builder/post.rs:92-129`).

### Requirements and decisions

REQ-RND-023 "The exposure adapts to the brightness of the picture", Verified. ADR-0006 section 6,
updated on 2026-12-14 (#741) to an average of 0.104 (`docs/decisions/ADR-0006-light-and-frame.md:65-69`).

### Tests and measured costs

Five tests in `crates/vibe-engine/tests/render_features/exposure.rs:39-138`, among them
`req_rnd_023_the_exposure_is_that_of_a_light_meter`. M5, 1920×1080, 20 December 2026: 0.244 ms
(`devlog/measurements/2026-12-m5-lamps/README.md:124`); no other measurement was found.

### Known limits

The histogram meters light after albedo, so a white wall and a black wall become the same grey
(REQ-RND-023 notes). "The limits of a tenth and the speeds were chosen by us and not compared"
(`docs/decisions/ADR-0006-light-and-frame.md:67`).

### Research

- **Technique and its age.** Histogram metering with a light-meter constant, EV100 = log2(L·S/K)
  with K = 12.5, from [Lagarde 2014](record-sources-e-l.md#lagarde2014) section 5.1, which the shader
  names (`shaders/exposure.wgsl:5`). Its section 5.1.1 names the flaw: a scene "fully 10% grey or
  fully 90% grey" gives the same colour.
- **State of the art.** A shipped game meters mainly illuminance and uses luminance only above a
  threshold, as described in [Patry 2021](record-sources-m-z.md#patry2021). The Advances courses of
  2022–2026 list no talk on exposure or tone mapping [Advances course pages](record-sources.md#advances-course-pages).
  Subgroups could reduce the atomics: wgpu `Features::SUBGROUP` since v0.20.0
  [wgpu changelog 2026](record-sources-m-z.md#wgpu-changelog-2026), optional `"subgroups"` in WebGPU
  [WebGPU CR 2026](record-sources-m-z.md#webgpu-cr-2026); no source read measured the gain.
- **Gap to 2027–2030.** Metering that does not darken scenes of bright albedo is missing (inference).
- **Directions.**
  1. Meter mainly illuminance, with luminance above a threshold [Patry 2021](record-sources-m-z.md#patry2021),
     for example light divided by the G-buffer albedo (inference); forward frames have no albedo, and transparent and
     emissive surfaces need a rule (inference).
  2. Keep luminance and add centre or subject weighting; no source was read on weighting.
  3. A subgroup reduction in the count, behind a feature check, measured on the M5 first.

  The maintainer decides.

## Local exposure

### How it works

- **Grid.** Every 2nd pixel goes into 64 × 32 cells × 64 bins over -14..14 stops, split over two
  bins with fixed-point workgroup atomics; a cell's level is where its brightest 20 % begin
  (`shaders/local_exposure.wgsl:9-32`, `:75-150`).
- **Blur.** `exp(-d²/2)` in x and y, `exp(-d²/12.5)` in z, one axis after the other; then a wide
  9 × 9 blur `exp(-d²/4.5)` and the level of the bright region around each cell
  (`shaders/local_exposure.wgsl:153-230`).
- **Tone map.** `fs_local` mixes 15 % of the wide base in (`WIDE_PART`), compresses the base above
  `log2(exposure/0.18) - highlights_from` with a one-stop knee, keeps `region_contrast` for 3 stops
  below a bright region's level, and compresses the glow by its own brightness
  (`pass/tonemap_pass/local.rs:15`, `shaders/tonemapping.wgsl:311-395`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `local_exposure` | `None` (`pipeline_config.rs:247`) | `BilateralGrid` (`render_choices.rs:159`) | none |
| `highlights_from` / `highlight_contrast` / `region_contrast` | 1.0 / 0.2 / 0.8 (`local_exposure.rs:63-69`) | same | none |

### Inputs, outputs and limits

Reads `display_hdr`; writes an `Rgba16Float` 3D grid of 64×32×64 and a 64×32 wide blur, which tone
mapping reads (`pipeline_builder/local.rs:31-41`, `local_exposure.rs:21-25`). Material debug views
turn it off (`pipeline_builder/features.rs:144`).

### Requirements and decisions

REQ-RND-075 "A region far brighter than middle grey keeps its detail", Verified. ADR-0125, accepted
2026-12-15 (#991), with an addition for #999.

### Tests and measured costs

Six tests `req_rnd_075_*` in `crates/vibe-engine/tests/render_features/local_exposure.rs`, for example
`req_rnd_075_a_bright_window_keeps_its_detail` (`:85`). M5, 2560×1440, whole frames by the clock:
9.6 ms without, 0.20 to 0.46 ms more with it, median 0.34 ms
(`docs/decisions/ADR-0125-local-exposure-from-a-bilateral-grid.md:64`). No pass-timer figure.

### Known limits

Halos: "a large bright region is a little brighter along its edges than in its middle"
(`docs/decisions/ADR-0125-local-exposure-from-a-bilateral-grid.md:61`).

### Research

- **Technique and its age.** Compress only the base of log luminance and keep the detail
  [Durand 2002](record-sources.md#durand2002); the bilateral grid as its GPU form
  [Chen 2007](record-sources.md#chen2007). The code names both and Patry 2021 (`local_exposure.rs:5-11`).
- **State of the art.** A shipped game, as described in [Patry 2021](record-sources-m-z.md#patry2021),
  uses a 64 × 32 × 64 grid at about 250 µs on PS4 at 1080p and blends 40 % bilateral with 60 % of a
  wide Gaussian of radius 13, upsampled with a bicubic B-spline, against ringing and halos. Exposure
  fusion blends synthetic exposures in pyramids, three as "a pretty good starting choice", at ¼ × ¼
  resolution with guided upsampling; the author believes, without a profile, it is "under 1ms on even
  previous generation consoles", and notes tuning per scene and flicker in motion with plain bilinear
  pyramids
  [Wronski 2022](record-sources-m-z.md#wronski2022), after [Mertens 2007](record-sources-m-z.md#mertens2007).
  Halos are "one of the major drawbacks" of local operators [Ou 2020](record-sources-m-z.md#ou2020);
  local Laplacian filters avoid them at 4 s per megapixel on 8 cores [Paris 2011](record-sources-m-z.md#paris2011).
- **Gap to 2027–2030.** The engine follows the 2021 design with 15 % instead of 60 % wide share and a
  smaller wide blur, the trade-off behind its halos (inference). No 2022–2026 course talk on local
  exposure was found [Advances course pages](record-sources.md#advances-course-pages).
- **Directions.**
  1. Move share and radius toward the shipped balance; risk: less contrast in the REQ-RND-075 test.
  2. Exposure fusion behind the same interface, on the bloom mip chain (inference); risks: unprofiled
     cost, flicker.
  3. Local Laplacian filtering offline, as a reference picture for tests (inference).

  The maintainer decides.

## Bloom

### How it works

- **Down.** `Rgba16Float` levels from half the canvas, halving, each a 13-tap filter
  (`downsample_13tap` in `shaders/bloom.wgsl`). The canvas is the picture with a border on each side. Their number follows the height of the picture and the width of the
  glow. The first applies the threshold to `light·exposure`, and without temporal smoothing a limit
  of 128 on each sample, the average of four pixels (`LIGHT_LIMIT` in `bloom.rs`, `limited` in
  `shaders/bloom.wgsl`). With it, the first level adds the brightness in the alpha of the picture
  (REQ-RND-103).
- **Up.** A 9-tap 1-2-1 tent over one source texel (`upsample_9tap` in `shaders/bloom.wgsl`), added into the next
  larger level, which the blend multiplies by its own weight (`bloom.rs:72`). The weights add up to 1
  (`level_weights` in `bloom/settings.rs`), so level 0 ends as the finished glow.
- **Beside the picture.** One pass draws the depth of what hides others, and a second one the solid and
  masked bodies that glow just outside the picture, into a picture of half the size with 4 samples
  (`bloom/beside.rs`, `shaders/glow_beside.wgsl`). In the last half border inside the edge it takes
  over the light above white of these bodies, and outside that fades (`light_with_border` in
  `shaders/bloom.wgsl`). All other light goes on outside as in a mirror at the edge. When nothing glows
  there, the passes are not drawn and a black pixel stands for its picture (REQ-RND-106, ADR-0187).
  - Bodies under 12 pixels are drawn wider with the same light, and thin ones only across their
    narrow side (`bloom/beside/wider.rs`). They are in a second depth, where they are and as wide as
    they are, so that they hide each other and larger lamps. It is drawn, and asked, only for lamps
    that may have one before them (`bloom/beside/hidden.rs`).
  - Over them come the transparent bodies from back to front and then the sprites, in a second pass
    that mixes light and brightness as the picture does. White is taken off after the mixing, and the
    result is laid over the small picture (`bloom/beside/over.rs`, `pass/sprite_pass/glow.rs`,
    `shaders/glow_beside_over.wgsl`). The sun is a disc at the far plane (`bloom/beside/sun.rs`)
    (REQ-RND-111, ADR-0193).
  - The small picture, its samples and its depths are made in the first frame of a size that has a light
    beside the edge: 146 MiB at 2560×1440 (`Pictures` in `bloom/beside/pictures.rs`, REQ-RND-106).
  - Under temporal smoothing the small picture is smoothed too: its camera shifts in each frame, and a
    frame counts 1/8 in the light of the last ones, which moves with the bodies and is cut at the
    brightest of the nine pixels around. How much a body counts in the hand-over is found where the
    body is (`bloom/beside/smooth.rs`, `shaders/glow_beside_smooth.wgsl`, ADR-0195). The limit of 128
    and the largest number of the format act before the light of a small body is spread
    (`as_bloom_reads` in `shaders/glow_beside_wide.wgsl`).
  - The first level reads the small picture only at the sides that have a lamp in this frame
    (`Band::sides` in `bloom/beside/band.rs`).
- **Composite.** In the tone map, `mix(scene, bloom, strength)`: bloom moves light and adds none
  (`shaders/tonemapping.wgsl:282`, ADR-0126), except what the smoothing took from small lamps
  (REQ-RND-103).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `bloom` | `None` (`pipeline_config.rs:258`) | `Glow` | none |
| strength / width / threshold / knee | 20 % / 4.5 % of the height / 0 / 0 (`bloom/settings.rs`) | same | none |
| border (`edge`) | 6 % of the height on each side, 0 for none | same | none |
| `SceneBloom` of the scene | none | none; takes the place of strength, width and border | none |

At a strength of 0 there is no pass. Any debug view sets the strength to 0 (`pipeline_builder/features.rs:220`).

### Inputs, outputs and limits

Reads `display_hdr` and the exposure buffer; writes `bloom` at display size
(`pipeline_builder/post.rs:166-184`) with a linear clamp sampler. The levels have the border too. What glows
beside the picture comes from the table of objects, the sprites and the sun of the frame.

### Requirements and decisions

REQ-RND-076 "Bloom spreads a part of all light, without a threshold and without adding light",
Verified. ADR-0126, accepted 2026-12-15 (#990). REQ-RND-097 "A scene sets how strong and how wide its
bloom is", Implemented. ADR-0177 (#1337), accepted 2026-12-25 (#1352), replaces the equal weights and the weighting
against flicker of ADR-0126. REQ-RND-106 "The glow of a lamp leaves the picture and comes into it
without a jump", Implemented (#1362). ADR-0187 adds the light beside the picture. REQ-RND-111 "The
glow of sprites, transparent bodies and the sun leaves the picture without a jump", Implemented
(#1442), ADR-0193. ADR-0195 smooths the light beside the picture over time (#1487).

### Tests and measured costs

Three tests `req_rnd_076_*` (`crates/vibe-engine/tests/render_features/bloom.rs:59-79`), the
`req_rnd_097_*` tests (`…/scene_bloom.rs`), the `req_rnd_106_*` tests (`…/glow_at_the_edge.rs`, `…/glow_at_the_edge/`),
`bloom_spreads_light_around_bright_objects` (`…/post_processing.rs:163`), unit tests in
`bloom/tests.rs`. RTX 2080 Super, Vulkan, 1920×1080, 4 December 2026: 0.45–0.46 ms, Sponza 0.44 ms;
the M5 in the same table 0.57 / 0.60 ms (`devlog/measurements/2026-12-rtx-2080-super/README.md:99`,
`:168`). M5, 1920×1080, 20 December 2026: 0.48 ms (`devlog/measurements/2026-12-m5-lamps/README.md:125`).
RTX 2080 Super, 2560×1440, 24 December 2026: 0.145 ms, and 0.137 ms before the weights (ADR-0177).
The same on 26 December 2026: 0.135 ms without the border, 0.157 ms with it, 0.228 ms in a street with small
lamps beside the edge, 0.460 ms with 1,000 glowing bodies there (ADR-0187). With the smoothing over time, 27 December 2026, the border adds
0.16 ms with 30 lamps and 0.53 ms with 1,000 (ADR-0195). Before it, on an M5 the border adds
0.19 ms with 30 lamps and 1.1 ms with 1,000.

### Known limits

Without temporal smoothing, the sun mirrored in water loses most of its glow, and fine glints flicker
more than with the weighting before (ADR-0177). Bright reflections and texts in the world lose their glow
at once at the edge of the picture (ADR-0187, ADR-0193).

### Research

- **Technique and its age.** A glare point-spread function "redistributes energy … but does not emit
  or absorb energy" [Spencer 1995](record-sources-m-z.md#spencer1995). The pyramid without a threshold,
  with an inverse-luma first downsample and a 3 × 3 tent up, is from
  [Jimenez 2014](record-sources-e-l.md#jimenez2014); the `1/(1+luma)` weight, used until ADR-0177, is
  from [Karis 2013](record-sources-e-l.md#karis2013-tone-mapping).
- **State of the art.** The newest primary description follows the 2014 method by its own account,
  with 13 taps down, a 3 × 3 tent up, 5 mips, strength near 0.04 and a lens-dirt mask
  [Christensen 2022](record-sources.md#christensen2022); the Advances courses of 2022–2026 have no
  bloom talk [Advances course pages](record-sources.md#advances-course-pages). On one tile-based mobile
  GPU (MediaTek Dimensity 8300, OpenGL ES 3.1), mean frames took 10.29 ms with a mip-based bloom and
  21.59 ms with a compute bloom
  [Tarigan 2026](record-sources-m-z.md#tarigan2026); a dual filter needed 7 % of the total bandwidth of
  a linear-sampling blur filter [Bjørge 2015](record-sources.md#bjorge2015). One compute pass makes "up to 12 mip levels"
  [AMD 2025, SPD](record-sources.md#amd2025-spd). FFT glare with an aperture-derived kernel
  [Ritschel 2009](record-sources-m-z.md#ritschel2009) has no 2022–2026 timings read. Lens-flare ghosts
  cost 0.72 to 22.30 ms for one light on an RTX 3060 at 1920×1080
  [Bodonyi 2023](record-sources.md#bodonyi2023); a 2025 thesis lists this line
  [Van Acoleyen 2025](record-sources-m-z.md#vanacoleyen2025).
- **Gap to 2027–2030.** The energy-conserving pyramid is there; a shaped spread function, glare and
  lens flare are not (inference). The tent radius is one texel per level; the weights of
  the levels keep the width of the glow equal at every resolution.
- **Directions.**
  1. Keep the pyramid, measure on the M5; a single-pass downsample needs write-only
     `rgba16float` storage, core in WebGPU [WebGPU CR 2026](record-sources-m-z.md#webgpu-cr-2026), but a compute
     bloom was slower on one tile-based GPU.
  2. Weight the levels as a sum of Gaussians toward a measured spread function; energy stays if the
     weights sum to 1; no diffraction spikes.
  3. FFT bloom with an aperture kernel for a high tier; no source read measured it at 4K.
  4. Lens-flare ghosts as a separate optional pass, 0.7–22 ms by lens.

  The maintainer decides.

## Debug views

`debug.mode` shows Unlit, Wireframe, Depth, HiZ, ShadowCascades, ShadowAtlas or Overdraw in place
of the picture (`pipeline_config.rs:48-65`). Views other than Unlit and Wireframe are drawn at
render size and brought to `display_hdr` by `debug_scale` (`pipeline_builder/debug.rs:47-86`,
`:142-153`). A material view sets fixed exposure, no local exposure, no bloom, the `None` curve,
exposure 0 and no smoothing unless the view is fixed (`pipeline_builder/features.rs:141-151`).
REQ-RND-007 (Verified), REQ-RND-082 and REQ-RND-083 (Implemented), ADR-0146. Test
`only_the_chosen_debug_view_is_in_the_frame` (`pipeline_builder.rs:362`) and
`crates/vibe-engine/tests/render_features/debug_views.rs`. Overdraw adds 0.08 per fragment with
additive blending and a depth test that always passes, so hidden surfaces count too
(`shaders/overdraw_debug.wgsl:51-54`, `pass/overdraw_debug_pass.rs:50-59`, `:94-95`). No measurement.

### Research

- **Technique and its age.** Showing data from inside the pipeline in place of the picture. A
  published framework of 2005 stores all graphics state of a run as a relational database,
  queried with SQL, "linking OpenGL state to primitives to vertices to fragments to pixels", without
  changing the program [Duca 2005](record-sources.md#duca2005). No origin publication was found for
  single views such as depth or overdraw; they are practice, documented by tools.
- **State of the art.** No 2022–2026 paper on renderer debug views was found; tool documentation was
  read instead. A frame debugger's texture viewer overlays a draw with pass or fail of the depth
  test, 2×2 quad overdraw per pass or draw, triangle size up to 4×4 pixels, NaN, infinite and
  negative values, and values beyond the black and white points. It supports Vulkan, D3D11, D3D12,
  OpenGL and OpenGL ES [Karlsson 2026](record-sources-e-l.md#karlsson2026-renderdoc). A vendor
  analyser shows the hit count per pixel and the calls that touched a pixel, for DX11 and OpenGL
  frames [Intel 2025](record-sources-e-l.md#intel2025-gpa). The Metal debugger captures several
  frames, shows the dependencies between passes, debugs shaders and profiles them per line; AI
  agents can run its terminal tool `gpudebug` on their own to navigate traces
  [Apple 2026, Metal debugger](record-sources.md#apple2026-metal-debugger).
- **Gap to 2027–2030.** The engine draws its views itself, so they need no capture tool; none of
  the three tools read lists WebGPU or the web (inference). Against their overlays it has no view
  of NaN or negative values, no quad overdraw, no triangle size, and no view of normals or motion
  vectors (`pipeline_config.rs:48-65`).
- **Directions.**
  1. Add views of NaN and negative values, normals and motion vectors, each a full-screen pass at
     render size through `debug_scale` (inference). Risk: more passes to keep working.
  2. Use the frame debuggers per backend, the Metal debugger on the M5. No code in the crates
     starts a capture (search for `start_graphics_debugger_capture` and "renderdoc", no match);
     a capture key would be the prerequisite (inference). Risk: no such tool was read for the web.
  3. Count overdraw per 2×2 quad as well as per fragment, to show shading lost on small triangles
     (inference).

  The maintainer decides.
