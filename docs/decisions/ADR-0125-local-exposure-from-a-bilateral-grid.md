# ADR-0125: Regions far brighter than middle grey get an exposure of their own, from a bilateral grid of the picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#991) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-075. Issue #967, also seen in #894 and #963; issue #999 (see the addition below) |

## Context

Checked on `develop` at 410cb241:

- **Exposure.** The light of the scene is multiplied by the exposure of the active camera where it is made, `1 / (1.2 · 2^EV100)` (REQ-RND-047), so the HDR picture holds light after the exposure. `output.exposure` and, with `Exposure::Adapting`, the factor that the histogram chooses (REQ-RND-023) multiply it again in the tone mapping. One factor holds for the whole picture. The editor's Viewport and the game use the same camera exposure and the project's render settings; the demo has `"exposure": "Fixed"` and the Room's camera EV100 7.2.
- **Tone curve.** The demo uses `ACES`, the fit of Narkowicz (2016), per channel and clamped: it reaches 1.0 at 7.24, 5.3 stops above middle grey, and is already at 0.95 (sRGB 250) at 3. `AgX` reaches white 6.5 stops above middle grey.
- **Bloom** is added before the exposure, with a threshold of 1.0 after it (#969 treats it).

**Measured.** The demo at 2560 × 1440, built from 410cb241, with the tone mapping shader of a copy of the sources (REQ-RND-074) writing the log of the light before the curve into the picture:

| Room, from (0.5, 1.6, 2.0) toward the window | Light after the exposure (median, 10th to 90th percentile) | On the screen |
|---|---|---|
| The house seen through the lower right pane | 2.55 (2.23 to 2.91), 3.8 stops above middle grey | 245 to 250, 6 levels, spread 1.1 |
| The upper panes | 3.31 | 250 |
| The wall beside the window | 0.04 | 50 to 60 |
| The whole picture | 0.04 | |

Nothing is clipped before the tone mapping: no channel reaches 7.24. The window is white because 3.8 stops above middle grey lie on the shoulder of the curve, where half a stop of the house is 3 levels. The house itself is a plain wall in the shade 12 m away: 0.4 stops from its 10th to its 90th percentile.

In the demo's Courtyard from the player's start, exposed at EV100 13, the brightest regions are the sunlit front of the house, 0.41 (1.2 stops above middle grey), and the sky, 0.30. A scene exposed for its subject has nothing far above middle grey; a room exposed for its lamps has its windows 4 stops above it.

**The white area and the glare of #963.** The editor's camera of that picture is at (0, 2.8, 0), 0.7 m below and 0.6 m in front of the Room's ceiling lamp (0, 3.5, 0.6). Switching one thing off at a time in the editor (the same view, from a launcher that sets the camera): without screen reflections, and without bloom, both stay; with the lamp disabled both are gone. The white area is the lamp's shade, 2,500 cd/m², 14 after the exposure, 6.3 stops above middle grey, filling the upper left of the view; the jagged glare is the brass arms of the chandelier, 0.3 m from the lamp's light of 900 cd. It is the same problem as the window: one exposure, and a region far above it.

## Research

- **Durand and Dorsey 2002**, "Fast Bilateral Filtering for the Display of High-Dynamic-Range Images", SIGGRAPH. The log of the luminance is split into a base, the result of an edge-preserving (bilateral) filter, and the detail, the rest. Only the contrast of the base is reduced; the detail keeps its contrast. The filter's range is wide enough in brightness that texture is detail, and narrow enough that a window and the wall beside it stay apart, so no halo forms at the edge.
- **Chen, Paris and Durand 2007**, "Real-time Edge-Aware Image Processing with the Bilateral Grid", SIGGRAPH. A grid of cells of the picture with bins of brightness. Each pixel adds its value and a weight to the bin of its brightness; the grid is blurred; a pixel reads the grid at its place and its own brightness, with a trilinear filter, and divides the value by the weight. Local tone mapping in real time is one of its examples.
- **Patry 2021**, SIGGRAPH course Advances in Real-Time Rendering in Games, the local tone mapping of a shipped game. A grid of 64 × 32 cells with 64 bins of log luminance; each sample adds to its two nearest bins; a Gaussian blur, wide across the picture and short in brightness. The bilateral result is mixed 40 / 60 with a very wide Gaussian blur of the brightness, against ringing on smooth gradients and specular highlights. Output: `c · (B − M) + d · (I − B) + M`, with `B` the base, `M` middle grey, `c` the contrast of the base (75 % above middle grey, 100 % below in their examples) and `d` the detail. About 0.25 ms at 1080p on a console of 2013.
- **Mertens, Kautz and Van Reeth 2007**, "Exposure Fusion", Pacific Graphics; in real time, Wronski (2022, "Exposure Fusion – local tonemapping for real-time rendering"). The picture is tone mapped at several exposures and mixed with weights for how well exposed each pixel is, in a Laplacian pyramid. Good results, but a pyramid of several exposures costs more passes, and the weights work on the tone mapped picture, after the point where bloom and the exposure meet.
- **Tone curves with a long shoulder** (Hable 2010; AgX by Sobotka): they keep more of the light above white than the fit of Narkowicz, but any one curve has one shoulder: AgX reaches white 6.5 stops above middle grey and is at 0.9 near 4 stops, so the window would still be almost white, and the curve changes every picture.
- **Automatic exposure from a histogram with centre weighting and a cap on the highlights** (Lagarde and de Rousiers 2014, the engine's REQ-RND-023): it moves the one exposure of the picture. Looking at the window would darken the whole room, which is what the camera of the Room was set to avoid.

## Options considered

1. **Another tone curve** (AgX as the default, or a curve with a longer shoulder): changes every picture of every project and still leaves the window near white. Rejected.
2. **Automatic exposure that weighs the window**: one exposure for the whole picture; the room goes dark. Rejected for this problem; projects can choose `Adapting` as before.
3. **Exposure fusion**: works, but needs several tone mapped versions and a pyramid, more passes than the grid, and the mix happens after the tone curve, so bloom and the curve are applied several times. Rejected for now.
4. **A bilateral grid and a compression of the base** (chosen), as Chen, Paris and Durand show and a shipped game uses, with one difference from Patry: only the base above a start is compressed, so that a picture without light far above middle grey stays as it is.

## Decision

A slot `local_exposure`, `LocalExposure::BilateralGrid(LocalExposureSettings)` or `None`:

- **The grid** (`LocalExposurePass`, `local_exposure.wgsl`): 64 × 32 cells across the picture, 64 bins over 28 stops of light (as the histogram of the exposure). One group of threads for each cell counts every second pixel in both directions: the log of its luminance goes to the two nearest bins, by how close it is to each, as a sum of stops and a sum of weights in fixed point in the group's memory. A blur of the grid, one axis after the other, 1 cell across and 2.5 bins (1.1 stops) in brightness, into a 3D texture: wider in brightness than Patry's, because with half a stop between two textures of a wall in a picture of 480 pixels, a narrower blur took the texture into the base and compressed it. A second blur, of the brightness of whole cells with a Gaussian of 1.5 cells, into a 2D texture. The pass reads the picture at full size after temporal anti-aliasing, as the exposure does, and costs nothing when the slot is `None`.
- **The tone mapping** draws with a second pipeline, entry point `fs_local`, when the slot is chosen: the same shader with a second bind group. It reads the grid at its place and its own brightness, divides, mixes 15 % of the wide blur in (so that a small lamp, which has a bin of its own, keeps more of its brightness than a large window), and compresses what lies above the start: `x` stops above `highlights_from` become `highlight_contrast · x`, with a soft knee one stop wide. *Changed by the addition of issue #999 below: inside a large bright region the base keeps `region_contrast` of each stop below the level of the region, and glow is compressed by its own brightness.* The pixel is multiplied by `2^(compressed − x)`, after bloom and the exposure and before the curve. The detail inside a region keeps its contrast. Middle grey is 0.18 after all of the exposure, the camera's, the adapting one and `output.exposure`.
- **Defaults**: `highlights_from` 1 stop, `highlight_contrast` 0.2. Regions less than half a stop above middle grey stay as they are, and the start is above the brightest sunlit walls of a scene exposed for them (the Courtyard's, 1.2 stops above middle grey, lose a tenth of a stop). The Room's window, 3.8 stops above middle grey, is shown about 1.5 stops above it; the shade of a lamp, 6.3 stops above, at 2.
- **Where it is on**: `RenderConfig::default()` has `None`, so that the pictures of every program that sets no slot stay the same to the byte. The render settings of a project have `"local_exposure"`, false when the file does not name it; a new project has it, the demo has it, and the editor's Project Settings show it under Post-processing.

## Consequences

- The Room's window shows the house in its colour and its plaster below the shoulder of the curve; the lamp's shade in the editor's view of #963 shows its warm colour. Pictures in REQ-RND-075 and the pull request.
- A region far brighter than middle grey is darker than before, by up to about 80 % of what lies above the start. A small highlight loses less: a lamp of 50 after the exposure stays white.
- **Halos.** The base mixes 15 % of a blur 1.5 cells wide, so a large bright region is a little brighter along its edges than in its middle. Not seen in the pictures of the Room.
- The demo's Courtyard changes by 0.8 levels on average from the player's start (14 % of the pixels by more than 2 levels, the sky and the sunlit walls, at most 39 at a highlight).
- Programs that set no local exposure draw the same pictures as before, to the byte (`scripts/same_pictures.sh`), and the benchmark's counts do not change.
- Cost, measured on an Apple M5 at 2560 × 1440, whole frames by the clock, with two renderers of the same view drawing frame by frame in turn, one with local exposure and one without; the median of 600 frames each, ten rounds. A floor with ten boxes under the sun and the sky, with the settings of the reference scene (shadows, probes, screen reflections and ambient occlusion, temporal smoothing, bloom): 9.6 ms without, 0.20 to 0.46 ms more with it, 0.34 ms as the median of the rounds (one round, disturbed by another program on the machine, is left out). The grid is blurred one axis after the other, which reads 19 bins for each bin instead of 225.

## Addition (issue #999): a bright region keeps the contrast inside it, and its glow is compressed with it

Status: proposed with the pull request of issue #999; merging it is the maintainer's acceptance.

### Context

Checked on `develop` at a6021090. Pull request #998 (issue #992) puts a street of three houses in the late afternoon sun outside the Room's window. Seen through the window with the decision above, the street is pale and milky: sun and shade, dark glass and plaster come out close to each other, and a bright fringe glows along the window's frame and mullion.

**Measured** in the demo at 2560 × 1440, with #998's Room, the tone mapping shader of a copy of the sources (REQ-RND-074) writing into the picture the log of the light before bloom, after bloom, and after local exposure (stops above middle grey, after the exposure), and the picture as shown (luma, levels of 255). From (0.5, 1.6, 2.0) toward (5.5, 1.7, −1.0), the window seen from the middle of the Room:

| | Light before the curve | After local exposure | On the screen |
|---|---|---|---|
| Sunlit plaster | 6.4 | 2.5 | 230 |
| Shaded plaster | 4.3 | 2.0 | 221 |
| Dark glass in the shaded facade | 1.6 | 0.8 | 181 |
| The mullion, 10 pixels wide | −4.3, with bloom +2.2 | 1.0 | 184 |
| The Room's wall beside the window | −2.5, with bloom −0.3 | −0.3 | 128 (41 away from the window) |

From 1 m inside the window, (4.4, 1.65, −0.6) toward (17, 4.5, −3.5): sun 6.6 and shade 4.4 (2.2 stops apart) became 2.2 and 1.8 after local exposure, 225 and 217 on the screen; plaster and glass, 2.8 stops apart, 226 and 200. The mullion, 50 pixels wide, has −4.2; with bloom −0.6, 111 on the screen, and 12 without bloom.

**The flatness.** Each of sun, shade and glass is a region of its own in the grid: they are more than 1.1 stops apart, the width of the blur in brightness, and so they get bases of their own, which the decision above compresses to a fifth of each stop above the start. 2.2 stops of sun and shade became 0.4, and the curve's shoulder, 2.2 stops above middle grey, took half of what was left: 8 or 9 levels. A wider blur in brightness would make sun and shade one base and the difference detail; it makes halos at every shadow's edge instead (below).

**The fringe.** Switching one thing off at a time in the near view: without bloom the mullion is 12; with bloom 111, with local exposure or without it. The fringe is bloom: a fifth of each pixel's light is spread around it (ADR-0126), taken from the picture before local exposure. Over the window local exposure then darkens the street by about 4 stops, but the glow over the dark mullion has a low base and stays. Without local exposure the glow is 7 stops below the window; with it, 3 stops. In the far view the glow on the mullion (+2.2 against −4.3) is brighter than the dark glass beside it.

### Research

- **Durand and Dorsey 2002** and **Patry 2021** (above): only the base is compressed and the detail keeps its contrast; Patry's base keeps 75 % of each stop above middle grey in their examples. Shipped local tone mapping keeps 50 to 80 % of the contrast of the base, and relies on the automatic exposure to bring the scene near middle grey; a fixed exposure for the lamps leaves the street 6.5 stops above it, where 50 % still puts it on the shoulder.
- **Chen, Paris and Durand 2007** (above): slicing the grid at the pixel's own brightness keeps the base from crossing edges, so it has no halos, but it also keeps every part of a region that differs by more than the width of the blur in brightness apart.
- **Ward Larson, Rushmeier and Piatko 1997**, "A Visibility Matching Tone Reproduction Operator for High Dynamic Range Scenes", IEEE TVCG: a tone curve from the histogram that compresses the ranges of brightness that few pixels have and keeps the contrast of those that many have. The gap between the room and the street is compressed, the street keeps its contrast. A global curve cannot tell a lit wall of the room from the street's glass of the same brightness, so here it is applied per region.
- **Aydin, Stefanoski, Croci, Gross and Smolic 2014**, "Temporally Coherent Local Tone Mapping of HDR Video", SIGGRAPH Asia: halos come from a base that is smoothed across an edge; an edge-aware base keeps them out, and the detail is kept as it is.
- **Paris, Hasinoff and Kautz 2011**, "Local Laplacian Filters", SIGGRAPH; **Mertens, Kautz and Van Reeth 2007** (above): keep local contrast without halos with a pyramid of the picture, at the cost of several passes over the full picture.

### Options considered

1. **Other parameters only.** With `highlight_contrast` 0.5, the shipped range, the street 6.5 stops above middle grey is shown 3.7 stops above it, white again (the problem of #967). A lower start compresses the gap between the room and the street, and the street, by the same ratio: one slope cannot do both. Rejected.
2. **A wider blur in brightness**, so that sun, shade and glass share one base. Tried as a second, coarse grid (2.5 stops in brightness, 4 or 16 cells across) whose base is compressed and the difference to the fine base kept at 0.7: sun and shade were 0.55 stops apart after local exposure instead of 0.4, and with 16 cells the shade came out brighter than the sun. A base read at the pixel's own brightness from a wide range is pulled toward the darker regions below it, the darker the pixel, the more. Rejected.
3. **The level of the region, from a hard maximum of the cells around it.** Gave the contrast, but darkened the window's lit reveal near the street in blotches that followed the cells of the grid. A level read through the grid at the pixel's brightness kept sun and shade apart as two regions again (14 levels), and a gate by the part of each cell's pixels near the level made the blotches narrower but sharper. Rejected.
4. **The level of the region as a soft maximum, and a tone curve per region** (chosen, below).
5. **Bloom of the picture after local exposure**, the glow of the light as it is shown: a full-size picture of the light after local exposure before bloom, about 30 MB more at 2560 × 1440 and one more pass, and the bloom pass would wait for the grid. Rejected for now.
6. **Glow compressed by its own brightness** (chosen): glow never keeps more of the light than the light that makes it.

### Decision

- **The level of a cell** (`gather`): the brightness that the brightest fifth of its pixels reach, from the bins of the cell. All threads of the group sum the bins from the brightest down at once (a scan in 6 steps), which also gives the sums of the cell that one thread added up before.
- **The level of the region around each cell** (`wide`, the third channel of the wide blur): a soft maximum of the levels of the cells around it, `0.5 · log2(Σ g · 2^(level / 0.5) / Σ g)` with a Gaussian `g` of 1.5 cells over 5. It follows the brightest large region nearby, the street inside a window, and changes smoothly across the picture: on the wall around a window it falls off over a few cells. A small highlight, a fraction of a cell, does not raise it.
- **The tone curve of the base** (`mapped` in `tonemapping.wgsl`), in stops above the start: the curve above, `compressed(x)`, and inside a region whose level `L` is above the start, the lower of it and a line from `compressed(L)` down with the slope `region_contrast` for 3 stops below `L` and `highlight_contrast` further down, until it meets the light as it is. The region as a whole is compressed as before; the base below its level keeps four fifths of each stop. The curve rises with the base, so no part of the picture changes places with another, and nothing below the start changes. Detail keeps all of its contrast as before.
- **`LocalExposureSettings::region_contrast`**, 0.8 by default, the upper end of the shipped range: in the window, sun and shade 2.1 stops apart are 0.9 stops apart after local exposure instead of 0.5. The 3 stops are a constant of the shader: the sun, shade and glass of a street. The uniform of the tone mapping keeps its size: the field takes its padding.
- **Glow** is compressed as light of its brightness: the strong glow right next to a window's edge, nearly as bright as the window, is darkened nearly as much as the window, and the weak glow further away hardly. The picture and the glow are compressed separately and then mixed, as before.

### Consequences

Measured as above, before and after this addition (pictures listed in the pull request of #999):

| From the middle of the Room toward the window | Before | After |
|---|---|---|
| Sunlit and shaded plaster | 230 and 221, 9 levels apart | 227 and 201, 26 apart |
| Shaded plaster and dark glass | 217 and 181, 37 apart | 199 and 132, 67 apart |
| The mullion | 184 | 113 |
| The Room's wall beside the window | 128 | 98 (41 away from the window, unchanged) |
| White pixels of the street | none | none |

| From 1 m inside the window | Before | After |
|---|---|---|
| Sunlit and shaded plaster | 225 and 217, 8 apart | 223 and 199, 25 apart |
| Plaster and glass | 226 and 200, 26 apart | 225 and 167, 58 apart |
| The mullion | 111 | 89 (12 without bloom) |
| Beside the mullion | 187 | 129 |

- The street keeps a sunlit and a shaded side and dark glass; the sunlit plaster stays bright, near the shoulder of the curve, and nothing of it is white.
- **Glow** around a bright light is weaker where it is strongest: next to the shade of the Room's ceiling lamp 114 instead of 166 within 20 pixels of it, the same further away. The lamp looks sharper and its brass arms show; the wide glow stays.
- **Halos.** The contrast kept inside a region is paid for below it: a surface of the room near a bright region, brighter than the point where the line meets the light as it is (about 1 stop below middle grey for the Room's street), is darker than before, by up to `(region_contrast − highlight_contrast) · 3` = 1.8 stops, falling off smoothly with the level of the region. From 1 m inside the window, the window's reveal, lit by the street, is 148 next to the street instead of 200, and as before 200 pixels away (with a Gaussian of 2 cells for the level, 147 and 280 pixels, and the top of the reveal 157 to 181 instead of 190 to 200; with 1.5 cells 178 to 191, which is why 1.5 was chosen; with 1.25 cells sun and shade lost 2 more levels). It reads as a soft shading of the reveal toward the opening. The Room's walls, 2.5 stops below middle grey, do not change. Sun and shade far apart in the picture (more than about 3 cells, a twentieth of its width) are two regions, each compressed by itself, as before.
- The demo's Courtyard changes by 0.17 levels on average (0.28 % of the pixels by more than 2 levels, at most 24 levels); two runs of the same build differ by 0.13 (0.19 %). The Room toward its lamps changes by 0.89 levels on average, less than the 2.2 between two runs, except next to the lamp.
- Programs that set no local exposure draw the same pictures as before, to the byte, and the counts of the benchmark do not change (no slot of theirs changed).
- **Cost**, measured as above (whole frames by the clock, two renderers of the same view in turn, one with local exposure and one without, the median of 300 frames each, 12 rounds), but in the demo's Room with the street, toward the window, at 2560 × 1440 (about 25 ms a frame): local exposure costs 0.37 and 0.39 ms in two runs with this addition, and 0.29 to 0.40 ms in six runs as it was (0.33 as their median); the difference is within what runs of the same build differ by. The level of a cell is found by all 64 threads of its group at once: found by one thread, as the sums of the cell were before, it cost 0.15 ms more. The soft maximum reads 121 cells for each of the 2048 cells, and the tone mapping two more logarithms and powers for each pixel.
