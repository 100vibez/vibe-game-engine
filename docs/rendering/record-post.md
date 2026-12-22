# Post-Processing in HDR

This page belongs to the [Renderer Record](record.md). It covers the passes that work on the lit
picture in HDR after the last surface is drawn: temporal smoothing, scaling to the display, automatic
and local exposure, bloom and the debug views. Tone mapping, fast smoothing and the output to the
screen are on [Tone Mapping and the Display](record-display.md). It was read from `develop` at commit
`6f12e7e` (22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they start
with `crates/`; `docs/`, `devlog/` and `tools/` are at the root of the repository.

```mermaid
flowchart TD
  classDef optional stroke-dasharray: 5 5
  classDef res fill:#2b3a4a,stroke:#7a9cc6,color:#e8eef6

  hdr(["hdr<br/>Rgba16Float, render size"]):::res ==> taa["taa<br/>compute"]:::optional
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
[tone mapping](record-display.md#tone-mapping) (`pipeline_builder/post.rs:130-171`,
`pipeline_builder/local.rs:31-41`).

## Temporal smoothing (TAA)

### How it works

- **Pass.** `taa` is a compute pass with 8×8 workgroups that reads `hdr`, `depth` and
  `motion_vectors` and writes `hdr` (`pipeline_builder/post.rs:53-66`, `shaders/temporal.wgsl:126`).
- **Jitter.** Halton(2,3), 16 phases, offsets in [-0.5, 0.5) pixel, scaled by clip w so that
  orthographic projections work (`taa/jitter.rs:24-53`, `:75-89`,
  `crates/vibe-engine/src/render/state.rs:366-379`). Motion vectors use the unjittered matrices
  (`crates/vibe-engine/src/render/state.rs:468-472`).
- **Neighbourhood.** The 3×3 pixels are clamped to 65504, squeezed as `light/(1+max channel)`, turned
  into YCoCg and weighted by `exp(-3 d²)` around the sample place; mean and standard deviation make
  the box. Motion is read at the pixel with the closest depth (`shaders/temporal.wgsl:29`, `:142-166`).
- **History.** None after a pause, a gap in the frame index, or off the screen: the current frame is
  used alone (`shaders/temporal.wgsl:168-173`, `pass/temporal_pass.rs:190-199`). Otherwise a
  5-tap Catmull-Rom without corners, each tap a bilinear read by hand, because 32-bit floats "cannot
  be read through a filtering sampler on every device" (`shaders/temporal.wgsl:65-109`).
- **Clip and blend.** The limit is the spread × 1.5 when still and × 1.0 above 0.05 pixel of motion.
  A colour outside goes to the limit on a line toward the mean, and the frame count drops to
  `32/farthest`. The blend is `1/(frames+1)` with at most 32 frames still and 6 moving, the count in
  alpha (`shaders/temporal.wgsl:22-24`, `:175-194`).
- **Output.** Rounded to the nearest 16-bit float and copied back into `hdr`
  (`shaders/temporal.wgsl:111-124`, `pass/temporal_pass.rs:237-243`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `smoothing` | `None` (`pipeline_config.rs:245`) | `Temporal` (`render_choices.rs:158`) | none |

Frames, falloff and phases are constants, not settings (`shaders/temporal.wgsl:22-29`).

### Inputs, outputs and limits

History: two `Rgba32Float` textures in turn; output `Rgba16Float`; seven bindings
(`pass/temporal_pass.rs:26`, `:85-161`). Render size, before `scale`. Material debug views turn it
off unless the view is fixed (`pipeline_builder/features.rs:148-150`).

### Requirements and decisions

REQ-RND-021 "Temporal anti-aliasing is smooth in motion", Verified. ADR-0006 section 5, "Frames are
mixed before tone mapping"; its table lists Karis 2014, Salvi 2016 and Jimenez 2016 as "Named in the
code and not read for this work" (`docs/decisions/ADR-0006-light-and-frame.md:59-63`, `:73-79`).

### Tests and measured costs

- Eight tests in `crates/vibe-engine/tests/render_features/temporal.rs:59-299`, among them
  `req_rnd_021_taa_mixes_light_before_bloom_and_tone_mapping`;
  `what_is_seen_through_a_moving_hole_does_not_smear` (`…/render_features/changes.rs:210`);
  `req_rnd_021_a_still_picture_is_close_to_16_samples` (`tools/reference/src/still.rs:177`).
- RTX 2080 Super, Vulkan, 1920×1080, 4 December 2026: 0.51 ms in `objects-10000` and `lights-1024`,
  0.52 ms in Sponza; the M5 in the same Sponza table 1.29 / 1.28 ms
  (`devlog/measurements/2026-12-rtx-2080-super/README.md:98`, `:167`). M5, 1920×1080, 20 December
  2026: 1.49 ms (`devlog/measurements/2026-12-m5-lamps/README.md:123`). GPU pass times can overlap
  (`timing/mod.rs:24-29`).

### Known limits

- No depth test for disocclusion, no reactive mask, no sharpening, no upscaling
  (`shaders/temporal.wgsl:126-195`). Transparent objects have no motion of their own
  (`docs/rendering/post-processing.md:132`). Fine-detail flicker is not measured (REQ-RND-021).
- `devlog/research/study-temporal-upscaling.md:15` gives an older falloff than the code's 3.0, and
  `docs/rendering/design.md:318` says TAA "can also scale a smaller image up"; it cannot.

### Research

- **Technique and its age.** Amortised supersampling: jitter, reprojection and rectification of the
  history. From the sources the shader names (`shaders/temporal.wgsl:7-9`): Halton(2,3), the
  `1/(1+L)` weight, front-most motion and a YCoCg clip [Karis 2014](record-sources-e-l.md#karis2014);
  variance clipping, "We typically use gamma = 1" [Salvi 2016](record-sources-m-z.md#salvi2016); the
  5-tap Catmull-Rom history [Jimenez 2016](record-sources-e-l.md#jimenez2016). The survey notes that
  "avoiding ghosting and flickering are often contradicting goals" [Yang 2020](record-sources-m-z.md#yang2020).
- **State of the art.** In a grass scene, k-DOP clipping with 32 axes and variance lowered ghosting
  from 0.0538 to 0.0336 (FLIP) at 0.665 against 0.452 ms on a GTX 1080 Ti, with more shimmer and no new input
  [Ikkala 2024](record-sources-e-l.md#ikkala2024). A small convolutional resolve "performs remarkably
  better than variance clipping TAA"; its model alone took 2.827 ms on an RTX 3060 at 1920×1080
  [Herveau 2023](record-sources-e-l.md#herveau2023). A vendor resolve adds a depth disocclusion mask,
  locks for thin features, a reactive mask and sharpening, and needs no separate TAA pass
  [AMD 2026](record-sources.md#amd2026). CAS adapts its sharpening per pixel and was designed to
  improve existing TAA [AMD 2025a](record-sources.md#amd2025a).
  Samples adapted to the moving average converge better than blue noise under TAA
  [Donnelly 2024](record-sources.md#donnelly2024).
- **Gap to 2027–2030.** The engine has the 2014–2016 core but no disocclusion test, reactive mask,
  anti-flicker term or sharpening (inference). The survey measured 0.14 ms at 1920×1080 on an RTX
  2080 Ti [Yang 2020](record-sources-m-z.md#yang2020) against the engine's 0.51 ms on an RTX 2080 Super;
  the GPUs differ, so this only suggests headroom (inference). `rgba32float` is filterable in WebGPU
  only with the optional `"float32-filterable"` [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026). Upscaling:
  see the [architecture page](record-architecture.md#temporal-upscaling-and-frame-generation).
- **Directions.**
  1. Harden the resolve: depth test, reactive mask from transparent passes, anti-flicker, optional
     sharpening. No new API feature; every change trades ghosting against flicker, so a flicker
     measure comes first.
  2. k-DOP clipping: +60 to +200 µs on a GTX 1080 Ti [Ikkala 2024](record-sources-e-l.md#ikkala2024).
  3. A neural resolve: WebGPU has no cooperative-matrix feature [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026),
     wgpu native added cooperative-matrix operations in v29.0.0 and v30.0.0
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
(`pipeline_builder/post.rs:383`). No measurement was found. Sizes are on the
[frame page](record-frame.md#resources-and-formats), research on upscaling on the
[architecture page](record-architecture.md#temporal-upscaling-and-frame-generation).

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
  picture is not changed (`shaders/bloom.wgsl:234`, `shaders/tonemapping.wgsl:270-272`).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `exposure` | `Fixed` (`pipeline_config.rs:246`) | `Fixed` (`render_choices.rs:137`, `:150-163`) | none |
| `AutoExposure` | lowest -8, highest 4, `speed_to_bright` 3, `speed_to_dark` 1 (`pipeline_config.rs:161-170`) | same | none |
| `output.exposure` | 0 stops, as 2^x, added to the one found (`pipeline_config.rs:142-144`, `pipeline_builder/post.rs:200`) | same | none |

### Inputs, outputs and limits

Reads `display_hdr`, writes the buffer `exposure` (`pipeline_builder/post.rs:130-141`). A bin is
28/127 ≈ 0.22 stop (from `shaders/exposure.wgsl:21-24`). The pass is kept across rebuilds, so the
measured value survives a resize (`pipeline_builder/post.rs:92-122`).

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
  1. Meter illuminance, light divided by the G-buffer albedo, with luminance above a threshold
     [Patry 2021](record-sources-m-z.md#patry2021); forward frames have no albedo, and transparent and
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
  (`pass/tonemap_pass/local.rs:15`, `shaders/tonemapping.wgsl:299-383`).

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
  fusion blends three synthetic exposures in pyramids at ¼ × ¼ resolution, estimated "under 1ms on
  even previous generation consoles", with tuning per scene and flicker in motion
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

- **Down.** `Rgba16Float` levels from half the display size, halving, at least 1 pixel, 5 by default
  (`bloom.rs:54`, `:418-424`), each a 13-tap filter. The first weights groups of four by
  `1/(1+luma)` and applies the threshold to `light·exposure` (`shaders/bloom.wgsl:84-86`, `:132-183`,
  `:222-243`).
- **Up.** A 9-tap 1-2-1 tent over one source texel, added One/One into the next larger level with
  `LoadOp::Load`; level 0 ends as the sum (`shaders/bloom.wgsl:191-251`, `bloom.rs:340-350`, `:640`).
- **Composite.** In the tone map, `mix(scene, bloom/levels, intensity)` with the intensity scaled by
  the levels: bloom moves light and adds none (`shaders/tonemapping.wgsl:247-254`, ADR-0126).

### Defaults and settings

| Setting | Code default | New project | Tiers |
|---|---|---|---|
| `bloom` | `None` (`pipeline_config.rs:248`) | `Glow` (`render_choices.rs:160`) | none |
| threshold / intensity / knee / `mip_levels` | 0 / 0.04 / 0 / 5 (`bloom.rs:106-115`) | same | none |

Any debug view sets the intensity to 0 (`pipeline_builder/features.rs:181-186`).

### Inputs, outputs and limits

Reads `display_hdr` and the exposure buffer; writes `bloom` at display size
(`pipeline_builder/post.rs:157-171`) with a linear clamp sampler (`bloom.rs:373-381`).

### Requirements and decisions

REQ-RND-076 "Bloom spreads a part of all light, without a threshold and without adding light",
Verified. ADR-0126, accepted 2026-12-15 (#990).

### Tests and measured costs

Three tests `req_rnd_076_*` (`crates/vibe-engine/tests/render_features/bloom.rs:53-73`),
`bloom_spreads_light_around_bright_objects` (`…/post_processing.rs:163`), unit tests in
`bloom/tests.rs`. RTX 2080 Super, Vulkan, 1920×1080, 4 December 2026: 0.45–0.46 ms, Sponza 0.44 ms;
the M5 in the same table 0.57 / 0.60 ms (`devlog/measurements/2026-12-rtx-2080-super/README.md:99`,
`:168`). M5, 1920×1080, 20 December 2026: 0.48 ms (`devlog/measurements/2026-12-m5-lamps/README.md:125`).

### Known limits

The comment at `shaders/bloom.wgsl:117-120` weights the centre 0.25; the code uses 0.125 (`:122`).

### Research

- **Technique and its age.** A glare point-spread function "redistributes energy … but does not emit
  or absorb energy" [Spencer 1995](record-sources-m-z.md#spencer1995). The pyramid without a threshold,
  with an inverse-luma first downsample and a 3 × 3 tent up, is from
  [Jimenez 2014](record-sources-e-l.md#jimenez2014), named at `bloom.rs:5-6`; the `1/(1+luma)` weight is
  from [Karis 2013](record-sources-e-l.md#karis2013-tone-mapping).
- **State of the art.** The newest primary description reproduces the 2014 method with the same taps
  and weights, 5 mips, strength near 0.04 and a lens-dirt mask
  [Christensen 2022](record-sources.md#christensen2022); the Advances courses of 2022–2026 have no
  bloom talk [Advances course pages](record-sources.md#advances-course-pages). On a tile-based mobile GPU, frames took
  10.29 ms with a mip-based bloom and 21.59 ms with a compute bloom
  [Tarigan 2026](record-sources-m-z.md#tarigan2026); a dual filter used 7 % of the bandwidth of a plain
  blur [Bjørge 2015](record-sources.md#bjorge2015). One compute pass makes "up to 12 MIP levels"
  [AMD 2025, SPD](record-sources.md#amd2025-spd). FFT glare with an aperture-derived kernel
  [Ritschel 2009](record-sources-m-z.md#ritschel2009) has no 2022–2026 timings read. Lens-flare ghosts
  cost 0.72 to 22.30 ms for one light on an RTX 3060 at 1920×1080
  [Bodonyi 2023](record-sources.md#bodonyi2023); a 2025 thesis lists this line
  [Van Acoleyen 2025](record-sources-m-z.md#vanacoleyen2025).
- **Gap to 2027–2030.** The energy-conserving pyramid is there; a shaped spread function, glare and
  lens flare are not (inference). The tent radius is one texel per level, where the 2022 tutorial
  uses texture coordinates (inference from comparing the two).
- **Directions.**
  1. Keep the pyramid, fix the comment, measure on the M5; a single-pass downsample needs write-only
     `rgba16float` storage, core in WebGPU [WebGPU CR 2026](record-sources-m-z.md#webgpu-cr-2026), but a compute
     bloom was slower on a tile-based GPU.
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
`crates/vibe-engine/tests/render_features/debug_views.rs`. No measurement and no research.
