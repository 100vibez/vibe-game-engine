# Sprites and Text

This page belongs to the [Renderer Record](record.md). It covers sprites with the pixel art camera,
the fixed view and the pixel layer, text in the world, text on the screen, and the boxes of menus.
It was read from
`develop` at commit `6f12e7e` (22 December 2026). Paths are relative to `crates/vibe-renderer/src/`
unless they start with `crates/`, `docs/` or `devlog/`.

`sprites` and `world_text` run after the [transparent objects](record-transparency.md), in that
order (`pipeline_builder/features.rs:332-335`); the [frame page](record-frame.md#diagrams) draws
them in the frame. Each writes `hdr` at render size and reads depth without writing it. Text on the
screen and the [boxes and texts of menus](#menu-boxes) are drawn over the output after the graph.

## Sprites

This section includes the pixel art camera, the fixed view with the `scale` step and the pixel
layer.

### How it works

1. **Quads.** A `Sprite` (`sprite/mod.rs:56`) is one quad, an instance of its row
   (`sprite/gpu.rs:179-204`), six vertices per run (`pass/sprite_pass.rs:277`). "No light of the
   scene changes it"; fog does, except in a material debug view (`sprite/mod.rs:30-31`,
   `shaders/sprite.wgsl:361-369`). Pictures hold premultiplied colour (`sprite.wgsl:3-4`,
   `crates/vibe-engine/src/render/state/sprites.rs:12-14`). `version_of` picks the mip, a picture
   can be read pixel by pixel, and `smallest_version` keeps sheet cells from bleeding
   (`sprite.wgsl:314`, `:243-244`, `:205-211`). A sprite faces its entity's turn, the camera, or the
   camera while upright (`sprite/facing.rs:19-30`).
2. **Motion.** When the frame has motion vectors, `fs_moving` writes them, also two pixels around
   what is seen, from a quad that reaches out by `MARGIN` = 3 px (`sprite.wgsl:66-76`, `:390-425`).
3. **Batching.** A call binds up to `PICTURES_PER_DRAW` = 8 pictures and samplers; there is no atlas
   (`sprite/pictures.rs:11`, `sprite.wgsl:43-60`). Groups are kept 60 frames after last use
   (`pictures.rs:46-48`). Neighbours in draw order with at most eight pictures are one run and one
   call (`crates/vibe-engine/src/render/sprites/calls.rs:1-2`, `sprite_pass.rs:277-330`).
4. **Upload.** A row has 72 bytes (`sprite/tests.rs:109-111`). Only rows that differ from the frame
   before are sent; changed rows less than 4 KiB apart are one write (`sprite/gpu.rs:143-176`,
   `kept_buffer.rs:9-11`). Tile layers stay on the GPU as `SpriteBlock`s, drawn by a pipeline of
   their own (`sprite/gpu.rs:40-76`, `sprite_pass.rs:359-363`). Layers that follow the camera by a
   part are shifted by a dynamic offset (`sprite_pass.rs:200`).
5. **Order and pass.** Sprites are sorted by the `BlendOrder` depth of their anchor, then entity,
   with `sort_unstable_by` (`crates/vibe-engine/src/render/sprites.rs:354-364`); tile blocks use the
   same order (`crates/vibe-engine/src/render/tiles.rs:130-133`). The pass is in the frame from the
   first sprite on (`pipeline_builder/features.rs:78-84`, `pipeline_builder/sprites.rs:15-37`).
   With a [lens](record-post.md#depth-of-field) it comes after it, and `shaders/sprite_lens.wgsl`
   gives each sprite the mean over the disc of its own distance. The motion is then a second draw,
   without the sprites that their blur leaves too thin (REQ-RND-100, ADR-0179).
6. **Pixel art camera.** `PixelArtView`, beside an orthographic camera, makes a pixel of the art the
   largest whole number of screen pixels that still shows the asked height, and puts the camera on
   the nearest art pixel, half a screen pixel off for an odd side (`pixel_art.rs:6-31`,
   `crates/vibe-engine/src/render/extraction/pixel_art.rs:76-102`). Sprites and world texts land on
   art pixels; `Transform`s stay as the game wrote them (`pixel_art.rs:9-15`). With perspective the
   camera draws as without it, and the log says so once (`extraction/pixel_art.rs:24-46`).
7. **Fixed view.** `Smoothing::FixedView` (`slots.rs:163`) draws at the view's size, and
   `output.scale` must be 1 (`pipeline_config.rs:371-374`, `:385-391`). It takes the slot of the
   smoothing, so a frame has it or TAA; it "smooths no edge" (`fixed_view.rs:13-14`). `shown_in`
   takes the largest whole factor, centres the picture and rounds an odd rest toward the top left; a
   smaller window shows all of it, made smaller (`fixed_view.rs:85-109`).
8. **Scale step.** `scale` runs after `taa` and draws `hdr` at render size into `display_hdr` at
   display size (`pipeline_builder/post.rs:46-49`, `:68-78`). With a whole factor it uses
   `fs_nearest` in a viewport rectangle and clears the rest to the border colour in linear light;
   otherwise `fs_main` filters linearly (`post.rs:80-90`, `pass/scale_pass.rs:43-44`). Debug views
   use a copy named `debug_scale` (`pipeline_builder/debug.rs:145`).
9. **Pixel layer.** A `PixelLayer` is an Rgba16Float picture of the view's size with premultiplied
   alpha, on which menus are drawn in the view's pixels (`pixel_layer/mod.rs:9-16`, `:35`).
   `fs_nearest` shows whole pixels; `fs_mixed` mixes four when it is shown smaller
   (`pixel_layer/pixel_layer.wgsl:1-3`, `:39-50`). The engine draws it over the window, outside the
   graph (`crates/vibe-engine/src/render/text/view_menus.rs:1-19`).

### Defaults and settings

| Setting | Code default | Source |
|---|---|---|
| `Sprite` `pixels_per_unit`, `anchor`, `color`, `facing`, `visible` | 100, `[0.5, 0.5]`, `[1; 4]`, `Entity`, `true` | `sprite/mod.rs:141-147` |
| `PixelArtView::pixels_per_unit` | 100 | `pixel_art.rs:44-47` |
| `FixedView::border` | black | `fixed_view.rs:40-48` |
| `smoothing` | `None`; a new project has `Temporal` | `pipeline_config.rs:245`, `render_choices.rs:158` |
| `output.scale` | 1.0 | `pipeline_config.rs:175` |

`RenderConfig::for_2d` gives no surface, no transparent objects, no air and no tone mapping
(`pipeline_config.rs:319-326`). There are no quality tiers.

### Inputs, outputs and limits

`sprites` writes `hdr` (Rgba16Float) with premultiplied blending, and `motion_vectors` (Rg32Float)
when the frame has them; depth `Less`, no write (`pass/sprite_pass/pipeline.rs:119-137`, `:167-170`,
`pass/motion_vectors_pass.rs:40`). Besides the limits above, the first row buffer holds 16 KiB ("227
sprites") (`kept_buffer.rs:5-7`). `scale` writes `display_hdr`, Rgba16Float at display size.

### Requirements and decisions

- Verified: REQ-RND-044 (a picture at the place of its entity), 045 (order of depth, neighbours
  together), 050 (frames of a sheet), 067 (tens of thousands of moving sprites, few calls), 068
  (facing the camera), 070 (layers that follow the camera by a part), 051 (pixel art stays sharp),
  064 (fixed view by a whole factor), and REQ-UI-008 (menus in the pixels of a fixed view).
- ADR-0038 (sprites), 0102 (many sprites), 0106 (facing the camera), 0111 (layers that follow the
  camera), 0043 (pixel art camera), 0077 (fixed view) and 0078 (lights in 2D), accepted on
  2026-12-14 or 2026-12-15; ADR-0131 (menus in a fixed view), accepted on 2026-12-16.

### Tests and measured costs

Unit tests are in `sprite/tests.rs`, `crates/vibe-engine/src/render/sprites/tests.rs:24`, eleven
`req_rnd_051_*` in `crates/vibe-engine/src/render/extraction/pixel_art/tests.rs:48-270`, four
`req_rnd_064_*` in `fixed_view/tests.rs:7-98`, and `pixel_layer/mod.rs:254`. Picture tests are in
`crates/vibe-engine/tests/render_features/`: 15 files in `sprites/`, for example
`req_rnd_045_sprites_are_over_transparent_objects_and_behind_texts` (`sprites/order.rs:86`), and
`pixel_art.rs` (8 tests), `fixed_view.rs` (6) and `view_menus.rs`.

Measured by `time_of_many_bullets` (`sprites/many.rs:138`) on an Intel Core i7-9700K with an RTX
2080 Super, Linux, Vulkan, 480×270, 8×8 bullets, median of 100 frames
(`docs/requirements/rendering/REQ-RND-067.md:26-34`):

| Moving bullets | Whole frame, 1 picture | Whole frame, 8 pictures | GPU time of the pass |
|---|---|---|---|
| 1,000 | 0.39 ms | 0.42 ms | 0.012 ms |
| 10,000 | 1.13 ms | 1.28 ms | 0.047 ms |
| 50,000 | 4.70 ms | 5.32 ms | 0.22 ms |

With 250 of 50,000 moving, a frame sends 18 KB and takes 4.38 ms (one picture) or 4.95 ms (eight).
The numbers are the lowest of six medians; runs differ by up to about 0.2 ms (`REQ-RND-067.md:52`).
No date or commit is given. The CPU steps for 50,000 bullets of eight pictures: reading 2.77 ms,
sorting 0.48, rows 0.28, runs 0.90, sending 0.94 (`docs/decisions/ADR-0102-many-sprites.md:35`).
`sprites` in a 3D frame, `scale`, the pixel art camera and the pixel layer have no measurement.

### Known limits

- The CPU reads, sorts and compares every sprite in every frame: 3.4 to 4 ms for 50,000 moving
  sprites. Sixteen pictures that alternate at one depth cost a call per eight sprites
  (`ADR-0102-many-sprites.md:85-87`).
- Sprites are not lit: ADR-0078 is accepted, but `shaders/sprite.wgsl` has no light code (inference
  from its absence). A sprite casts no shadow and is not in screen reflections
  (`docs/rendering/sprites.md:41`).
- In a window smaller than a fixed view, the picture's pixels differ in size
  (`fixed_view.rs:10-11`).
- `output.scale` is "only a test setting"; nothing reconstructs the picture
  (`devlog/research/study-temporal-upscaling.md:17`, `shaders/scale.wgsl:3-4`).

### Research

- **Technique and its age.** Instanced quads batched by texture, and integer scaling of pixel art.
  No paper was found as their origin; they are practice. The repository states no origin.
- **State of the art.**
  - *Batching.* No 2022-2026 primary source was found. Bindless textures (`TEXTURE_BINDING_ARRAY`)
    are native only in wgpu and absent from WebGPU ([wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026),
    [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026); see
    [the API table](record-architecture.md#api-features-in-wgpu-and-webgpu)), so a path for the web
    batches with atlases, arrays or a fixed set of textures, as the limit of eight does (inference).
  - *Pixel-art scaling.* Sharp bilinear ([rsn8887](record-sources-m-z.md#rsn8887)) scales by a whole
    factor with the nearest pixel, then linearly to the screen: "zero pixel wobble" for "a slight
    reduction in sharpness". Texel-edge filters ([Sassone 2021](record-sources-m-z.md#sassone2021)) take
    the nearest texel inside a texel and blend only at its edges, often with `fwidth`, for sprites
    that move, turn or scale by fractions.
  - *2D lighting.* DynaPix ([Gandeaga 2022](record-sources-e-l.md#gandeaga2022)) makes pixel art and
    its normal map from a photograph, with normals estimated by a network; "Light the Sprite"
    ([Nikolov 2025](record-sources-m-z.md#nikolov2025)) makes light maps from a sprite and a light
    vector in 0.0167 s per 128×128 sprite (§4; no hardware is named for this time). Radiance
    cascades ([Sannikov 2023](record-sources-m-z.md#sannikov2023)) store near intervals at high spatial
    and low angular resolution and far ones the other way. In 2D all cascades take twice the memory
    of cascade 0 (§2.5.1) and less than twice its cost (§3). The first implementation takes "about
    30ms" on a "GTX3060", depending on the fidelity and not on the scene (§4.1).
    Holographic radiance cascades ([Freeman 2025](record-sources-e-l.md#freeman2025)) reformulate them
    to avoid their shadow artefacts, at 1.85 ms for 512×512 and 7.67 ms for 1024×1024 on an RTX 3080
    Laptop GPU (Table 1).
- **Gap to 2027–2030.** Dynamic 2D lights with normal maps as a standard feature (inference:
  2022-2025 work automates normal and light maps for pixel art, which presumes lighting at run
  time); the engine has none. Global light in 2D in a few milliseconds (inference from
  [Freeman 2025](record-sources-e-l.md#freeman2025)). Pixel-art scaling without wobble in windows that
  are not whole multiples (inference: sharp bilinear above gives it). A CPU cost of 3.4 to 4 ms
  for 50,000 sprites against 0.22 ms on the GPU.
- **Directions.**
  1. *Sharp bilinear for a fixed view that does not fit a whole factor, and texel-edge filtering in
     the sprite shader.* No new API feature. Risk: texel-edge filtering needs a linear sampler and
     alpha blending ([Sassone 2021](record-sources-m-z.md#sassone2021)).
  2. *Normal-mapped 2D lights in the sprite pass, as ADR-0078 decides.* A loop over a light list, as
     in the 3D lighting (inference). Assets need normal maps, painted or generated.
  3. *2D global light with radiance cascades or the holographic form.* A compute pass over an image
     of emitters and occluders; compute and read-write storage textures are core WebGPU
     ([WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026)). Risks: artefacts with lights smaller
     than eight times the base probe resolution ([Freeman 2025](record-sources-e-l.md#freeman2025)
     §5.0.3, §6), tuning, a fixed cost in an empty scene.
  4. *Batching.* Keep eight textures per call for WebGPU, add a binding-array path on native
     backends, and move sorting to the GPU if the CPU cost becomes the limit (inference).

  The maintainer decides.

## Text in the world

### How it works

1. **Fields.** `vibe-text` makes a single-channel signed distance field per glyph on the CPU
   (`crates/vibe-text/src/field.rs:69-119`): 64 texels per font size, a reach of 12 texels, from a
   raster at twice the size (`FIELD_SIZE`, `FIELD_REACH`, `DETAIL`, `field.rs:13-19`). The edge is
   where half a pixel is covered (`field.rs:121-135`); hinting is off (`field.rs:57-58`). Fields go
   into a 2048×2048 atlas (`text/world.rs:18`, `:87`). A field in three channels was considered and
   not chosen (`docs/decisions/ADR-0021-text-in-the-world.md:19-20`).
2. **Shader** (`shaders/surface/text.wgsl`). It mixes four texels from `textureGather` itself,
   because some drivers filter in 8 bits (`text.wgsl:119-134`). A pixel takes one sample per
   `SAMPLE_TEXELS` = 2 texels it covers along each side, at most 4 per side. When its shorter side
   covers 2 texels or less, that side takes one sample and the longer side one per length of the
   shorter side, at most 8. There are no mip maps (`:41`, `:136-154`). `fs_lit` lights a matt
   surface of roughness 1 with `light_of`; `fs_shining` multiplies by its strength and the exposure, through air and fog
   (`:186-217`). A text that objects do not hide gets depth 0 (`:104-105`).
3. **Order and pass.** Texts are sorted back to front by `BlendOrder`, and those that objects do not
   hide come last (`crates/vibe-engine/src/render/text/world.rs:63`, `:80-85`). `world_text` runs
   after sprites (`pipeline_builder/features.rs:334-335`; the pass is built at
   `pipeline_builder/text.rs:11-46`), from the first text on
   (`pipeline_builder/features.rs:99-103`).

### Defaults and settings

`TextInWorld` is hidden by objects and visible by default, anchored at its centre
(`text/world_component.rs:93-105`). An outline is at most `MAX_WORLD_TEXT_OUTLINE` = 0.15 of the
font size (`:59`). There is no `RenderConfig` setting and no quality tier.

### Inputs, outputs and limits

- Writes `hdr` with premultiplied blending, and `motion_vectors` when they exist, within
  `MOTION_MARGIN` = 1.5 px of a glyph. With a lens on the camera, a second draw writes the depth
  where a glyph covers a tenth of a pixel or more (`pass/world_text_pass/depth.rs`); depth `Less`, no other write (`pass/world_text_pass.rs:261-289`,
  `text.wgsl:39`). Reads the light buffers and the depth pyramid (`pipeline_builder/text.rs:34-41`).
- The atlas takes 4 MiB and holds about a thousand characters; those that do not fit are left out
  and reported once (`ADR-0021-text-in-the-world.md:83`).

### Requirements and decisions

- REQ-TEXT-006, a game can place text in the world: Verified.
- ADR-0021, accepted on 2026-12-12 (#524): a distance field, several samples per pixel, a pass of
  its own, and motion vectors (`ADR-0021-text-in-the-world.md:15-41`). ADR-0004, text rendering,
  accepted by the maintainer (#98; recorded on 2026-12-09, #334).

### Tests and measured costs

- Picture tests in `crates/vibe-engine/tests/render_features/text_in_world/`, for example
  `req_text_006_3_small_text_does_not_flicker_when_the_camera_moves` (`sharpness.rs:134`) and
  `req_text_006_7_a_text_that_moves_leaves_no_trail` (`motion.rs:94`).
- GPU time at 1920×1080: 0.09 ms for a lit text that fills the picture, 0.03 ms for 720 letters 10
  px high (`ADR-0021-text-in-the-world.md:74`). The line names no machine; its section was measured
  on an RTX 2080 Super (`:63`).
- RTX 2080 Super, 480×270: edges 0.7 px wide (1.1 with TAA); light lost by a moving text 0.01 to
  0.02 with TAA, 0.19 to 0.35 without its motion (`:63-70`). A field at 64 texels takes 0.6 to 0.7
  ms of CPU (`:52`). No date or commit is given for these numbers.

### Known limits

- Corners are rounded by a part of a texel; curves are a little uneven when a letter fills the
  picture (`ADR-0021-text-in-the-world.md:19`, `:81`).
- The first frame with 30 new characters takes about 20 ms (`:84`).
- Panes in front do not tint a text; a text casts no shadow and is not in screen reflections; a
  moving object right behind a still text's edge gets the text's motion (`:80`, `:85-86`).

### Research

- **Technique and its age.** Single-channel distance fields for glyphs, from
  [Green 2007](record-sources-e-l.md#green2007): one 8-bit channel from a high-resolution binary image,
  a threshold at 0.5, outlines and glows from the same field. They round corners; Green already
  proposes two channels combined with AND (§4.3). ADR-0021 cites no paper.
- **State of the art.**
  - *Multi-channel fields* ([Chlumský 2015](record-sources.md#chlumsky2015)) take a median of three.
    Where a single channel already matches 99 % of the pixels, they cut mismatched pixels on average
    2.59× (indirect method) and 3.38× (direct method), on the ASCII glyphs of one typeface, "but do
    not improve the rendering of curves" (§6.2.3). They bring "a new class of difficult-to-avoid
    artifacts for complex glyphs" ([Lengyel 2017](record-sources-e-l.md#lengyel2017) §1).
  - *Curves in the fragment shader.* [Lengyel 2017](record-sources-e-l.md#lengyel2017) draws one quad
    per glyph and counts winding against Bézier curves sorted into bands. A two-megapixel area of
    text at 32 px per em takes 1.1 ms (20 curves per glyph) to 13.3 ms (546 curves) on a GTX 1060
    (Table 2); for the simplest font, Arial, an atlas took 26 µs (§5). The 2026 update
    ([Lengyel 2026](record-sources-e-l.md#lengyel2026)) drops band splitting and supersampling, widens
    the bounding polygon by half a pixel in viewport space, and reports the patent dedicated to the
    public domain on 17 March 2026, with MIT reference shaders. This page calls it the Lengyel method.
  - *Analytic coverage.* Windfoil ([DesLauriers 2026](record-sources.md#deslauriers2026), a
    preprint) computes box-filtered coverage of quadratic contours in a WebGPU fragment shader. Its
    mean absolute coverage error is 1.2×10⁻⁴, against 1.1×10⁻³ for the authors' own WebGPU
    implementation of the Lengyel method (§5.1). It is not exact "under rotation, shear, or
    perspective" (§3.1, §8).
- **Gap to 2027–2030.** Text sharp at any size and under perspective, with sharp corners and no
  stall for new characters (inference from the curve methods above). With the Lengyel method free
  to implement since March 2026, it is a realistic baseline (inference). The engine's fields round corners and stall ~20 ms for 30 new
  characters.
- **Directions.**
  1. *Multi-channel fields.* Sharp corners for one `median()` per sample; no new API feature. Risks:
     artefacts on complex glyphs; the CPU cost per glyph stays.
  2. *Curves in the shader (the Lengyel method).* No field generation, so no first-frame stall
     (inference). Core WebGPU suffices. Cost grows with curves: 13.3 ms for the most complex font of
     the test (Table 2).
  3. *Analytic box-filtered coverage (Windfoil).* Lower error in its tests. Risks: one preprint, not
     exact under perspective, quadratics only.

  The maintainer decides.

## Text on screen

### How it works

1. **Glyphs** are coverage bitmaps at their exact size, from cosmic-text and swash
   (`crates/vibe-text/src/raster.rs:7-20`). The built-in font is JetBrains Mono NL
   (`crates/vibe-text/src/lib.rs:42-51`).
2. **Atlas.** `TEXT_ATLAS_SIZE` = 1024, `R8Unorm`, one mip: 1 MiB (`text/mod.rs:34-36`,
   `text/pipeline.rs:136-147`), filled by a shelf packer (`text/packer.rs:1-12`). It starts over
   when full or above `MAX_ENTRIES` = 16×1024 glyphs (`text/atlas.rs:12`, `:84-97`).
3. **Shader.** An outline of up to `MAX_TEXT_OUTLINE` = 8 px is the largest coverage in a disc,
   times two; the text is put over it with premultiplied alpha (`text/mod.rs:40`,
   `text/text.wgsl:63-91`). The pipeline blends premultiplied and has no depth
   (`text/pipeline.rs:205-219`).
4. **When.** After the graph, over the finished picture at display size, in its format
   (`crates/vibe-engine/src/render/text.rs:233-247`,
   `crates/vibe-engine/src/render/overlay.rs:107`). Exposure and tone mapping do not change its
   colour (`docs/requirements/text/REQ-TEXT-005.md:26`).

### Defaults and settings

The atlas size and the outline limit are constants; each text sets its own look (ADR-0019).

### Inputs, outputs and limits

Glyphs that do not fit in the atlas are left out and the rest drawn
(`req_text_004_5_glyphs_that_do_not_fit_are_left_out_and_the_rest_drawn`, `text/tests.rs:220`).

### Requirements and decisions

- Verified: REQ-TEXT-005 (a game can show text on the screen), REQ-TEXT-004 (text that does not
  change costs no layout), REQ-TEXT-002 (the debug overlay can be read on every display).
- ADR-0019, screen text, accepted on 2026-12-12 (#506); ADR-0004, text rendering (#98).

### Tests and measured costs

- Five tests in `text/tests.rs:134-242` and 12 `req_text_005_*` tests in
  `crates/vibe-engine/tests/render_features/text_on_screen.rs`, for example
  `req_text_005_5_text_has_the_resolution_of_the_display` (`:302`).
- No GPU measurement. Before REQ-TEXT-004, 200 lines of about 55 characters took about 8 ms on an
  Apple M5 (`docs/requirements/text/REQ-TEXT-004.md:18`).

### Known limits

- A bitmap is sharp at one size. Screen text from distance fields, for scaled or animated text, is
  not decided (`ADR-0021-text-in-the-world.md:90`).
- When the atlas starts over, its glyphs are rasterised again (inference from
  `text/atlas.rs:84-97`).
- Besides the [boxes of menus](#menu-boxes), there is no vector path for UI shapes, strokes or
  gradients (inference from the absence of such code in `text/` and `boxes/`).

### Research

- **Technique and its age.** Prerendered glyph atlases have no single origin paper. Lengyel calls
  them the traditional method: "simple and extremely fast", but blurred "once the displayed sizes of
  the glyphs exceed the resolution at which they're stored"
  ([Lengyel 2017](record-sources-e-l.md#lengyel2017) §1).
- **State of the art.**
  - The Lengyel method and Windfoil, above, also serve screen text. Windfoil is 5-6× faster than the
    Lengyel method when a shape is below about four device pixels, 1.2-2.6× faster under
    magnification, and 1.2-2.8× slower mid-zoom. On an Apple M2 laptop "both methods remain within a
    60 fps frame budget at every zoom level" for workloads such as thousands of glyphs
    ([DesLauriers 2026](record-sources.md#deslauriers2026) §5.1).
  - Vello has three renderers. `vello_gpu` ("Sparse Strips") flattens and bins paths on
    the CPU and rasterises "without requiring compute shaders"; it "is intended to become the
    primary renderer for production GPU use cases"
    ([Linebender 2026a](record-sources-e-l.md#linebender2026a),
    [Linebender 2026b](record-sources-e-l.md#linebender2026b)).
  - GPU stroke expansion in WGSL handles the whole Nehab timing set in under 1.5 ms on three of the
    four GPUs tested; the fourth is a phone GPU ([Levien 2024](record-sources-e-l.md#levien2024) §9.2). Colour glyphs are
    drawn as stacked independent glyphs ([Lengyel 2026](record-sources-e-l.md#lengyel2026)).
- **Gap to 2027–2030.** A GPU vector path for UI shapes, strokes and gradients (inference from
  Vello's move to a raster renderer and from GPU stroke expansion), and colour glyphs. Exact-size
  bitmaps stay the quality reference for 2D text at native size (inference).
- **Directions.**
  1. *Keep bitmaps for UI at exact pixel sizes.* No change; scaled UI text stays blurred.
  2. *Curves in the shader for all text*, shared with text in the world: about 40× the cost of an
     atlas in the best case, a simple font ([Lengyel 2017](record-sources-e-l.md#lengyel2017) §5).
  3. *A hybrid 2D vector renderer of the Vello family for UI.* `vello_gpu` needs no compute shaders.
     Risks: a second stack to compose with the frame, and APIs still moving; the README calls Vello
     CPU "currently overall more mature" ([Linebender 2026a](record-sources-e-l.md#linebender2026a)).

  The maintainer decides.

## Menu boxes

### How it works

1. **A pipeline of its own.** `ScreenBoxes` draws the panels and buttons of menus (REQ-UI-005,
   ADR-0029). A box is one quad with a colour, round corners and a border (`boxes/mod.rs:1-7`,
   `:25-36`). It is not a pass of the graph. The engine makes it with the first menu
   (`crates/vibe-engine/src/render/text.rs:41-42`, `crates/vibe-engine/src/render/text/menus.rs:112-125`).
2. **When.** After the graph, in the render pass of the texts on the screen, over the finished
   picture at display size. The pass draws the texts of the scene, then the picture of the menus in
   a fixed view's pixels, then for each menu from the back its boxes and its texts
   (`menus.rs:1-6`, `:138-152`). It loads the target, has no depth, and is one encoder and one
   submit (`menus.rs:127-135`, `:227-248`). The debug overlay follows; nothing is drawn over a frame
   whose graph failed (`crates/vibe-engine/src/render/overlay.rs:100-120`).
3. **Upload.** `prepare` puts the boxes of all menus into one instance buffer, a part per menu, and
   writes the target size into a uniform (`boxes/mod.rs:82-108`). The engine calls it only when the
   texts or menus differ from those of the frame before; otherwise it only draws
   (`crates/vibe-engine/src/render/text.rs:97-102`, `:212-217`). A change, such as a move of the
   focus, sends all boxes again (`docs/decisions/ADR-0029-game-ui.md:85`). A box without a size, or
   with neither a visible colour nor a visible border, is left out (`boxes/mod.rs:147-154`).
4. **Draw.** Each part is one instanced draw with six vertices per box (`boxes/mod.rs:116-129`).
   The vertex shader places the quad in pixels and turns it into clip space with the target size
   (`boxes/boxes.wgsl:30-47`).
5. **Shape and edge.** The fragment shader takes the signed distance to a rectangle with round
   corners, whose radius is at most half its shorter side (`boxes.wgsl:49-54`). Coverage is
   `clamp(0.5 - d, 0, 1)`, a ramp one pixel wide across the edge. The border is the band within its
   width of the edge, ramped the same way, over the fill with premultiplied alpha
   (`boxes.wgsl:56-67`). The pipeline blends premultiplied, without depth or multisampling
   (`boxes/pipeline.rs:130-147`).
6. **Look.** `box_of` turns a `BoxLook` into a `BoxDraw`. The border width is multiplied by the
   display scale, rounded to whole pixels and at least 1; the radius is multiplied by the scale
   (`menus.rs:182-194`). Colours are linear. For a target without an sRGB format the engine encodes
   them on the CPU (`menus.rs:204-225`, `text.rs:208-211`).
7. **In a fixed view.** Menus laid out in the view's pixels are drawn by a second `ScreenBoxes` on
   the [pixel layer](#sprites), which is then shown over the window
   (`crates/vibe-engine/src/render/text/view_menus.rs:1-3`, `:26-66`).

### Defaults and settings

| `MenuLook` field | Code default | Source |
|---|---|---|
| `panel` | colour (0.01, 0.01, 0.015, 0.85), corner 12, no border | `crates/vibe-engine/src/ui/look.rs:54` |
| `normal` | colour (0.05, 0.05, 0.06, 1), corner 8 | `look.rs:55` |
| `focused` | colour (0.25, 0.32, 0.6, 1), corner 8, border 2 in (0.9, 0.9, 1, 1) | `look.rs:56-58` |
| `pressed` | colour (0.12, 0.15, 0.35, 1), corner 8, border 2 in (0.9, 0.9, 1, 1) | `look.rs:59-61` |

Lengths are in the units of the window size, multiplied by the scale of the display
(`look.rs:8-9`). A `BoxLook::new` has square corners and no border (`look.rs:89-100`). There is
no `RenderConfig` setting and no quality tier.

### Inputs, outputs and limits

- Writes the window's picture in the surface format (`crates/vibe-engine/src/render/state.rs:176`);
  reads a uniform of 16 bytes and the instance buffer (`boxes/pipeline.rs:64-101`, `:120-127`).
- A box takes 56 bytes: rectangle, colour, border colour, border width and radius
  (`pipeline.rs:10-18`, `:34-39`). The buffer grows to the next power of two of the bytes needed,
  at least 1 KiB, and does not shrink. The code sets no limit on the number of boxes (inference
  from `boxes/mod.rs:131-144`).
- One radius for all four corners and one border. Negative widths and radii count as zero
  (`pipeline.rs:21-31`). There are no gradients, shadows or pictures (inference from `BoxDraw`,
  `boxes/mod.rs:25-36`).
- The box shader is built into the program and is not read again from the sources while a game runs
  (`docs/requirements/rendering/REQ-RND-074.md:42`).

### Requirements and decisions

- Verified: REQ-UI-005 (menus over the picture, at a cost that follows what changed), REQ-UI-006
  (the look of a menu) and REQ-UI-008 (menus in the pixels of a fixed view).
- ADR-0029, accepted on 2026-12-13 (#581): the engine's own menus, one new pipeline for boxes, drawn
  in the pass of the screen texts (`ADR-0029-game-ui.md:5`, `:61`, `:84-85`). ADR-0131 (menus in a
  fixed view), accepted on 2026-12-16.

### Tests and measured costs

- Two unit tests in `boxes/tests.rs:16-52`, one in `crates/vibe-engine/src/render/text/menus.rs:270`,
  and two on the counters of uploads and GPU objects (`crates/vibe-engine/src/render/text/tests.rs:207`,
  `:265`). Picture tests in `crates/vibe-engine/tests/render_features/menus.rs:109-217`, for example
  `req_ui_005_a_box_has_its_border_and_its_round_corners` (`:200`), and `view_menus.rs:50-121`.
- No GPU time has been measured.

### Known limits

- The edge ramp is one pixel of the target wide, not taken from screen-space derivatives. It gives
  the exact coverage of a box filter only for straight edges along the pixel grid; at corners it is
  an approximation (inference from `boxes.wgsl:59`).
- With a target that is not sRGB, colours are encoded before blending, so edges blend in encoded
  values (inference from `menus.rs:212-215`).
- A text cannot be in front of a menu; transitions and pictures on buttons are not decided
  (`ADR-0029-game-ui.md:95`, `:98`, `:108`).

### Research

- **Technique and its age.** A quad per box, whose fragment shader evaluates the signed distance of
  a rectangle with round corners. The same formula is listed as exact in
  [Quílez n.d.](record-sources-m-z.md#quileznd); the page gives no date. Turning a distance into
  coverage with a ramp between two thresholds is in [Green 2007](record-sources-e-l.md#green2007)
  §4.1, which widens the ramp with screen-space derivatives for proper antialiasing. ADR-0029 cites
  no paper.
- **State of the art.**
  - A GPU interface renderer of 2023 ([Scandurra 2023](record-sources-m-z.md#scandurra2023)) breaks
    interfaces into "rectangles, shadows, text, icons, and images". It draws many rounded rectangles
    with one instanced call and the same distance function. It draws all shadows, then rectangles,
    then glyphs, and uses layers to put a tooltip over a button's text.
  - Its shadows use a closed-form blur ([Wallace n.d.](record-sources-m-z.md#wallacend)): exact
    along one axis and sampled along the other, because a rounded rectangle has no closed form.
    [Levien 2020](record-sources-e-l.md#levien2020) approximates the same blur from the distance
    field of a rounded rectangle, with a constant "chosen empirically".
  - An immediate-mode library smooths the edges of tessellated shapes by "feathering", a gradient
    into transparency of 1.0 physical pixel by default
    ([epaint docs 2026](record-sources-e-l.md#epaint-docs-2026)).
  - Coverage of general paths (Vello, Windfoil) is under [Text on screen](#text-on-screen).
- **Gap to 2027–2030.** Shadows behind panels, gradients, pictures on buttons and transitions are
  common in interfaces (inference from the renderer of 2023 above, which draws shadows); the engine
  has none of them. Boxes drawn scaled or in the world would need a ramp from derivatives
  (inference from [Green 2007](record-sources-e-l.md#green2007) §4.1).
- **Directions.**
  1. *Shadows with the closed-form blur.* A shadow per box in the same instanced draw, no new API
     feature (inference). Risk: for round corners the blur is an approximation
     ([Wallace n.d.](record-sources-m-z.md#wallacend), [Levien 2020](record-sources-e-l.md#levien2020)).
  2. *A ramp from screen-space derivatives.* Needed only if boxes are drawn scaled or in perspective;
     for boxes on the pixel grid it changes nothing (inference).
  3. *A general 2D vector path for interfaces*, shared with the third direction for text on screen,
     with its risks.

  The maintainer decides.
