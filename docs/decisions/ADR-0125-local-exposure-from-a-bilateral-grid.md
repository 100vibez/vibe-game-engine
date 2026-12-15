# ADR-0125: Regions far brighter than middle grey get an exposure of their own, from a bilateral grid of the picture

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-075. Issue #967, also seen in #894 and #963 |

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
- **The tone mapping** draws with a second pipeline, entry point `fs_local`, when the slot is chosen: the same shader with a second bind group. It reads the grid at its place and its own brightness, divides, mixes 15 % of the wide blur in (so that a small lamp, which has a bin of its own, keeps more of its brightness than a large window), and compresses what lies above the start: `x` stops above `highlights_from` become `highlight_contrast · x`, with a soft knee one stop wide. The pixel is multiplied by `2^(compressed − x)`, after bloom and the exposure and before the curve. The detail inside a region keeps its contrast. Middle grey is 0.18 after all of the exposure, the camera's, the adapting one and `output.exposure`.
- **Defaults**: `highlights_from` 1 stop, `highlight_contrast` 0.2. Regions less than half a stop above middle grey stay as they are, and the start is above the brightest sunlit walls of a scene exposed for them (the Courtyard's, 1.2 stops above middle grey, lose a tenth of a stop). The Room's window, 3.8 stops above middle grey, is shown about 1.5 stops above it; the shade of a lamp, 6.3 stops above, at 2.
- **Where it is on**: `RenderConfig::default()` has `None`, so that the pictures of every program that sets no slot stay the same to the byte. The render settings of a project have `"local_exposure"`, false when the file does not name it; a new project has it, the demo has it, and the editor's Project Settings show it under Post-processing.

## Consequences

- The Room's window shows the house in its colour and its plaster below the shoulder of the curve; the lamp's shade in the editor's view of #963 shows its warm colour. Pictures in REQ-RND-075 and the pull request.
- A region far brighter than middle grey is darker than before, by up to about 80 % of what lies above the start. A small highlight loses less: a lamp of 50 after the exposure stays white.
- **Halos.** The base mixes 15 % of a blur 1.5 cells wide, so a large bright region is a little brighter along its edges than in its middle. Not seen in the pictures of the Room.
- The demo's Courtyard changes by 0.8 levels on average from the player's start (14 % of the pixels by more than 2 levels, the sky and the sunlit walls, at most 39 at a highlight).
- Programs that set no local exposure draw the same pictures as before, to the byte (`scripts/same_pictures.sh`), and the benchmark's counts do not change.
- Cost, measured on an Apple M5 at 2560 × 1440, whole frames by the clock, with two renderers of the same view drawing frame by frame in turn, one with local exposure and one without; the median of 600 frames each, ten rounds. A floor with ten boxes under the sun and the sky, with the settings of the reference scene (shadows, probes, screen reflections and ambient occlusion, temporal smoothing, bloom): 9.6 ms without, 0.20 to 0.46 ms more with it, 0.34 ms as the median of the rounds (one round, disturbed by another program on the machine, is left out). The grid is blurred one axis after the other, which reads 19 bins for each bin instead of 225.
