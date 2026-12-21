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
(criterion 6, now 7), the trail when a decal moves (REQ-RND-087, criterion 14) and the quality against
the path-traced reference (REQ-RND-087, Notes). What do the two published ways cost in this
renderer, how good are they, and which limits follow?

## Today

Read on `develop` at `4b0fc94a`.

- `gbuffer.wgsl` writes four targets: normals (`Rgba16Float`, the mapped and the flat normal,
  each octahedral, in view space), reflectance (`Rgba8Unorm`: roughness and F0, where F0 is
  `mix(0.04, base, metallic)`), base colour and metallic (`Rgba8UnormSrgb`), emissive and
  occlusion (`Rgba16Float`). `Surface::Forward` writes no such targets.
- `light_clusters.rs` sorts lamps into 16 × 9 × 24 blocks of the view on the CPU (Olsson,
  Billeter, Assarsson 2012; slices after Sousa and Geffroy 2016): for each block an offset and a
  count, then the entries.
- No decals, vertex colours or blending of two materials exist.

## 1. Sources

| Source | Read |
|---|---|
| Wronski: *Fixing screen-space deferred decals*, 2015 (blog) | Full text. Decals drawn as boxes take the derivatives of their texture coordinates across the 2 × 2 pixel quad; at a step in depth these jump, the sampler picks a far too coarse level, and a line shows along the step. He calls such decals unshippable without a fix, lists fixes (clamping, dropping mips, stored levels, derivatives from the neighbours) and their costs, and says decals read in the surface shader work properly only with texture arrays or atlases, "which add a quite restrictive size limitation". No times are given |
| Barré-Brisebois, Hill: *Blending in Detail*, 2012 (blog) | Full text. Ways to blend two normal maps; decals are one use. Only instruction counts (5 to 9 ALU instructions on a shader model 3 virtual ISA), no times. Its own method can give a negative z that breaks two-channel storage unless z is clamped |
| Persson: *Volume Decals*, GPU Pro 2, 2011 | **Not read**: the author's page returned a connection check instead of the text |
| Sousa, Geffroy: *Advances in Real-Time Rendering*, SIGGRAPH 2016 | **Not read**: the course page was read, the slides (15 MB) could not be fetched. Its abstract does not mention decals |

ADR-0005 asks for sources that are read, with the conditions of their numbers. That step is only
half done: the two sources of the candidates themselves are not read, and no source gives a time
or a memory figure. Every number below is our own measurement. Reading the two sources is the
first item under [To decide](#to-decide).

## 2. Candidates

- **A: boxes after the surfaces** (Persson 2011, as #818 proposes). After the surface pass each
  decal draws the back faces of its box, finds the surface point from the depth, and writes the
  blended values into the targets. In this renderer fixed-function blending cannot do it: the
  normals are octahedral and F0 depends on the base colour and the metallic value. So A reads
  copies of the normals, reflectance and base colour targets, taken before its pass, and writes
  the blended values. One copy is a lower bound: two decals that overlap read the same copy, so
  the second overwrites the first. Measured with the derivatives of the 2 × 2 quad and with
  Wronski's fix (for each axis, the smaller difference to the two neighbours' points: four more
  depth reads).
- **B: lists in the surface shader** (Sousa and Geffroy 2016). The CPU culls the decals and sorts
  those in view into the 16 × 9 × 24 blocks that lamps use. The surface shader loops over the
  decals of its block, and reads their textures with `textureSampleGrad`, the gradients taken from
  the derivatives of the world position before the loop. Decal textures sit in texture arrays,
  one per channel. The same loop serves the deferred and the forward surface shaders, and every
  view that draws surfaces, including the captures of reflection probes.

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
  statistic is the surface pass time minus that of the surface pass without decal code in the
  same frame; for A it is the time of its copies plus its box pass. Median, with p10 and p90.
- **Steps.** A crate on a floor seen from above at an angle; one 3 × 2 × 3 m decal with a fine
  checker covers both. The reference is the surface shader reading this one decal with ordinary
  derivatives, outside any loop: what the decal baked into the surface's material gives. Pixels
  are compared after a simple light pass in 8-bit sRGB; a pixel differs when a channel differs by
  more than 8 of 255 (REQ-RND-087, criterion 10). The step band is the pixels in the box whose
  3 × 3 neighbourhood has a step in depth of more than 0.2 m.
- **Trail.** In the engine itself (`decal_trail_scratch` on the same branch), with temporal
  anti-aliasing, at 1920 × 1080: a floor of 0.5 m tiles, of which a 2 × 2 m block has the decal's
  colour. At frame 60 the block moves by 1 m. This is what a decal does to the input of temporal
  anti-aliasing: the material of a still surface changes at once, with no motion. Each frame after
  the move is compared with the same frame of the same path without the decal. Two colours (a dark
  stain, 0.08 on 0.5 grey; a light wear, 0.62), camera still and moving sideways 0.02 m per frame.

What the set-up does **not** cover: the engine's own surface shaders and their register use, the
forward path, decals in the captures of reflection probes, block-compressed decal textures, the
M5, and the path tracer.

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

- For a level's number of decals, B costs 69% of A at 1080p and 77% at 4K. A pays its copies
  whatever the decals cover: 0.086 ms at 1080p and 0.32 ms at 4K.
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

*Red: pixels that differ from the reference. Left A with quad derivatives, right A with neighbour
derivatives. B has none.*

| Way | Pixels in the box that differ (of 397,698) | At the steps (of 1,266) |
|---|---|---|
| B | 0 | 0 |
| A, quad derivatives | 394 (0.10%) | 360 (**28.4%**) |
| A, neighbour derivatives | 6 (0.002%) | 2 (0.16%) |

B reads the decal with the derivatives of the surface itself and gives the reference exactly.
A with quad derivatives shows the line that Wronski describes and fails criterion 11 of REQ-RND-087
(at most 1% at the steps); the neighbour fix passes it, for four more depth reads (+0.004 ms at
1080p).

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
| Lists, level set | none | 33.8 KB (27.6 KB of block headers, 1,545 entries) |
| Lists, 1,000 in view | none | 50.0 KB (5,585 entries) |
| Rows and lists, 1,000 in view | 191 KB | 193 KB |
| Copies of the targets | **33.2 MB** at 1080p, **132.7 MB** at 4K | none |
| Decal textures | any texture | texture arrays: layers of one size and format per array |

### Trail

Share of the pixels that the decal left which differ from the picture without it, in frames 1 to 16
after the move:

| Case | All pixels left (frame 1, frame 16) | Pixels 2 or more pixels from the new footprint |
|---|---|---|
| Dark stain, still camera | 0.98%, 0.48% | 0 of 18,877 in every frame |
| Dark stain, moving camera | 1.03%, 0.51% | 0 of about 18,600 in every frame |
| Light wear, still camera | 0.87%, 0.01% | 0 in every frame |
| Light wear, moving camera | 0.23%, 0.00% | 0 in every frame |

The pixels that differ all lie within 2 pixels of the decal's new place: its anti-aliased edge,
which stays (0.48% in frame 16 for the still camera) and is not a trail. Away from it, temporal
anti-aliasing drops the old colour in the first frame: the neighbourhood of a pixel no longer holds
it, and the history is clamped.

## 5. Proposed limits

**Choice: B.** It costs less for a level's decals, needs no copies of the targets (33 to 133 MB),
serves `Surface::Forward`, the captures of reflection probes and overlapping decals without more
passes, and has no line at steps. Its cost: decal textures share arrays of one size and format,
and the loop is in every surface shader (a variant without it when a scene has no decal,
REQ-RND-088 criterion 1).

1. **Time, frame (REQ-RND-088, criterion 5).** On the RTX 2080 SUPER (Vulkan), the demo's level
   with decals placed as in the level set (about 100 in view, 8 to 12% of the surface pixels
   covered, about one decal per covered pixel) adds at most **0.25 ms** per frame at
   1920 × 1080 and **1.0 ms** at 3840 × 2160, frame time by the clock, A against B as in
   criterion 3. 0.25 ms is 1.5% of a 60 Hz frame; the 4K figure scales it by the pixel count. The
   prototype's pass costs about 40% of these; the rest is left for the engine's heavier surface
   shaders, the forward path and the probe captures. **Not measured on the governed path**: the
   demo has no decals yet.
2. **Time, pass (REQ-RND-088, new criterion 6).** The pass that draws the solid surfaces of the
   corridor fixture of this study, ported to the engine, adds at most **0.2 ms** at 1920 × 1080
   and **0.8 ms** at 3840 × 2160 with the level set. Pass time: GPU timestamps at the start and end
   of the pass, the median of the differences paired within each frame against the same pass
   without decals, 40 frames of warm-up and 400 measured, in rotated order. Measured on the
   prototype's pass only: 0.105 ms and 0.41 ms.
3. **M5 at 2560 × 1440:** not measured. Its limit stays open until a run on the Mac.
4. **Memory (REQ-RND-088, criterion 7, formerly 6).** At most **160 bytes** on the GPU for each decal in view
   (prototype: 144). With 1,000 decals in view, the rows and lists together at most **256 KiB**
   (prototype: 193 KB). No copy of a surface target. Measured on the prototype.
5. **Trail (REQ-RND-087, criterion 14).** In each of the 16 frames after a move, no pixel that the
   decal covered before and that lies **2 pixels or more** from what it covers after differs, by
   more than 8 of 255 in any channel, from the picture without the decal; at 1920 × 1080, with
   the camera still and moving. Measured on the engine's temporal anti-aliasing with a stand-in
   for the decal (a change of the material of still tiles): 0 pixels in every frame. The decal
   itself is not measured until it exists.
6. **Quality against the path tracer (REQ-RND-087, new criterion 17).** ADR-0007 makes the distance from the
   path tracer something to reduce, not a pass mark. The proposal is that the decal adds no
   distance of its own: for the fixtures of criteria 10 and 12, the mean FLIP over the mask of the
   decal picture against the path-traced picture of the scene with the decal baked into the
   textures exceeds that of the baked picture by at most **0.01**. The figure is not measured; it
   is the bound that criterion 10 already implies (at most 1% of the pixels differ, each by a FLIP
   of at most 1), so the limit records the distance and does not loosen criterion 10. A tighter
   figure can follow the first measurement with the engine.

Against these limits, B in the prototype stays inside limits 2, 4 and the steps of criterion 11
of REQ-RND-087. Limits 1, 5 and 6 are not shown for decals until the engine has them.

## What it does not answer

- The numbers and limits that Persson and Sousa and Geffroy give (section 1).
- How many decals a shipped level has in view. The 100 of the level set and the 1,000 of
  REQ-RND-088 criterion 4 are placements of this study, not counts from shipped levels.
- The engine's surface shaders with the loop: register use, the forward path, probe captures.
- Decals with block-compressed textures, and the size limit that texture arrays impose.
- Other engines with the same scene on the same machine (ADR-0007, decision 2; REQ-RND-088,
  Notes): not measured.

## To decide

1. Read Persson (2011) and Sousa and Geffroy (2016) and add their numbers and limitations to
   section 1 before the decision record (ADR-0005, step 1).
2. Accept, change or reject the limits of section 5 (maintainer, G2).
3. If accepted: candidate B, with the texture arrays (one size per array, or a few arrays by size)
   fixed in the decision record. REQ-RND-087 criterion 3 says that a decal has the textures of a
   material; with arrays, textures of other sizes are resampled when they are loaded.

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
