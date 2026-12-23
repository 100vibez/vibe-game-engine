# Transparent Objects

This page belongs to the [Renderer Record](record.md). It covers transparent objects: how they are
sorted, blended and lit, and how thin glass tints the light behind it. It was read from `develop` at
commit `6f12e7e` (22 December 2026). Paths are relative to `crates/vibe-renderer/src/` unless they
start with `crates/`, `docs/` or `devlog/`.

The `transparent` pass runs after the solid surfaces and screen-space reflections, and before
`sprites` and `world_text` (`pipeline_builder/features.rs:332-335`); the
[frame page](record-frame.md#diagrams) draws it in the frame. Sprites and text are described on
[Sprites and Text](record-2d-text.md).

## Transparent objects

### How it works

1. **Which surfaces.** A scene `Material` with `base_color.w < 1.0` and no alpha cutoff
   (`crates/vibe-engine/src/render/state/scene_objects.rs:59-62`), a glTF material with
   `AlphaMode::Blend`, or a glTF part with a transmission factor other than 0
   (`crates/vibe-engine/src/render/model.rs:273-281`, `:345-349`) is `SurfaceKind::Transparent`.
2. **Order.** `ObjectTable::list_back_to_front` sorts what a view sees by one depth per object: the
   forward direction `-view.row(2)` dotted with the centre of the bounds, measured from the world
   origin, with parts of the direction below 1e-6 set to 0 (`objects/blended.rs:11-43`). Farther
   objects come first; at equal depth the later entity is in front. The sort is stable, and each
   object is a draw of its own (`objects/blended.rs:48-50`, `:57-81`).
3. **Drawing.** The `transparent` pass loads `hdr` and reads depth without writing it
   (`pass/transparent_pass.rs:306`, `pipeline_builder/scene.rs:474-476`). The pipelines test with
   `Less` and cull no faces, so both sides are drawn. The blend is colour
   `SrcAlpha, OneMinusSrcAlpha` and alpha `One, OneMinusSrcAlpha`
   (`pass/transparent_pass/layers.rs:37-75`).
4. **Light.** The forward surface shader (`transparent_pass.rs:179`) runs the full PBR `shade`
   (`shaders/surface/forward.wgsl:178-238`). An alpha cutoff discards (`:191-195`). Alpha is
   `base_color.a`, or 1 when `texture_mapping.w > 0` marks a fully covered pane (`:237`).
   Screen-space occlusion is off for transparent surfaces (`pipeline_builder/features.rs:247-253`).
5. **Thin glass (ADR-0154).** A part whose row has `emissive_color[3] != 0` is drawn three times
   (`objects/draw.rs:48-50`, `:74-79`), by `fs_red`, `fs_green` and `fs_blue`, which write one
   channel each with colour blend `One, OneMinusSrcAlpha` and are made on first use
   (`layers.rs:20-48`). `pane()` returns `(light × a, a × (1 − through_pane[channel]))`
   (`forward.wgsl:240-260`). `light_of` scales the diffuse albedo by `1 − transmission`, sets
   `through_pane = transmission × (1 − metallic) × energy.entered × albedo`, scales the light of air
   and fog in front of the pane by `1 − through_pane`, and clamps to `MAX_LIGHT` = 65504
   (`shaders/surface/shared.wgsl:21`, `:542-588`).
6. The pass records nothing when the view sees no transparent surface (`transparent_pass.rs:294`).

### Defaults and settings

| Setting | Code default | New project | 2D frame | Tiers |
|---|---|---|---|---|
| `transparent` | `SortedBlended` (`pipeline_config.rs:243`, `slots.rs:120-126`) | `SortedBlended` (`render_choices.rs:134`, `:150-163`) | `None` (`for_2d`, `pipeline_config.rs:319-326`) | none |

Glass follows the glTF transmission factor and texture of each material
(`crates/vibe-engine/src/render/model.rs:268-281`).

### Inputs, outputs and limits

- Writes `hdr`, Rgba16Float (`pass/opaque_pass.rs:58`). Reads `depth`, Depth32Float by default
  (`pipeline_config.rs:176`), the light buffers and the depth pyramid when it exists
  (`pipeline_builder/scene.rs:473-481`).
- Bind groups: camera 0, lighting 1, objects 2, shadow 3, material textures 4, IBL 5, fog 6
  (`transparent_pass.rs:163-176`); black 1×1 textures stand in without IBL (`:330-334`).
- Left out of motion vectors (`pass/motion_vectors_pass.rs:428`), sun and lamp shadows
  (`pass/shadow_pass.rs:161`, `pass/local_shadow_pass.rs:130`) and reflection-probe captures
  (`reflection_probes/capture.rs:158`).

### Requirements and decisions

- REQ-RND-040, blended objects in the order of their depth along the view: Verified. Its source is
  ADR-0014, 2D games, accepted on 2026-12-13 (`docs/requirements/rendering/REQ-RND-040.md:9`).
- REQ-RND-011, models follow the transparency mode of their materials: Implemented.
- REQ-RND-081, light passes through thin glass in glTF models: Implemented.
- ADR-0154, accepted on 2026-12-21 (#1212). Of two outputs of the fragment shader ("needs an
  optional device feature"), a copy of the picture behind, and one channel per draw, it chose the
  third (`docs/decisions/ADR-0154-light-through-thin-glass.md:13-21`).

### Tests and measured costs

Three `req_rnd_040_*` unit tests (`objects/blended/tests.rs:32-64`), three picture tests
(`crates/vibe-engine/tests/render_features/blended_order.rs:72-129`) and eleven `req_rnd_081_*`
picture tests (`crates/vibe-engine/tests/render_features/models/glass.rs:85-367`), for example
`req_rnd_081_glass_counts_the_light_of_the_fog_once`. `pass/transparent_pass/tests.rs` checks only
the name of the pass.

| Machine | Scene | Deferred | Forward | Source |
|---|---|---|---|---|
| RTX 2080 Super, Linux, Vulkan, 1920×1080; `26b978d`, 2026-12-04 | Intel Sponza | 1.23 ms | 0.55 ms | `devlog/measurements/2026-12-rtx-2080-super/README.md:137`, `:162` |
| Apple M5; `3d02491`, uncompressed textures | Intel Sponza | 1.32 ms | 1.34 ms | same file, `:150`, `:162` |
| Apple M5, Metal; 2026-12-20 | `objects(2_500)`, case A, nothing transparent | 0.024 ms | – | `devlog/measurements/2026-12-m5-lamps/README.md:46`, `:64`, `:122` |

Sponza times are medians of three runs, each pass measured alone; the deferred runs gave 1.23, 0.55
and 1.32 ms (`README.md:171`). The last row is the cost of the pass with nothing to draw. GPU times
of passes can overlap (`docs/rendering/overview.md:186`); whether that affects the M5 rows was not
determined.

### Known limits

- One depth per object: large or intersecting objects can be drawn in the wrong order
  (`REQ-RND-040.md:49`, `ADR-0154-light-through-thin-glass.md:35`).
- [Texts in the world](record-2d-text.md#text-in-the-world) are drawn after all blended objects, so
  a pane in front of a text does not tint it (`REQ-RND-040.md:47`,
  `docs/decisions/ADR-0021-text-in-the-world.md:80`).
- The three draws make large panes cost more; a black transmission texel still takes the sorted
  path. There is no refraction, volume absorption or transmitted shadow
  (`ADR-0154-light-through-thin-glass.md:33-35`; `devlog/roadmap/rendering-backlog.md:228`).
- No order-independent transparency; the module only suggests it (`transparent_pass.rs:26-29`). TAA
  does not know how transparent objects moved (`docs/requirements/rendering/REQ-RND-021.md:55`).
- **Code and docs disagree.** The module doc says objects are sorted "by their distance from the
  camera position" (`transparent_pass.rs:9`, `:26`). The code sorts by depth along the view, as
  REQ-RND-040 asks (`REQ-RND-040.md:18`, `objects/blended.rs:57-68`).

### Research

- **Technique and its age.** Objects sorted back to front and composited with OVER, from Porter and
  Duff (1984) as cited in [McGuire 2013](record-sources-m-z.md#mcguire2013) §1 (the 1984 paper was not
  read; the repository names no origin). Sorting primitives without splitting them "is itself not
  correct in all cases" (§3.4). ADR-0154's three draws match
  [McGuire 2016](record-sources-m-z.md#mcguire2016): sorted transparency that first modulates the
  background by transmission and then adds reflected and emitted light takes two passes (§2), and
  one pass works only "for monochrome transmission or on hardware with programmable blending"
  (footnote 1).
- **State of the art.**
  - *Blended OIT, one geometry pass.* Weighted blended OIT
    ([McGuire 2013](record-sources-m-z.md#mcguire2013)) needs "3 to 5 additional scalars", saturates
    after "about 20 layers close to the camera" in 16-bit float, and is "not translation-invariant
    along the depth axis" (§2, §3.4, §3.4.1). The phenomenological model
    ([McGuire 2016](record-sources-m-z.md#mcguire2016)) adds RGB transmission, diffusion and a
    refraction offset at 112 bits per pixel, against 256 for a 4-layer k-buffer that stores coverage
    only (§3, §7.1). DFAOIT
    ([Tsopouridis 2024](record-sources-m-z.md#tsopouridis2024)) predicts the colour with a small network
    in shaders: 1.7 ms against 1.6 ms for weighted blending on an RTX 2080 Super at 1920×1080, in
    one scene of depth complexity 24 (§5, Table 2).
  - *Transmittance functions, two passes.* Moment-based OIT
    ([Münstermann 2018](record-sources-m-z.md#munstermann2018)) is "completely order-independent" but
    blurs intersections. On a GTX 1080 Ti, in two scenes viewed at 1920×1080, it adds 1.6 / 3.1 ms to
    the frame time of unsorted blending with 6 power moments in 112 bits, against 0.10 / 0.16 ms for
    weighted blending and 2.8 / 5.3 ms for 4-layer multi-layer blending (§7.3, Table 1). Wavelet
    transparency ([Aizenshtein 2022](record-sources.md#aizenshtein2022)) is "indistinguishable from
    the A-buffer" for glass (§4.2). Its visibility and shading steps take 1.8 ms against 0.46 ms for
    weighted blending, for one view at 1920×1080 on an RTX 3090 (§4.4, Table 1), but it is not
    shift-invariant along the view (§5). Adaptive voxel-based OIT
    ([Drobot 2025](record-sources.md#drobot2025)) splats extinction into a froxel volume (for
    example 320×180×128, p.76) with 32-bit atomics, integrates it in compute, then draws surfaces in
    any order (pp.48-61). The talk reports its effect on the studio's art and effects teams (p.111).
    Its performance table compares the transparency passes at 4K on PS5 (p.106): 4.967 ms in total
    with culling, 5.705 ms with moments and 5.908 ms with weighted blending, against 4.4 ms for
    "No OIT", the studio's ordered path with manual and CPU sort orders (pp.22, 32). RGB costs about
    1.05× monochrome on average (p.100). An earlier 9-layer A-buffer, shipped in a game as described
    in that talk, took ~530 MB (monochrome) to ~754 MB (RGB) at 4K and more than 2.5× the cost
    without OIT (pp.24-25).
  - *Older lines.* Basic stochastic transparency needs about 64 samples per pixel ("seems like a
    minimum"); with depth-based stochastic transparency, 8 samples look "pleasant and undistracting" in detailed scenes
    ([Enderton 2010](record-sources-e-l.md#enderton2010) §4). Hashed alpha adds "0.1 to 0.3 ms per
    frame" at 1920×1080 for scenes with typical numbers of alpha-mapped fragments, on a GTX 1080
    ([Wyman 2017](record-sources-m-z.md#wyman2017) §8, Table 1). Per-pixel linked lists are
    exact but need a node buffer sized in advance ([Yang 2010](record-sources-m-z.md#yang2010) §3).
    k-buffers need raster-ordered views, which neither wgpu nor WebGPU has
    ([wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026), [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026); inference
    from the absence). A visibility buffer still draws transparency "separately"
    ([Burns 2013](record-sources.md#burns2013) §1). Rough refraction
    ([de Rousiers 2011](record-sources.md#derousiers2011)) renders the bunny of Fig. 1 at ~140 Hz;
    at 512×512 on a GTX 260 five models take 3.5 to 19.8 ms (§5). No 2022-2026 source on either was
    found.
- **Gap to 2027–2030.** Voxel OIT within about 0.6 ms of the studio's path without OIT (4.967
  against 4.4 ms for the transparency passes at 4K on PS5) and coloured transmission at about 1.05×
  ([Drobot 2025](record-sources.md#drobot2025) pp.100, 106), where the engine pays three draws.
  Shadows from transparent casters, which moment OIT (§6), the phenomenological model
  (§7.1) and the voxel method treat as the same problem. Approximate refraction and frosting, as in
  [McGuire 2016](record-sources-m-z.md#mcguire2016) §3. Ray-traced glass was out of budget in 2022:
  a wine bottle needs at least 15 rays per pixel with shadow and reflection rays, which "quickly
  consumes the entire frame budget at 1080p 60 Hz"
  ([Aizenshtein 2022](record-sources.md#aizenshtein2022) §1.1). Motion vectors weighted by the
  transmittance integral, which the talk proposes as an extension
  ([Drobot 2025](record-sources.md#drobot2025) p.121). No source read settles whether ray-traced
  transparency is the norm by 2030 (inference).
- **Directions.**
  1. *Keep sorting; draw coloured glass once with dual-source blending* (`src·1 + dst·src1`), the
     option ADR-0154 set aside. Needs `"dual-source-blending"` in WebGPU and `DUAL_SOURCE_BLENDING`
     in wgpu ([wgpu docs.rs 2026](record-sources-m-z.md#wgpu-features-docs-2026), [WebGPU ED 2026](record-sources-m-z.md#webgpu-ed-2026);
     see [the API table](record-architecture.md#api-features-in-wgpu-and-webgpu)). It "doesn't
     support multiple render targets", a conflict for a pass that also writes motion (inference). It
     fixes cost, not order (inference).
  2. *Weighted blended OIT for particles and effects; glass stays sorted.* Two colour targets with a
     blend each, core WebGPU; 0.10 to 0.46 ms in the measurements above. Risk: weights tuned to the depth range
     ([McGuire 2013](record-sources-m-z.md#mcguire2013) §3.4.1).
  3. *Two-pass transmittance OIT: moments, wavelets or a froxel volume.* The voxel method's 32-bit
     texture atomics are native only in wgpu, so WebGPU would emulate them with a storage buffer
     (inference). It gives a place for coloured shadows, refraction offsets and transparent motion.
     Risks: two geometry passes, blurred intersections, depth-slice precision.
  4. *Exact per-pixel lists as a reference mode.* Storage-buffer atomics only; memory is unbounded
     ([Yang 2010](record-sources-m-z.md#yang2010) §3). Ray-traced refraction would need ray queries;
     their state per backend is in
     [the API table](record-architecture.md#api-features-in-wgpu-and-webgpu).

  The maintainer decides.
