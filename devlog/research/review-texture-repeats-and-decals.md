# Review: texture repeats and decals against the state of the art

| Field | Value |
|---|---|
| State | Written. Two verdicts and two questions wait for the maintainer. No requirement and no decision record changes its status here |
| Started | 2026-12-25, issues #765 and #818, asked for by the maintainer's hold of 22 December 2026 on both |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md), `CONTRIBUTING.md` 6.4 |
| Reviews | [Study: Hiding the repeats of a texture](study-texture-repeats.md), [Study: Decals for dirt, stains and wear](study-decals.md) |

## Question

Two studies chose a technique each: a triangle grid with sharpened weights for
[REQ-RND-085](../../docs/requirements/rendering/REQ-RND-085.md), and decal lists read in the surface
shader for [REQ-RND-087](../../docs/requirements/rendering/REQ-RND-087.md) and
[REQ-RND-088](../../docs/requirements/rendering/REQ-RND-088.md). The maintainer stopped both before
code. For each topic this review asks: what was proposed and decided, what the published work of
2018 to 2026 offers, where the field goes for 2027 to 2030, whether the candidate stands, and what
the implementing pull request has to measure.

## How to read it

- A statement with a source name comes from that source, which was opened and read for this review.
  [Sources](#sources) says how much of each was read. [Not read](#not-read) lists what could not be
  opened; no statement rests on those.
- A statement marked "(inference)" is this review's reading, not a fact from a source.
- Numbers of other work carry their machine and conditions. They are not comparable with ours.
- A slide number is the number of the page in the file that was read.
- Following `CONTRIBUTING.md` 6.4, a technique is named by what it does. A talk whose title names an
  engine or a product of one is cited by authors, year and venue, without title or address. Game
  titles are given as published, as on the [sources page](../../docs/rendering/record-sources.md) of
  the renderer record.

## Today

Read on `develop` at `b1a32b24`.

- A material binds five textures, each with its own sampler, in bind group 4. The surface shader
  uses seven bind groups (`docs/rendering/record-surface-light.md`, "Supporting parts").
- With every feature on, the forward pass binds 16 sampled textures in its fragment stage, which is
  the device limit. The G-buffer pass binds 5 (`study-decals.md`, section 2).
- Lamps and their lists are two read-only storage buffers in group 1
  (`crates/vibe-renderer/src/pbr/bindings.rs:38-44`). Lamps are sorted into 16 × 9 × 24 blocks of
  the view on the CPU.
- The web became a target on 25 December 2026 (#1264). A browser gives these defaults for a device:
  4 bind groups, 16 sampled textures and 16 samplers for a stage, 8 storage buffers for a stage, 256
  layers in a texture array, 8192 texels along a side (WebGPU 2026, table of limits). The plan on
  #1264 moves the lit pipeline to four bind groups and has not yet counted whether it then fits 16
  sampled textures.
- No virtual texture, no visibility buffer, no binding arrays and no hardware rays are in use
  (`docs/rendering/record-architecture.md`). No browser ships binding arrays or ray queries (the same
  page, "API features in wgpu and WebGPU").
- The two development machines are an Apple M5 and an NVIDIA GeForce RTX 2080 SUPER.

---

## Part 1: Hiding the repeats of a texture (#765)

### 1.1 What was proposed and what was decided

The study compared two ways on equal inputs on the RTX 2080 SUPER. Both lay a triangle grid over
the surface, give each corner a random offset and read every map at three offsets.

- **A, sharpened mix.** The three weights are raised to an exponent γ and normalised. With γ = 8 and
  contributions below 1/64 skipped: +0.27 ms at 1920 × 1080 and +1.39 ms at 3840 × 2160 for five
  maps on a plane in perspective; 93 % of the contrast kept; no extra binding or byte.
- **B, distribution-preserving mix.** Each map is stored with a Gaussian value distribution and a
  table turns the mix back. +0.91 ms and +3.69 ms; 96 % of the contrast; 8 more textures bound.

The study proposed A. The decisions recorded on #765, in the words written there:

- 22 December 2026, acceptance: "REQ-RND-085 is accepted (Medium) with candidate A of the study."
  The technique is "a triangle grid with an offset per corner and sharpened weights, at γ = 8 with
  small contributions skipped". "the three unread sources do not block acceptance". "M5 and motion:
  these are settled in the implementing pull request, not before it." The field is `vary_repeats`.
- 22 December 2026, hold: "implementation does not start until a review of the state of the art
  (2020–2026) checks the accepted candidate against what the engine has to match in 2027–2030. The
  G2 acceptance above stands until that review reports."

The study had not read its three sources. This review read one in full, one in its main sections
and the third as slides (1.2). Candidate A is the published method of Mikkelsen 2022 without its
weighting by content. Candidate B is the method of Heitz and Neyret 2018 as built by Deliot and
Heitz 2019. The prototype skews its grid with the matrix that both published listings use.

### 1.2 State of the art

| Way | Source | What it says, with its conditions |
|---|---|---|
| Triangle grid, three reads, mix with kept distribution | Heitz and Neyret 2018 (slides) | 0.29 ms for one 256² input at 1920 × 1080 on a GeForce GTX 980; 0.11 ms when the input is already Gaussian. A plain mix of three reads takes 0.1 ms and has uneven contrast (slides 26, 61, 73). Fails on "strong patterns and spatial correlations" (slide 75) |
| The same, made practical | Deliot and Heitz 2019 | "About four times the cost" of a plain repeat: 0.200 against 0.052 ms for a 1024² RGB8 texture, full-screen at 1920 × 1080 on a GTX 980 (Table 1.1). Needs a decorrelated colour space, a table filtered for each mip level, and a rescaled distribution before block compression (sections 1.4 to 1.6). It "cannot be used with repetitive or strongly correlated patterns" (section 1.8) |
| Sharpened weights | Burley 2019 | Raising the weights to γ "can reduce ghosting artifacts and better preserve structured texture details", with or without the kept distribution. "For most textures a value of γ = 4 works well"; γ = 8 is shown for strongly structured inputs (section 7, Figure 13). Its timings are of a CPU with 24 cores and do not apply here |
| Sharpened weights on the original maps | Mikkelsen 2022 | Drops the kept distribution so that the shader reads the original textures; this "is particularly sensible for a normal map". γ = 7. Each weight is also multiplied by a measure of its own sample (luminance for colour, steepness for normals, β = 0.6), which spreads the borders between tiles along the content. Normals are mixed as slopes. An extra contrast curve for colour is "a compromise between preserving contrast and not making the hexagonal boundaries noticeable". Reads use explicit gradients. Offers a random turn for each tile. Gives no times |
| Two reads in place of three | Lutz, Sauvage and Dischler 2023 | A grid of overlapping squares needs "only two texture accesses". A second part picks the offsets by importance so that the result keeps the correlations of the input; that part needs a stored density and a stored local mean (sections 5.2, 7.1, 8) |
| Offsets that follow a field | Wendling, Ravaglia and Sauvage 2025 | Adds a deformation field to the grid, to control scale and direction over a mesh and hide seams of its mapping. Only the abstract and part of section 6 were read |
| Patterns made of regions | Lutz and Gilet 2026 | The grid methods handle textures "with little spatial organization" or periodic ones, not "distinct, non-periodic regions". Their way keeps the pattern and exchanges the statistics of its regions. It needs a region map and tables for each region. 0.95 to 1.35 ms for its two cheaper forms and 3.0 to 3.25 ms for the third, against 0.30 ms for the grid method and 0.25 ms for a plain repeat, at 1920 × 1080 on a GeForce RTX 4080 SUPER, anisotropy 16, 1024² inputs, 8 textures (Table 1) |
| A mix by frequency band | Wronski 2025 | Mixes coarse mip levels over a wide zone and fine ones over a narrow zone, with no preparation. Works on the triangle grid. Each band adds a read of a coarser level for each copy. Blending two textures at 3840 × 2160 on an RTX 4090: no overhead observed up to three bands, 0.087 to 0.134 ms for four to seven (Table 1). "The biggest disadvantage is the increased cost" |
| One random read in place of the mix | Fajardo et al. 2023; Pharr et al. 2024 | A weighted mean of three reads can be replaced by one read chosen by the weights. Shown for the three reads of a projection along the axes; a vendor's temporal upscaler removed the noise in their scenes. On a high-contrast test the noise stays "barely perceptible" in magnified areas |
| Random turn of each terrain layer | Etienne 2023 | Each vertex gets one of 16 turns of the layer's texture. A pixel then reads the layer four times in place of once (slide 12). The result is written into pages of a virtual texture, not shaded every frame |
| A virtual texture as a way round | Etienne 2023 | Layers and decals are composed into pages of 248² texels with a border of 4, once, and reused. 4 to 20 pages are composed in a frame; the requests of the GPU reach the CPU three frames later; the six coarsest levels are baked ahead. It is "still possible to see low resolution" pages "from time to time" (slides 29, 33, 35, 42, 46). The repeats of the layers are still hidden by the turn above, inside the composition |
| Learned storage of a material's textures | Vaidyanathan et al. 2023; Weinreich et al. 2024; Belcour and Benyoub 2025; a studio's report of 2026; Ye et al. 2026 | See below |

**Learned textures and materials.** These change how texels are stored, not whether a texture
repeats (inference).

- Vaidyanathan et al. 2023 store all maps of a material as features read by a small network. They
  name "layering tiled materials" among the practices that limited storage forces on games
  (section 1). Drawing with it costs 1.15 to 1.92 ms against 0.49 ms with block-compressed maps, in
  their test with one material of 4096² on an RTX 4090 (Table 4). It always decodes every channel.
- Weinreich et al. 2024 and Belcour and Benyoub 2025 keep the features in ordinary block-compressed
  textures, so the hardware filters them. The first reports 0.6 ms more than ordinary textures for a
  full screen at 3840 × 2160 on an RTX 2070. The second finds that anisotropic filtering of the
  features works and supposes that "blending latent codes results in blended outputs" (section 3.3).
- A studio reports shipping the first of these in a game in 2026: about 30 % less texture memory,
  used only on a subset of assets because of the decoding time.
- Ye et al. 2026 describe the second way in use: decode whole textures into block-compressed ones
  when they are streamed in, so that no network runs while drawing.
- Zeltner et al. 2024 read their learned material from a "latent texture" with ordinary texture
  coordinates. Pajouheshgar et al. 2024 grow a texture on the vertices of a mesh without texture
  coordinates; only their abstract and introduction were read.

**What the lists of this review's task missed.** The weighting by content (Mikkelsen 2022), the
two-read grid, the exchange of statistics for patterned textures and the mix by frequency band are
the additions since the study's sources.

### 1.3 Where the field goes, and what it means for A

- **Evidence.** The line from 2018 to 2026 keeps the triangle grid. Later papers add to it; none
  read here replaces it. The costlier ways (kept distribution, statistics of regions) need extra
  textures or tables. A renderer with a visibility buffer already reads textures with explicit
  gradients, at under 2 % of its material pass (Karis, Stubbe and Wihlidal 2021, slide 107), and
  keeps repeating detail maps (slide 8). Learned compression keeps hardware filtering in the forms
  that shipped.
- **Inference.** A is a function from texture coordinates and their gradients to three reads. It
  needs no neighbouring pixels. So it runs unchanged in a material pass after a visibility buffer,
  in the shading of a ray hit, and in the composition of a virtual-texture page. If textures are
  decoded at load, A reads them as today. If they are decoded at each read, A costs three decodes,
  or mixes the features first and relies on the supposition above; that would have to be measured.
- **Inference.** A virtual texture would move the cost of A from every frame to the composition of a
  page, and would make a costlier mix affordable. It does not remove the need for a mix. The engine
  has no virtual texture, and the record lists it as an option, not a plan.
- **WebGPU.** A adds no binding, so the limits of a browser do not touch it. B would add 8 sampled
  textures to a stage that is at 16.

Nothing read makes A a dead end. B stays out for the reasons of the study, and its own authors
list three repairs it needs before it is usable (Deliot and Heitz 2019).

### 1.4 Verdict

**Candidate A stands, with two changes.**

1. **Weight by content, with one set of weights for all maps.** The study saw the straight edges of
   the grid at γ = 8 on its hard pattern. Mikkelsen 2022 multiplies each sharpened weight by a
   measure of the sample to break such edges. To keep criterion 3 of REQ-RND-085 (the same
   positions and relative contributions for every map), the measure comes from one map and the
   resulting weights serve all five (inference). The pull request compares this with the plain
   weights on the moving sequence of criterion 6 and keeps it only if the edges are less visible.
   It adds no read. Skipping is decided before the reads, from the weights of the position alone.
2. **Measure light, not only emission.** Criterion 4 measures an emissive square. Mixed normals are
   flatter where copies overlap, so a highlight can differ there (inference; Mikkelsen 2022 and
   Pharr et al. 2024 both treat normals apart from colours). The pull request adds the mean and the
   deviation of a lit plane with a normal map, on against off, under a low light.

What stays as accepted: γ = 8 with skipping (the sources use 4 to 8), no turn of the copies
(criterion 3), the integer hash of the prototype, explicit gradients, a separate shader for
materials without the option, and the limits of criterion 7. With γ = 8 and skipping a pixel reads
1.44 copies of a map on average (from the study's shares: 61 %, 34 %, 5 %), fewer than the two of
the two-read grid, so that grid is not worth a change (inference).

The decision record should say what A cannot do: every source limits the grid to textures without
a strong pattern. Bricks and planks stay with the option off. Lutz and Gilet 2026 is the published
way for patterned textures; it needs a region map for each material and at least three times the
time of the grid in its authors' test, so it is a later requirement, not part of this one.

**Cost in the renderer as it is.** No binding, no buffer, no stored byte. One more variant of the
surface shader for each entry that draws opted-in materials. Nothing changes for the four bind
groups or the 16 textures of the web.

**To measure in the implementing pull request.**

| What | How | Rule |
|---|---|---|
| Motion and flicker | `vibe-benchmark stability`, a new file of walks over a floor and a wall with a repeating material: camera still, walking, turning; option off and on; with temporal smoothing | Report "largest step of a part", "step of the whole picture", "flicker, parts" and "worst 1 %" for both. Proposed, chosen and not measured: no jump listed with the option on that is absent with it off, and no number more than 1 step of 255 above off |
| Grid edges | The moving sequence of criterion 6, plain weights against weights by content | The maintainer judges the films; the choice goes into the decision record |
| Time | The fixture of criterion 7 in the engine's passes, deferred and forward, at 2560 × 1440 on the RTX 2080 SUPER and on the M5, with block-compressed and uncompressed maps | RTX 2080 SUPER: the accepted 0.5 ms at 1920 × 1080 scales by pixels to 0.9 ms at 2560 × 1440 (proposed). M5: the limit is set from this run, as accepted on 22 December |
| Ordinary materials | Pass time of a material without the option, shipped shader against a build without it | At most 1 %, as accepted |
| Highlight | Change 2 above | Reported; the maintainer sets a limit after the first run |

### 1.5 Question for the maintainer

**Does the implementing pull request of REQ-RND-085 start now, with candidate A as accepted on
22 December and the two changes of 1.4?** Advised answer: **yes**.

---

## Part 2: Decals (#818)

### 2.1 What was proposed and what was decided

The study compared two ways on equal inputs on the RTX 2080 SUPER, in a corridor with 100 decals
in view.

- **A, boxes after the surfaces.** Each decal draws its box and writes into the surface targets.
  In this renderer it needs copies of three targets: 33 MB at 1920 × 1080, 133 MB at 3840 × 2160.
  +0.15 ms and +0.53 ms. Overlapping decals come out wrong in 2.9 % of the changed pixels. A line
  shows along steps in depth unless four more depth reads repair it.
- **B, lists in the surface shader.** The CPU sorts the decals in view into the blocks that lamps
  use; the surface shader loops over the list of its block. +0.105 ms and +0.41 ms. No copies, no
  line at steps, overlaps in order. It adds 3 texture arrays (or 2), 2 storage buffers and 1
  sampler. It fits the G-buffer pass and not the forward pass, which would need 19 (or 18) sampled
  textures against 16.

The study proposed B for `Surface::Deferred` and left the forward pass open. Decisions recorded on
#818:

- 21 December 2026: "The study that REQ-RND-085 (and, for #818, REQ-RND-087 to 089) waits for is
  authorized". No acceptance followed; the requirements are Proposed.
- 22 December 2026, hold: "the G2 decision on REQ-RND-087 and REQ-RND-088 waits for a review of the
  state of the art in decals (2022–2026) and for the 2027–2030 direction of the renderer. Both
  candidates of the merged study come from designs of the previous decade. Candidates follow from
  that review and are measured on equal inputs."

The study had not read the source of B. This review read its slides on decals: B is the design of
Sousa and Geffroy 2016, with texture arrays in place of their atlas.

### 2.2 State of the art

| Way | Source | What it says, with its conditions |
|---|---|---|
| Boxes drawn into the surface targets | Wronski 2015; Lagarde and Golubev 2018; Bahnassi 2021 | Lines along steps in depth make the plain form "unshippable" without a repair (Wronski). It depends on the layout of the targets, needs a blend mode for each case, and gives no decals on forward or transparent surfaces (Lagarde and Golubev, slide 53). Bahnassi describes it as the way of deferred renderers and keeps it for what the camera sees in a hybrid renderer |
| Boxes drawn into targets of their own, before the surfaces | Lagarde and Golubev 2018; Hable 2024 | Four targets hold colour, normal and the other channels, each with its own coverage. The surface pass reads them. Works for deferred and forward. "Requires full depth prepass"; the forward path also writes normals in that pre-pass and repairs them after the decals. No fade by the angle of the surface, no transparent receivers (slides 52 to 60). Times of a simple scene, machine and size not given: the decal pass 0.16 ms for 10 decals, 0.45 for 100, 2.68 for 800; reading the targets raises the surface pass from 0.56 to 0.92 ms even with no decal (slide 65). A design of 2024 with a visibility buffer still assumes it: its depth pre-pass writes normals "because they are necessary for" these decals (Hable, slide 145) |
| Lists in the surface shader | Sousa and Geffroy 2016; Geffroy, Gneiting and Wang 2020; Lagarde and Golubev 2018; Hammer 2019 | Decals are sorted into the clusters of the lamps and read while the surface is drawn: normal blending, "linear correct blending for all channels", sorting, transparent receivers, "0 drawcalls". One atlas of 8192² in BC7. "Limited to 4k per view frustum", "generally 1k or less visible" (2016, slides 11 to 13). In 2020 the same line had "thousands of lights or decals in some scenes" and moved the sorting to the GPU, a mix of tiles and clusters with a budget under 0.5 ms (slides 4, 9). Lagarde and Golubev use it for transparent surfaces with one atlas: 100 decals raise their forward pass from 3.22 to 3.60 ms, 800 are "not supported". Mip levels cannot come from ordinary derivatives inside the loop; they take them from the world position (their slide 64). Hammer runs the loop in the light pass: decals then stay unseen by ambient occlusion and reflections, and gradients from depth flicker at steps (slides 33, 37 to 43) |
| Decals that belong to a mesh | Geffroy, Gneiting and Wang 2020; Lagarde and Golubev 2018 | Small decals are authored as part of a mesh. After the depth pass their index is drawn into an 8-bit target (about 0.05 ms); the surface shader reads the index and a list of projections of the instance. At most 254 projections for a sub-mesh, flat receivers only, up to a million decals in a level, "binned decals always on top" (slides 25 to 32) |
| Decals composed into a virtual texture | Etienne 2023; Sousa and Geffroy 2016 | Terrain decals, decals along curves and box decals are composed into the pages with the layers, in a fixed order of kinds. Decals sit in a quad tree that is streamed. "Virtual texturing is a static cache": moving decals are an idea, not built (slides 36 to 40, 70). The 2016 design left stamping into a virtual texture for lists: "faster workflow / less disk storage" |
| Decals for rays | Bahnassi 2021 | A ray hit has no screen lists and no screen targets. Each decal becomes a box in an acceleration structure, and a very short ray from the hit point asks which boxes hold it. In a test scene of 261,978 triangles with 36,582 decals on an RTX 3080: 0.71 ms without decals, 0.81 ms with one decal for a point, 0.84 ms with up to three in order (Table 27-1). A forward renderer could find its decals the same way |
| How normals meet | Barré-Brisebois and Hill 2012; Sousa and Geffroy 2016; Lagarde and Golubev 2018; Hammer 2019 | The two renderer talks of 2016 and 2018 blend every channel linearly by coverage. Hammer turns the decal's normal onto the surface's by default, because a linear blend flattens. The 2012 article gives that operation at 6 instructions before the last normalisation |
| Culling of the lists | Drobot 2017 | Tiles with depth bins take 15 % less time for the opaque pass than tiles alone, in one scene on a PlayStation 4, at about the memory of clusters (slides 33, 39). Lamps, probes and decals share the structure (slide 19) |

**What was looked for and not found.** The pages of the "Advances in Real-Time Rendering" course
of 2021 to 2026 were searched for the word "decal": no abstract has it. No talk or paper of 2022 to
2026 with a new way to draw decals was found. No source on wetness or puddles as decals from 2020
on was found; REQ-RND-087 covers a puddle as a decal that changes roughness alone.

**A count from a shipped renderer.** The study wrote that no source gave the number of decals in
view. Sousa and Geffroy 2016 give one: at most 4,000 in the view, "generally 1k or less visible".
The 1,000 of REQ-RND-088, criterion 4, agrees with it.

### 2.3 Where the field goes, and what it means for B

- **Evidence.** The ways of 2011 to 2018 are still the ways. The newest sources read apply them to
  new frames: a visibility buffer with decal targets (2024), a virtual texture with composed decals
  (2023), rays with boxes in an acceleration structure (2021), lists with better sorting (2020).
  The maintainer's remark that both candidates are of the previous decade is right, and nothing
  newer was found to replace them.
- **Inference.** What changes by 2030 is where a decal is looked up, not how it is blended. A list
  for each view serves the camera and the captures of reflection probes. It does not serve a ray
  hit or the rays of the light probes, which need a structure in world space. A material pass after
  a visibility buffer can run the same loop once for each pixel. A virtual texture could take still
  decals at composition with the same blend. So the rows of the decals, their textures and the
  blend of B carry over; its lists are the part that later gets a second form.
- **Inference.** Decal targets fit this renderer worse than lists. They need three or four more
  screen targets (three of RGBA8 are 44 MB at 2560 × 1440), a depth pre-pass with normals before
  them, at least one more sampled texture than B in each surface shader, and the repair at steps in
  depth. They cannot fade by the angle of the triangle, which criterion 7 of REQ-RND-087 asks for,
  without that normal target. On the tile-based GPU of the M5 they add a pass over the screen.
  Their gain is a surface shader without a loop.
- **WebGPU.** B needs 2 sampled textures, 1 sampler and 2 storage buffers more. The G-buffer pass
  goes from 5 to 7 sampled textures of 16. The forward pass would go from 16 to 18. Texture arrays
  of 256 layers and a side of 8192 are within the defaults. Binding arrays, which Hammer 2019 uses
  to avoid arrays and atlases, are not in any browser.

Nothing read makes B a dead end. Candidate A of the study is out: copies of the targets, wrong
overlaps and no forward path.

### 2.4 Verdict

**Candidate B stands, with four changes.**

1. **Two texture arrays, not three.** One for colour and coverage, one for the normal's x and y with
   roughness and metallic. That is the smaller count the study names. The pull request checks the
   packed second array under block compression, which the study did not measure.
2. **The forward pass is part of the work.** REQ-RND-087 asks for the same picture with both
   surfaces. B needs two sampled textures freed in the forward stage. The move to four bind groups
   for the web (#1264) has to re-count those 16 textures anyway. The decision record names which
   two are freed, and shows the counts of sampled textures, samplers, storage buffers and bind
   groups for each surface pass against the defaults of a browser. This review did not study the 16
   textures one by one.
3. **One place asks "which decals are here".** The loop reads its decals through one function. Today
   it reads the blocks of the view. A structure in world space can replace it when rays need decals
   (inference from Bahnassi 2021). Decals in the rays of the light probes stay a later requirement,
   as the Notes of REQ-RND-087 say.
4. **The gradients are fixed before the loop, and flicker at steps is measured.** B already takes
   them from the world position, as Lagarde and Golubev do. Hammer 2019 reports flicker where they
   are taken from depth. The pull request shows with the stability tool that a walk past a step in
   depth under a decal adds no flicker.

What stays as proposed: blending every channel linearly by coverage (criterion 5; two shipped
designs do so), 1,000 decals in view, the limits of time, memory and trail of the study's section 5.
Turning the decal's normal onto the surface's is a mode for a later requirement.

**Cost in the renderer as it is.** Two texture arrays, one sampler and two storage buffers beside
the lamps' two; 144 bytes for a decal, and 34 KB of lists for a view with the study's level set or
50 KB with 1,000 decals in view. The loop is in the G-buffer shader and in the forward shader, each
with a variant without it. Each view sorts its own lists on the CPU: 0.1 to 0.24 ms on one thread
in the study. The study's pass times are of a prototype; the engine's passes are not measured.

**To measure in the implementing pull request.**

| What | How | Rule |
|---|---|---|
| Motion and flicker | `vibe-benchmark stability`, a file of walks through the corridor of the study's Appendix A with its level set: camera still, walking, turning, and one walk past the crate under a decal; decals off and on | Report the same four numbers as in 1.4. Proposed, chosen and not measured: no jump listed with decals that is absent without them, and no number more than 1 step of 255 above the run without decals |
| Trail | The fixture of the study's Appendix C with real decals | Criterion 14 of REQ-RND-087 as written |
| Time of the passes | Criterion 6 of REQ-RND-088 in the engine, deferred, and forward with ambient occlusion, level set and 1,000 in view, at 2560 × 1440 on the RTX 2080 SUPER and on the M5 | RTX 2080 SUPER: the proposed 0.2 ms at 1920 × 1080 scales by pixels to 0.36 ms at 2560 × 1440 (proposed). M5: set from this run |
| Time of the frame | Criterion 5 of REQ-RND-088 on the demo's level, same size, both machines | As criterion 5, once its fixture is fixed |
| Bindings | The table of change 2 | Within the defaults of a browser for both surfaces |
| Textures | The two arrays, block-compressed against uncompressed, on the fixtures of criteria 10 and 11 | Criteria 10 and 11 as written |
| CPU | Sorting for the camera and for one capture of a reflection probe | Reported |

### 2.5 Question for the maintainer

**Is candidate B, with the four changes of 2.4, taken to the implementing pull request without a
measured comparison against decal targets drawn before the surfaces?** Advised answer: **yes**.
The study already measured boxes against lists on equal inputs. Decal targets keep the boxes and add
screen targets, a pre-pass with normals and at least one more sampled texture than B (2.3). If the
answer is no, the prototype on `scratch/818-decal-prototype` gets a third mode and the corridor is
measured again before the requirements are accepted.

---

## Sources

Each source was opened for this review. "Read" says how much.

| Source | Read |
|---|---|
| E. Heitz, F. Neyret (2018). [High-Performance By-Example Noise using a Histogram-Preserving Blending Operator](https://www.highperformancegraphics.org/wp-content/uploads/2018/Papers-Session3/HPG2018_ByExampleNoise.pdf). High-Performance Graphics 2018, slides | Slides with notes: text of 1 to 39 and 61 to 91. The paper itself is under [Not read](#not-read) |
| T. Deliot, E. Heitz (2019). [Procedural Stochastic Textures by Tiling and Blending](https://eheitzresearch.wordpress.com/738-2/). GPU Zen 2 | The chapter's preprint: sections 1.1, 1.2 (start), 1.3.4, 1.4.1, 1.5 (start), 1.6, 1.7 and 1.8, Table 1.1 |
| B. Burley (2019). [On Histogram-Preserving Blending for Randomized Texture Tiling](https://jcgt.org/published/0008/04/02/). Journal of Computer Graphics Techniques 8(4) | Abstract, sections 1, 2 (start), 4, 7 and 8, Table 1 |
| M. Mikkelsen (2022). [Practical Real-Time Hex-Tiling](https://jcgt.org/published/0011/03/05/). Journal of Computer Graphics Techniques 11(3) (the file's own header says number 2) | Sections 1 to 5 in full, listings 1 to 3 |
| N. Lutz, B. Sauvage, J.-M. Dischler (2023). [Preserving the Autocovariance of Texture Tilings Using Importance Sampling](https://diglib.eg.org/handle/10.1111/cgf14766). Computer Graphics Forum 42(2), Eurographics 2023 | Abstract, section 1, parts of 5.2, 5.3, 7.1 and 7.2, section 8 |
| Q. Wendling, J. Ravaglia, B. Sauvage (2025). [Deformed Tiling and Blending: Application to the Correction of Distortions Implied by Texture Mapping](https://diglib.eg.org/handle/10.1111/cgf70011). Computer Graphics Forum 44(2), Eurographics 2025 | Abstract and part of section 6 only |
| N. Lutz, G. Gilet (2026). [Real-Time By-Example Texture Synthesis and Filtering Using Local Statistics Exchange](https://www.lirmm.fr/nicolas-lutz/publications/lg26/preprint.pdf). Computer Graphics Forum 45(2), Eurographics 2026, preprint | Abstract, sections 1 and 2.1, parts of 5.3, 5.4 and 6.3 to 6.5, Table 1 |
| B. Wronski (2025). [GPU-Friendly Laplacian Texture Blending](https://arxiv.org/abs/2502.13945). Journal of Computer Graphics Techniques 14(1) | Abstract, related work, the parts on cost, mip levels and the triangle grid, Table 1 |
| M. Fajardo, B. Wronski, M. Salvi, M. Pharr (2023). [Stochastic Texture Filtering](https://arxiv.org/abs/2305.05810). arXiv 2305.05810 | Abstract, introduction, the paragraph and figures on projection along the axes |
| M. Pharr, B. Wronski, M. Salvi, M. Fajardo (2024). [Filtering After Shading with Stochastic Texture Filtering](https://arxiv.org/abs/2407.06107). Proc. ACM on Computer Graphics and Interactive Techniques 7(1) | Abstract, parts of the introduction, the result paragraphs on noise and on projection along the axes |
| S. Etienne (2023). [Large-Scale Terrain Rendering in Call of Duty](https://advances.realtimerendering.com/s2023/Etienne%28ATVI%29-Large%20Scale%20Terrain%20Rendering%20with%20notes%20%28Advances%202023%29.pdf). SIGGRAPH 2023, Advances in Real-Time Rendering | Slides with notes 12, 17, 29 to 36, 40, 42 to 47, 69, 70; all slide text searched for decals and repeats |
| B. Karis, R. Stubbe, G. Wihlidal (2021). (title and address name a product of an engine). SIGGRAPH 2021, Advances in Real-Time Rendering | Slides 8 and 100 to 107; all slide text searched for decals |
| K. Vaidyanathan, M. Salvi, B. Wronski, T. Akenine-Möller, P. Ebelin, A. Lefohn (2023). [Random-Access Neural Compression of Material Textures](https://arxiv.org/abs/2305.17105). ACM Transactions on Graphics (SIGGRAPH 2023) | Section 1, parts of 4.3 and 6.5, the sentence on Table 4, the paragraphs on limits |
| C. Weinreich, L. De Oliveira, A. Houdard, G. Nader (2024). [Real-Time Neural Materials using Block-Compressed Features](https://arxiv.org/abs/2311.16121). Computer Graphics Forum 43(2) | Abstract, the runtime paragraph of section 5, the cost sentence of section 6, sections 7 and 8 |
| L. Belcour, A. Benyoub (2025). [Hardware Accelerated Neural Block Texture Compression with Cooperative Vectors](https://arxiv.org/abs/2506.06040). High-Performance Graphics 2025 | Abstract, list of contributions, section 3.3, the performance paragraph |
| Ubisoft La Forge (2026). [Shipping Neural Texture Compression in Assassin's Creed Mirage](https://www.ubisoft.com/en-us/studio/laforge/news/415slmB3ZGzv8d2LhO9QT/shipping-neural-texture-compression-in-assassins-creed-mirage). Studio report, 23 February 2026 | Full text |
| D. Ye, Y. Tong, W. Zhang, J. Guo (2026). [Compressing the Compression: Byte-Compressible Feature Grids for Neural Texture Compression](https://arxiv.org/abs/2612.12666). arXiv 2612.12666, preprint of 9 December 2026 | Abstract, the caption and discussion of Table 1 |
| T. Zeltner, F. Rousselle, A. Weidlich and others (2024). [Real-Time Neural Appearance Models](https://arxiv.org/abs/2305.02678). ACM Transactions on Graphics 43(3) | Only the paragraphs on the latent texture |
| E. Pajouheshgar, Y. Xu, A. Mordvintsev, E. Niklasson, T. Zhang, S. Süsstrunk (2024). [Mesh Neural Cellular Automata](https://arxiv.org/abs/2311.02820). arXiv 2311.02820 | Abstract and part of the introduction |
| T. Sousa, J. Geffroy (2016). (title and address name an engine). SIGGRAPH 2016, Advances in Real-Time Rendering | Slides 1, 4 and 10 to 14 as pictures; the code on slides 5, 6, 12 and 21 as text. The text of the other slides could not be taken from the file |
| M. Drobot (2017). [Improved Culling for Tiled and Clustered Rendering](https://advances.realtimerendering.com/s2017/2017_Sig_Improved_Culling_final.pdf). SIGGRAPH 2017, Advances in Real-Time Rendering | Text of the slides on containers, depth bins and their costs: 6 to 40 in part, 53, 57, 69, 70 and 78 to 82 |
| S. Lagarde, E. Golubev (2018). (title and address name a product of an engine). SIGGRAPH 2018, Advances in Real-Time Rendering | Slides 49 to 66 as pictures, with the notes of 51, 52, 64 and 65 |
| P. Hammer (2019). [Bindless Deferred Decals in The Surge 2](https://www.slideshare.net/slideshow/bindless-deferred-decals-in-the-surge-2/148105513). Digital Dragons 2019 | The page's transcript of slides 1 to 58; slides that are only pictures were not seen |
| J. Geffroy, A. Gneiting, Y. Wang (2020). [Rendering the Hellscape of Doom Eternal](https://advances.realtimerendering.com/s2020/RenderingDoomEternal.pdf). SIGGRAPH 2020, Advances in Real-Time Rendering | Text of slides 4, 9, 25 to 32 and 37; all slide text searched for decals |
| W. Bahnassi (2021). [Ray Tracing Decals](https://link.springer.com/chapter/10.1007/978-1-4842-7185-8_27). Ray Tracing Gems II, chapter 27 | The chapter in the open copy of the book: abstract, introduction, formulation, the start of 27.3, the parts on several decals for a point, on optimizations and on performance with Table 27-1, the notes and the conclusion |
| J. Hable (2024). [Variable Rate Shading with Visibility Buffer Rendering](https://advances.realtimerendering.com/s2024/content/Hable/Advances_SIGGRAPH_2024_VisibilityVRS-SIGGRAPH_Advances_2024.pptx). SIGGRAPH 2024, Advances in Real-Time Rendering | Slide 145 with its notes; text and notes of all slides searched for decals |
| B. Wronski (2015). [Fixing screen-space deferred decals](https://bartwronski.com/2015/03/12/fixing-screen-space-deferred-decals/). Article | The statement of the problem and the part on decals read in the surface shader |
| C. Barré-Brisebois, S. Hill (2012). [Blending in Detail](https://blog.selfshadow.com/publications/blending-in-detail/). Article | The overview of the methods, the reoriented method, the table of costs, the conclusion |
| W3C (2026). [WebGPU](https://www.w3.org/TR/2026/CRD-webgpu-20261116/). Candidate Recommendation Draft of 16 November 2026 | The table of limits |
| [Advances in Real-Time Rendering in Games](https://advances.realtimerendering.com/), course pages of 2021 to 2026 | The text of the six pages, searched for "decal", "virtual textur" and "neural" |
| Repository: `docs/rendering/record-surface-light.md`, `record-shading.md`, `record-architecture.md`, `feature-matrix.md`; the two studies; REQ-RND-085, 087, 088, 089; issues #765, #818, #1264, #1305, #1353 | As far as cited |

## Not read

| Document | What failed | What was expected from it |
|---|---|---|
| E. Heitz, F. Neyret (2018), the paper of the slides above | The archive answered with a check for robots; the author's link to a copy returned "not found" | The exact conditions of the times, and the optimal-transport step that Burley 2019 describes |
| E. Persson (2011). Volume Decals. GPU Pro 2 | The author's page returned a security check, an archive copy returned a page and no file | The origin of boxes drawn after the surfaces |
| K. Chen (2015). Adaptive Virtual Texture Rendering in Far Cry 4. GDC 2015 | "Access denied" from both addresses of the slides | Decals composed into pages of a virtual texture near the camera |
| J. McLaren (2022). Adventures with Deferred Texturing in Horizon Forbidden West. GDC 2022 | The page and its abstract opened; the slides were not downloaded. The abstract does not mention decals | How decals meet a visibility buffer for foliage |
| L. Belcour (2026). Neural Texture Compression using Hypernetworks. Eurographics Symposium on Rendering 2026 | Only the abstract was read; nothing is cited from it | One network that compresses any material without training for each |
| C. Fournier, B. Sauvage (2024), named by Wronski 2025 | Not looked for | A blend that stays consistent across mip levels |
| N. Lutz, B. Sauvage, J.-M. Dischler (2021), on periodic patterns, named by Lutz and Gilet 2026 | Not looked for | The triangle grid for textures with a regular pattern, such as bricks |
| K. Hillesland, J. Yang (2016). Texel Shading | The address tried returned no file | Shading stored in texture space |

## What it does not answer

- Shading that is stored in texture space, as a direction for 2027 to 2030: no source on it was
  read. The statements on virtual textures rest on one talk about terrain.
- Whether decal targets would cost less than lists in this renderer: not measured (2.5).
- Which two sampled textures the forward pass can give up (2.4, change 2).
- The M5: nothing here was measured on it. This review ran no code and no GPU.
- Counts of decals in levels of 2022 to 2026: the only counts found are of 2016 and 2020.
- Other engines on the same scene and machine (ADR-0007, decision 2): kept outside this repository.
