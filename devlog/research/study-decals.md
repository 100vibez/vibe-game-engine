# Study: Decals for dirt, stains and wear

| Field | Value |
|---|---|
| State | Measured on the RTX 2080 SUPER. Limits for [REQ-RND-087](../../docs/requirements/rendering/REQ-RND-087.md) and [REQ-RND-088](../../docs/requirements/rendering/REQ-RND-088.md) are proposed below and wait for the maintainer (G2). The requirements stay Proposed |
| Started | 2026-12-21, issue #818, authorized by the maintainer on 21 December 2026 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |

## Question

REQ-RND-087 to 089 ask for decals: boxes that paint the colour, normal, roughness and metallic
value of a material into the solid surfaces inside them, before light. The requirements leave
four limits to a study: the time that decals add (REQ-RND-088, criterion 5), their memory
(criterion 6, now 7), the trail when a decal moves (REQ-RND-087, criterion 14) and the quality
against the path-traced reference (REQ-RND-087, Notes). What do the two published ways cost in this
renderer, how good are they, and which limits follow?

## Today

Read on `develop` at `4b0fc94a`.

- `gbuffer.wgsl` writes four targets: normals (`Rgba16Float`, the mapped and the flat normal,
  each octahedral, in view space), reflectance (`Rgba8Unorm`: roughness and F0, where F0 is
  `mix(0.04, base, metallic)`), base colour and metallic (`Rgba8UnormSrgb`), emissive and
  occlusion (`Rgba16Float`). With `Surface::Forward` the same pass still runs when ambient
  occlusion or reflections on the screen are on, and then writes the first two targets
  (`gbuffer_pass.rs`, `take(if deferred { 4 } else { 2 })`; `pipeline_builder/scene.rs`).
  Otherwise forward runs a depth pre-pass.
- Bindings. The device keeps the `wgpu` default limits except `max_bind_groups = 8`
  (`context.rs`), so 16 sampled textures per shader stage. `gbuffer.wgsl` uses groups 0 to 2 and
  5 sampled textures. The forward fragment stage uses groups 0 to 6 and, with every feature on,
  16 sampled textures: 5 of the material (group 4), 3 of image-based light (group 5), the depth
  of contact shadows and the sun's shadow maps (group 3), and in group 6 the screen occlusion,
  the lamps' shadow maps, the probes' light and depth, the volume of the air and the reflection
  maps.
- `light_clusters.rs` sorts lamps into 16 × 9 × 24 blocks of the view on the CPU (Olsson,
  Billeter, Assarsson 2012; slices after Sousa and Geffroy 2016): for each block an offset and a
  count, then the entries.
- No decals, vertex colours or blending of two materials exist.

## 1. Sources

| Source | Read |
|---|---|
| Wronski: *Fixing screen-space deferred decals*, 2015 (blog) | Full text. Decals drawn as boxes take the derivatives of their texture coordinates across the 2 × 2 pixel quad; at a step in depth these jump, the sampler picks a far too coarse level, and a line shows along the step. He calls such decals unshippable without a fix, lists fixes (clamping, dropping mips, stored levels, derivatives from the neighbours) and their costs, and says decals read in the surface shader work properly only with texture arrays or atlases, "which add a quite restrictive size limitation". No times are given |
| Barré-Brisebois, Hill: *Blending in Detail*, 2012 (blog) | Full text. Ways to blend two normal maps; decals are one use. Only instruction counts (5 to 9 ALU instructions on a shader model 3 virtual ISA), no times. Its own method can give a negative z that breaks two-channel storage unless z is clamped |
| Persson: *Volume Decals*, GPU Pro 2, 2011 | **Not read**: the author's page returned a connection check instead of the text. Candidate A is attributed to it as REQ-RND-087 does; not checked |
| Sousa, Geffroy: *Advances in Real-Time Rendering*, SIGGRAPH 2016 | **Not read**: the course page was read, the slides (15 MB) could not be fetched. Its abstract does not mention decals. Candidate B is attributed to it as REQ-RND-087 does; not checked |

ADR-0005 asks for sources that are read, with the conditions of their numbers. That step is only
half done: the two sources of the candidates themselves are not read, and no source gives a time
or a memory figure. Every number below is our own measurement. Reading the two sources is the
first item under [To decide](#to-decide).

## 2. Candidates

- **A: boxes after the surfaces** (attributed to Persson 2011, not checked; as #818 proposes). After
  the surface pass each decal draws the back faces of its box, finds the surface point from the
  depth, and writes the blended values into the targets. In this renderer fixed-function blending
  cannot do it: the normals are octahedral and F0 depends on the base colour and the metallic value.
  So A reads copies of the normals, reflectance and base colour targets, taken before its pass, and
  writes the blended values. One copy is a lower bound: two decals that overlap read the same copy,
  so the second overwrites the first. Measured with the derivatives of the 2 × 2 quad and with
  Wronski's fix (for each axis, the smaller difference to the two neighbours' points: four more
  depth reads).
- **B: lists in the surface shader** (attributed to Sousa and Geffroy 2016, not checked). The CPU
  culls the decals and sorts those in view into the 16 × 9 × 24 blocks that lamps use. The surface
  shader loops over the decals of its block, and reads their textures with `textureSampleGrad`, the
  gradients taken from the derivatives of the world position before the loop. Decal textures sit in
  texture arrays, one per channel. The loop has to be in every shader that writes the material of
  solid surfaces: the G-buffer pass, and with `Surface::Forward` also the forward pass, so in
  forward mode with ambient occlusion or reflections on the screen it runs twice. Each view that
  draws surfaces, including the captures of reflection probes, needs its own lists.

**Bindings of B, counted.** B adds 3 sampled texture arrays (2 if the normal and the
roughness-metallic maps share one linear array), 2 read-only storage buffers (rows and lists)
and 1 sampler.

| Shader | Sampled textures today | With B | Bind groups today | With B |
|---|---|---|---|---|
| G-buffer pass | 5 | 8 (7) | 0 to 2 | a fourth group, or the buffers in an existing one |
| Forward pass, every feature on | 16, the limit | **19 (18): over the limit** | 0 to 6 | the 8th and last group, or the buffers in group 1 next to the lamps' lists |

So B fits the G-buffer pass, but not the forward pass with every feature on. Ways out, none
measured: ask the device for a higher `max_sampled_textures_per_shader_stage` (a fact of each
platform that ADR-0007, decision 6, wants asked of a real device); free sampled textures in the
forward stage, for example by sharing arrays; or leave some features and decals exclusive in
forward mode. This is open (To decide).

Both blend as REQ-RND-087, criterion 5 says: each channel towards the decal's by the coverage,
the normal linearly and normalised.

## 3. Set-up

A standalone program on `wgpu` 31, Vulkan, NVIDIA driver 615.78.08, RTX 2080 SUPER, on the branch
`scratch/818-decal-prototype` (not merged). Its surface shader writes the four targets in the
formats and encodings of `gbuffer.wgsl`, and reads five 1K maps of Rock051 with anisotropy 16.

- **Corridor.** 10 m wide, 64 m long, walls 4 m high, five crates; camera 1.7 m high looking down
  the corridor, 60° vertical field.
  - *Level set*: 100 decals placed as a level places them: dirt at the base of both walls every
    3 m (38), stains on the floor (22), wear along the walk (20), cracks on the walls (20); 99 are
    in view. Plus 9,900 more behind the camera. They cover 9.3% of the surface pixels at 1080p,
    with 1.04 decals per covered pixel (at most 3). A block list holds 1.28 decals per surface
    pixel on average (at most 15).
  - *1,000 in view*: random on the floor and walls, 0.5 to 1.5 m; 994 in view, 38.8% of the
    surface pixels covered, 1.39 per covered pixel (at most 6), 7.0 list entries per pixel (at
    most 122).
- **Decal textures.** Four layers of 512², colour, normal and roughness-metallic arrays, full
  mip chains, RGBA8: 16.8 MB.
- **Time.** Each frame draws all eight modes in one command buffer in rotated order, with
  timestamps at the start and end of each pass. 40 frames of warm-up, 400 measured. For B the
  statistic is the median over the frames of the surface pass time minus that of the surface pass
  without decal code in the same frame (a paired median), with p10 and p90. For A it is the
  median time of its copies plus the median time of its box pass (a sum of two medians); its
  copies are timed with timestamps written between the copy commands.
- **Steps.** A crate on a floor seen from above at an angle; one 3 × 2 × 3 m decal with a fine
  checker covers both. The comparison picture is the prototype's own surface shader reading this
  one decal with ordinary derivatives, outside any loop, from the same arrays, with the same
  sampler and blend. It differs from B only in how the gradients are found. It is **not** the
  reference of REQ-RND-087, criterion 11 (the decal baked into the material's own textures at
  their texture coordinates), which the prototype does not have. Pixels
  are compared after a simple light pass in 8-bit sRGB; a pixel differs when a channel differs by
  more than 8 of 255 (REQ-RND-087, criterion 10). The step band is the pixels in the box whose
  3 × 3 neighbourhood has a step in depth of more than 0.2 m.
- **Trail.** In the engine itself (`decal_trail_scratch` on the same branch), with temporal
  anti-aliasing. A stand-in for the decal: the material of a block of still floor tiles changes at
  once, with no motion, which is what a decal does to the input of temporal anti-aliasing. The
  fixture is given in [Appendix C](#appendix-c-the-trail-fixture).

The corridor and its decal sets are given exactly in [Appendix A](#appendix-a-the-corridor-and-its-decals),
the decal textures in [Appendix B](#appendix-b-the-decal-textures).

What the set-up does **not** cover: the engine's own surface shaders and their register use, the
forward path (where B would run in two passes and does not fit the bindings), decals in the
captures of reflection probes, block-compressed decal textures, the M5, and the path tracer.

## 4. Results

### Time

Added time in milliseconds, median (p10, p90). Two runs agreed within 0.002 ms at 1080p and
0.02 ms at 4K; the table gives the first.

| Mode | 1920 × 1080 | 3840 × 2160 |
|---|---|---|
| Surface pass without decal code (absolute) | 0.240 | 1.016 |
| B, decal code, empty lists | +0.001 (−0.009, +0.010) | +0.001 (−0.033, +0.042) |
| B, level set | **+0.105** (+0.091, +0.120) | **+0.406** (+0.274, +0.568) |
| B, 1,000 in view | +0.455 (+0.432, +0.479) | +1.638 (+1.365, +1.836) |
| A, quad derivatives, level set | +0.149 (copies 0.086, boxes 0.063) | +0.511 (0.322, 0.189) |
| A, neighbour derivatives, level set | +0.153 (0.086, 0.067) | +0.527 (0.322, 0.205) |
| A, neighbour derivatives, 1,000 in view | +0.456 (0.086, 0.370) | +1.659 (0.323, 1.337) |
| A, level set, all 10,000 boxes drawn | +0.164 (0.086, 0.078) | +0.548 (0.322, 0.225) |

- For a level's number of decals, B costs 69% of A at 1080p and 77% at 4K (A's figure is a sum
  of two medians, B's a paired median). A pays its copies whatever the decals cover: 0.086 ms at
  1080p and 0.32 ms at 4K. The copies are needed because this renderer's G-buffer stores
  octahedral normals and F0, which fixed-function blending cannot blend; with another layout
  they could go.
- With 1,000 in view both cost the same. B's loop then walks 7 list entries per pixel for 1.4
  hits; finer blocks would cut that, at the cost of longer lists.
- B's decal code with empty lists costs nothing that the measurement can tell.
- Decals out of view cost B nothing on the GPU: they are culled before the lists are made, and
  the lists of the level set are the same with and without the 9,900 behind the camera (1,545
  entries). Drawing all 10,000 boxes in A without culling adds 0.011 ms at 1080p.
- CPU, one thread: culling 10,000 decals and sorting the 99 in view takes 0.105 ms; 1,000 in view
  take 0.235 ms.

### Steps in depth

![Steps: A with quad derivatives, A with neighbour derivatives](pictures/decals-steps.png)

*Red: pixels that differ from the comparison picture. Left A with quad derivatives, right A with
neighbour derivatives. B has none.*

| Way | Pixels in the box that differ from the comparison picture (of 397,698) | At the steps (of 1,266) |
|---|---|---|
| B | 0 | 0 |
| A, quad derivatives | 394 (0.10%) | 360 (**28.4%**) |
| A, neighbour derivatives | 6 (0.002%) | 2 (0.16%) |

B's gradients, found from the derivatives of the world position, give the same picture as
ordinary derivatives on the same surface. A with quad derivatives shows the line along the steps
that Wronski describes; the neighbour fix removes most of it, for four more depth reads
(+0.004 ms at 1080p). None of the three is measured against the reference of criterion 11, so
this study claims no pass or failure of criterion 11 for any of them.

### Overlaps and the corridor

![Corridor without decals and with the level set (B)](pictures/decals-corridor.jpg)

With the level set at 1080p, B changes 102,809 pixels. A with neighbour derivatives differs from B
in 3,001 of them (2.9%; 2.6% at 4K), where decals overlap and A's single copy lets the later decal
overwrite the earlier. Doing A right needs a copy per layer of overlap, or an order that never
overlaps.

### Memory

| | A | B |
|---|---|---|
| Row of one decal on the GPU | 144 bytes + 48 for its box | 144 bytes |
| Lists, level set, one view | none | 33.8 KB (27.6 KB of block headers, 1,545 entries) |
| Lists, 1,000 in view, one view | none | 50.0 KB (5,585 entries) |
| Rows and lists, 1,000 in view, one view | 191 KB | 193 KB |
| Each further view (probe captures) | its copies | its own lists: 27.6 KB of headers plus 4 bytes per entry |
| Copies of the targets | **33.2 MB** at 1080p, **132.7 MB** at 4K | none |
| Decal textures | any texture | texture arrays: layers of one size and format per array |

### Trail

Share of the pixels that the decal left which differ from the picture without it, in frames 1 to 16
after the move:

| Case | All pixels left (frame 1, frame 16) | Pixels at 3 pixels or more from the new footprint |
|---|---|---|
| Dark stain, still camera | 0.98%, 0.48% | 0 of 18,877 in every frame |
| Dark stain, moving camera | 1.03%, 0.51% | 0 of about 18,600 in every frame |
| Light wear, still camera | 0.87%, 0.01% | 0 in every frame |
| Light wear, moving camera | 0.23%, 0.00% | 0 in every frame |

Distance is counted as in a square: a pixel is within 2 pixels of the footprint when a pixel of
the footprint lies in the 5 × 5 square around it. The pixels that differ all lie within 2 pixels
of the decal's new place: its anti-aliased edge,
which stays (0.48% in frame 16 for the still camera) and is not a trail. Away from it, temporal
anti-aliasing drops the old colour in the first frame: the neighbourhood of a pixel no longer holds
it, and the history is clamped.

## 5. Proposed limits

**Proposed: B.** It costs less for a level's decals, needs no copies of the targets (33 to
133 MB), and composes overlapping decals in one pass. Its costs: decal textures share arrays of
one size and format; the loop is in every shader that writes the material of solid surfaces (a
variant without it when a scene has no decal, REQ-RND-088 criterion 1); in forward mode it runs
in the G-buffer pass too when that pass runs; and in the forward pass it does not fit the
bindings with every feature on (section 2). The last point is open, and the decision record has
to settle it before B is accepted.

Each limit names its metric, its fixture and its pass rule, and says whether it is measured,
chosen, or open. "Measured on the prototype" means a measurement of the prototype's pass, which is
not the engine's: no limit is claimed to pass for the engine.

1. **Time, frame (REQ-RND-088, criterion 5).** Metric: frame time by the clock, the difference of
   the medians of B (the level with decals) and A (without), 300 frames each, 8 rounds, as in
   criterion 3. Pass rule: the median of the 8 differences is at most **0.25 ms** at 1920 × 1080
   and **1.0 ms** at 3840 × 2160, on the RTX 2080 SUPER (Vulkan), with the camera still and with it
   moving; a run whose largest round is more than twice its median round is repeated. The numbers
   are **chosen**: 0.25 ms is 1.5% of a 60 Hz frame, the 4K figure scales it by the pixel count,
   and the prototype's pass costs about 40% of them. **Open**: the placements in the demo's level,
   the path of the camera, the render settings, and how frames are paced and presented. They are
   to be fixed by the maintainer before the code, as ADR-0007 decision 1 asks; this study gives
   only the rule of the level set (Appendix A) as a model. Not measured.
2. **Time, pass (REQ-RND-088, new criterion 6).** Metric: GPU time from the timestamp at the start
   of a pass to the one at its end; the median over 400 frames, after 40 of warm-up, of the
   difference paired within each frame between the pass with decals and the same pass without
   them, the two drawn in each frame in turns. Fixture: the corridor and level set of Appendix A,
   the decal textures of Appendix B, the five Rock051 maps on the surfaces with a repeat of 2 m.
   Passes: with `Surface::Deferred` the G-buffer pass; with `Surface::Forward` and ambient
   occlusion on, the G-buffer pass and the forward pass of the solid surfaces, added. Pass rule:
   at most **0.2 ms** at 1920 × 1080 and **0.8 ms** at 3840 × 2160 on the RTX 2080 SUPER.
   **Chosen**, about twice the prototype's G-buffer-like pass (0.105 ms and 0.41 ms, measured on
   the prototype); the forward case is not measured.
3. **M5 at 2560 × 1440:** open until a run on the Mac.
4. **Memory (REQ-RND-088, criterion 7, formerly 6).** Metric: bytes allocated in the GPU buffers
   that hold the decal rows and lists of one view. Pass rule: at most **160 bytes** of row for each
   decal in view, and at most **256 KiB** in all with 1,000 decals in view; each view, such as a
   probe capture, is counted alone; no copy of a surface target. **Chosen** above the prototype's
   figures (144 bytes; 193 KB, measured on the prototype, which allocates what it uses).
5. **Trail (REQ-RND-087, criterion 14).** Fixture and rule as in Appendix C: in each of the 16
   frames after the move, none of the pixels that the decal covered before the move and that lie
   outside the 5 × 5 square around every pixel it covers after the move differs, by more than 8 of
   255 in any channel, from the same frame without the decal. **Measured on the engine's temporal
   anti-aliasing with the stand-in**: 0 pixels in every frame, both colours, camera still and
   moving. Not measured with decals, which do not exist yet.
6. **Quality against the path tracer (REQ-RND-087, new criterion 17).** ADR-0007 makes the
   distance from the path tracer something to reduce, not a pass mark; this limit only asks that
   the decal adds no distance of its own. Metric: the mean over the mask of the HDR-FLIP of
   `tools/reference` (`compare.rs`, the light part, with the exposures that the tool picks from
   the reference) between each engine picture and the path-traced picture of the scene with the
   decal baked into the textures. Pass rule: for the fixtures of criteria 10 and 12, the mean of
   the picture with the decal is at most **0.01** above that of the baked picture. The figure is
   **chosen**, not derived and not measured: criterion 10 bounds 8-bit differences, not the
   HDR-FLIP of linear pictures. The maintainer may set another after the first measurement.

## What it does not answer

- The numbers and limits that Persson and Sousa and Geffroy give (section 1).
- How many decals a shipped level has in view. The 100 of the level set and the 1,000 of
  REQ-RND-088 criterion 4 are placements of this study, not counts from shipped levels.
- The engine's surface shaders with the loop: register use, the forward path, probe captures.
- Whether B passes criterion 11 against its own reference: not measured (section 4).
- Decals with block-compressed textures, and the size limit that texture arrays impose.
- Other engines with the same scene on the same machine (ADR-0007, decision 2; REQ-RND-088,
  Notes): not measured.

## To decide

1. Read Persson (2011) and Sousa and Geffroy (2016) and add their numbers and limitations to
   section 1 before the decision record (ADR-0005, step 1).
2. How B fits the forward stage: a higher limit of sampled textures asked of each target device,
   fewer textures in that stage, or decals left out of forward mode with some features. Until
   then B is proposed for `Surface::Deferred` only.
3. The fixture of the frame limit: the placements in the demo's level, the path, the settings and
   the pacing (limit 1).
4. Accept, change or reject the limits of section 5 (maintainer, G2).
5. If accepted: candidate B, with the texture arrays (one size per array, or a few arrays by size)
   fixed in the decision record. REQ-RND-087 criterion 3 says that a decal has the textures of a
   material; with arrays, textures of other sizes are resampled when they are loaded.

## Appendix A: the corridor and its decals

Lengths in metres, y up, the camera looking along −z. Boxes are axis-aligned: centre and size.

- Surfaces: floor (0, −0.05, −30) size (10, 0.1, 64); walls (±5.1, 2, −30) size (0.2, 4, 64);
  end wall (0, 2, −62.1) size (10.4, 4, 0.2); crates of side s at (x, s/2, z) for (x, z, s) =
  (−3, −6, 1), (2.5, −10, 1), (−2, −16, 1.2), (3, −22, 1.5), (−3.2, −30, 1). Each face maps the
  five maps with a repeat of 2 m in its own plane.
- Camera: eye (0, 1.7, 0), target (0, 1.2, −20), up +y, 60° vertical field, near 0.1, far 100.
- A decal is a box with a centre, three unit axes (x, +y the side the projection comes from, z)
  and a size along each. *Floor decal*: axes x, +y, z of the world, size (s, 0.5, s) or as given.
  *Wall decal* on the wall whose face looks along `out` = ±1: +y = (out, 0, 0), z = (0, −1, 0),
  x = y × z, size (along, 0.6, height). Every decal: opacity 1, colour factor 1, all four
  channels, normal scale 1, roughness factor 1, metallic factor 0, angle fade full up to 60° and
  zero from 80°, edge fade 0.1 along the axis and 0.05 across (in units of the box).
- Random numbers: `state = seed × 0x9E3779B97F4A7C15 | 1` (64-bit, wrapping); each draw does
  `state ^= state << 13; state ^= state >> 7; state ^= state << 17` and returns
  `(state >> 40) / 2^24`; `range(a, b) = a + (b − a) × draw`. Draws are taken in the order written.
- *Level set* (seed 7, one stream): for i = 0 to 18, z = −2 − 3i, a wall decal at (−5, 0.4, z) with
  out = +1 and one at (5, 0.4, z − 1.5) with out = −1, along 2.8, height 0.8, layer 0, order 0;
  then 22 floor stains at (range(−4, 4), 0, range(−50, −3)), side s = range(1, 2), layer 1,
  order 1; then for i = 0 to 19 a floor wear at (range(−0.8, 0.8), 0, −3 − 2.6i) of size
  (1.2, 0.5, 3), layer 2, order 2; then for i = 0 to 19, with side = −1 for even i and +1 for odd,
  a wall crack at (5 × side, range(1.5, 3), range(−55, −4)), out = −side, along 1, height 1,
  layer 2, order 3. Plus 9,900 floor decals behind the camera (seed 13): (range(−4.5, 4.5), 0,
  range(3, 200)), s = range(0.5, 2), layer 1, order 1.
- *1,000 in view* (seed 11): for i = 0 to 999, s = range(0.5, 1.5), layer i mod 3, order i mod 4;
  when i mod 5 < 3 a floor decal at (range(−4.5, 4.5), 0, range(−55, −3)), else, with side = −1
  for even i and +1 for odd, a wall decal at (5 × side, range(0.3, 3.7), range(−55, −3)),
  out = −side, along s, height s.
- Culling: a decal is in view when the sphere around its box (radius half the box's diagonal)
  is not wholly outside a plane of the view. Lists: 16 columns, 9 rows, 24 slices, the first
  slice to 0.5 m, then logarithmic to 100 m, each decal in every block that the screen rectangle
  and depth range of its sphere touch; within a block the decals sorted by order.

## Appendix B: the decal textures

Four layers of 512 × 512, RGBA8 with full mip chains made by a 2 × 2 box filter (colour in linear
light, stored as sRGB), in three arrays: colour with the mask in alpha, normal (x and y), roughness
(green) and metallic (blue, 0). Sampler: clamp to edge, linear filtering of texels and levels,
anisotropy 16. Layer 0, dirt: colour (0.09, 0.07, 0.05), alpha rising from 0 to 1 towards the base
of the wall, its edge broken by noise; roughness 0.9. Layer 1, stain: (0.05, 0.06, 0.07), a round
mask with a noisy edge, roughness 0.15. Layer 2, wear: (0.35, 0.33, 0.30), a mask where the noise
rises from 0.45 to 0.7 (a smooth step), roughness 0.5. Layer 3, the checker of the steps: 4-texel
squares of (0.9, 0.45, 0.02) and (0.02, 0.01, 0.02), roughness 0.2 and 0.8, flat normal. The noise
is value noise of five octaves; its exact form, which this study **chooses** as part of the fixture,
is `decal_layer` in `scratch/decals/src/textures.rs` at the commit below.

## Appendix C: the trail fixture

1920 × 1080; camera at (0, 4, 6) looking at the origin, 60° vertical field; a matte grey floor (0.5,
roughness 0.9) of 60 × 60 m, and on it, 0.01 m higher, 24 × 24 matte grey tiles of 0.5 m centred on
the origin; the sun of the picture tests (direction (−0.5, −1, −0.3), intensity 2), no sky, an even
light of 0.2. `RenderConfig::default()` with `Smoothing::Temporal`. The decal is a 2 × 2 m square on
the floor centred at (−0.5, 0, 0), in the stand-in the tiles whose centres lie in it; at frame 60 it
moves to (0.5, 0, 0). Two colours: a dark stain (0.08, 0.06, 0.05) and a light wear (0.62, 0.60,
0.57). The camera stands still, or its eye is at x = −1 + 0.02 n in frame n, counted from the first
frame of the 60 that settle. Frame 1 after the move is the first frame drawn with the decal at its
new place.

The pixels counted are those that differ (more than 8 of 255 in any channel) from the picture
without the decal in a picture with the decal before the move, do not in one with the decal after
it, and have no pixel of the latter kind in the 5 × 5 square around them. These masks come from
pictures without temporal anti-aliasing (`Smoothing::None`, 4 frames) at the camera of the frame.
Each frame with the decal is compared with the same frame of the same path without it, drawn by a
second renderer.

## Reproduce

In `scratch/decals/` on the branch `scratch/818-decal-prototype` at commit
`b4a08cbb9e81ba362c395dac8b7247bb4d999424`: `cargo run --release -- cpu out`, `-- steps out`,
`-- timing 1920 1080 out`, `-- timing 3840 2160 out`, `-- coverage 1920 1080 out`. Each takes
under a minute and writes a table to `out/`. The trail: `cargo test -p vibe-engine --test
render_features decal_trail_scratch -- --ignored --nocapture`.

The steps figure is `out/steps-a-quad.png` and `out/steps-a-neighbour.png` over
`out/steps-reference.png`, pixels that differ by more than 3.2% marked red (`magick compare -fuzz
3.2%`), cropped to 520 × 420 at (700, 330), side by side. The corridor figure is
`out/corridor-none-1920.png` and `out/corridor-b-1920.png` at half size, side by side, JPEG at
quality 88.
