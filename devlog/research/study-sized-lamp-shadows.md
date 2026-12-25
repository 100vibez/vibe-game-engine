# Sized-lamp ray shadows: first-user study

22 December 2026, issue #1260, PR2. This work concerns one small moving lamp. The foundation and the device choice are in ADR-0170.

## Denoising sources and comparison

- Mehta et al., [Axis-aligned filtering for interactive sampled soft shadows](https://cseweb.ucsd.edu/~viscomp/classes/cse274/fa22/papers/a163-mehta.pdf) (2012). A useful filter footprint depends on receiver, blocker and source geometry. A constant wide blur loses shadow boundaries, while a narrow blur leaves noise in broad penumbras.
- Wolfe et al., [Spatiotemporal Blue Noise Masks](https://research.nvidia.com/publication/2022-07_spatiotemporal-blue-noise-masks) (EGSR 2022). Spatial blue noise across the screen and well-distributed temporal samples retain high-frequency error, which is easier for a spatial filter to remove and allows temporal accumulation to converge.
- [FidelityFX Denoiser 1.3, shadow denoiser](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/denoiser/). Its single-light, one-ray/pixel path uses motion-vector reprojection, depth disocclusion, neighborhood history clamping and variance-guided spatial filtering. It increases spatial filtering when the history is short. This motivates a current-frame comparison and a shared spatial filter with validated temporal history.
- [NRD SIGMA](https://github.com/NVIDIA-RTX/NRD/blob/master/README.md) and its [release notes](https://github.com/NVIDIA-RTX/NRD/releases). The current implementation specializes its spatial filtering and temporal stabilization for shadow penumbras, including local lights. The published SIGMA time is 0.40 ms on an RTX 4080 at 1440p; it cannot establish a budget on our older GPU or M5. Its sampling guidance also favors short animated low-discrepancy blue-noise sequences for shadows.
- [RTXDI confidence notes](https://github.com/NVIDIA-RTX/RTXDI/blob/main/Doc/Confidence.md). Surface reprojection alone fails when light visibility changes at an unchanged surface; reset history when lighting changes. A moving source must yield current-frame visibility.
- [Occlusion-Point Reuse for Ray-Traced Ambient Occlusion and Shadow](https://arxiv.org/abs/2607.23122) (2026 preprint). Reusing first-hit blocker points is a further method for sparse area-light occlusion. Its biased local reuse assumes consistent occluders. The first comparison uses spatial and validated temporal filtering, avoiding a new ray-reuse estimator until the measured result requires one.

Compare A, a depth/normal and penumbra-guided current-frame spatial filter, to B, the same filter plus motion-vector-reprojected history rejected by depth, normal, source movement or radius change. Both use the same spatiotemporal blue-noise emitter samples, one ray for a covered receiver, and time budget. Where a lamp moves, B uses A for the current frame. The test scene has a 3–6 cm source radius, lamp distance of 1–3 m from large occluders, receivers 1–30 m away, still lamp, slightly swaying carried lamp, turning occluders and camera motion. Compare with a many-sample reference, reporting penumbra/edge error, flicker, disocclusion and moving shadows. Start at full resolution, report 1920×1080 and 2560×1440. The fallback shows the ordinary shadow maps on devices without working ray queries.

## Investigating the RTX tail

The prior study (#184, `devlog/measurements/2026-12-rtx-2080-super-rays/README.md`) reported a 1.00 ms median shadow pass but 12.2 ms p95. The original `rtprobe` source at `24d9aae` uses wgpu 30.0.2, builds both acceleration-structure levels before measuring, and performs a separate query resolve and CPU readback for each of 60 iterations. A CPU brute-force search of 1,500 rays occurs between the primary and shadow passes. The exact study arguments were `rtprobe <Sponza.gltf> -7.84 1.8 -0.75`, with the 3,747,018 triangles expanded to positions of the base Sponza scene in 115 meshes. The original executable was built and run unchanged on Omarchy, RTX 2080 Super, NVIDIA 615.78.08, Vulkan. A scratch copy recorded chronological GPU timestamps and host submission/readback times and added a 330-pass warm serial control, a 330-frame paced 60 Hz case with unique timestamp resolve slots and one deferred readback, and a memory-only shader with the same receiver and result accesses. No acceleration structure is rebuilt within these passes. A fourth instrumented run inserted eight seconds of idle time before the original shadow pass. NVIDIA clock, utilization, P-state, power and temperature were logged with nearest host timestamps (median telemetry interval approximately 18 ms), as were GPU processes and CPU load. Sampling resolution prevents attributing every individual pass to an exact clock transition. No power or clock setting was changed. The desktop remained active, and the coordinator held the other sessions. Load averages (1, 5, 15 minutes) were 0.77/1.44/2.25 before the first block, 2.47/1.98/2.37 after the CPU oracle runs and 2.93/2.17/2.42 after the idle control. The desktop indexer gained one CPU second in the first block.

All durations are GPU timestamp ms, shown as median/p95. The warm and paced cases leave out the first 30 of 330 samples, using the study's percentile index. The unmodified original runs were 3.18/3.20, 3.17/3.19 and 1.65/3.20.

| Instrumented run | Original 60, following CPU oracle | Warm serial, 300 | Paced 60 Hz, 300 | Paced memory-only, 300 |
|---|---:|---:|---:|---:|
| 1 | 3.154/3.173 | 0.844/0.846 | 1.078/1.516 | 2.548/2.558 |
| 2 | 3.163/3.197 | 0.850/0.853 | 1.128/1.520 | 0.337/0.342 |
| 3 | 3.197/3.224 | 0.850/0.853 | 1.288/1.517 | 0.341/2.554 |
| Deliberate idle | 3.341/3.380 | 0.851/0.854 | 1.223/1.342 | 0.337/0.343 |

The original cold passes after the CPU search rose to about 3.2 ms at low GPU clock (945 MHz P5); following the deliberate idle they were about 3.35 ms at 705 MHz P5. The same geometry and rays ran at about 0.85 ms with the card at 1980–1995 MHz P0. The slow paced samples coincided with 1125–1275 MHz P3. A simple memory-only compute pass also slowed markedly in two of the paced runs. These observations associate the slow measurements with the GPU clock and power state, including work without ray traversal. The historic 12.2 ms tail was **not reproduced and remains unexplained**. The acceleration structures were unchanged across all of these samples. Use the continuous 60 Hz method for future shadow timings with the clock recorded beside each sample.

The proposed limits for total visibility, filter and resolve at 1920×1080 are median/p95 2.0/3.0 ms on RTX 2080 Super and 3.25/4.5 ms on M5. The proposed structure-update limits in REQ-RND-027 are separate. Report the measured 1440p cost as well. The maintainer accepts the limits by merging the corresponding work. No implementation is judged until the two denoisers are compared on the moving-light fixture.


## Raster scene and filter comparison

The raster and ray geometry are published together. A rigid mover's instance list is updated in the encoder that uses it. The exact ray shadow feature is optional and requires a checked native ray-query device. Ordinary maps remain available, including on devices with only compute or no ray selection. One chosen deferred lamp uses its position and radius from every frame. Rays do not have the 5 cm near plane of the ordinary local shadow maps.

The first comparison used spatial filter A and temporal filter B. B reset all history on lamp or geometry motion, which left the carried-light case with A's noise. C reprojects the previous shadow using the actual hit's barycentric position in the moving blocker, the current emitter's displacement and the receiver motion vectors. It retains only depth- and normal-compatible history and clamps the prior visibility to the current local mean and deviation. Fractional history positions use four depth- and normal-checked taps. History is shorter for faster shadow motion and local disagreement, and the emitter opening or a large jump starts fresh. Every case uses the same first spatiotemporal blue-noise sample. C2 and C4 evaluate two or four samples in potentially moving penumbrae, identified by preceding fractional visibility or a disagreement between the first current sample and the preceding visibility. The extra samples use successive phases of the same noise tile. Fully lit and fully shadowed pixels that agree keep one ray. The original 32 × 32 × 16 periodic mask has two independently ranked 8-bit channels generated by void-and-cluster energy within each screen slice and each pixel's time column. The generator and bytes are in the renderer's source tree and use no external texture or dependency.

The tests render the actual deferred graph and use an independent 256-sample analytic reference on a receiver plane with a rectangular blocker, with a 2 m source-to-blocker separation and receivers another 1, 10 or 30 m away. At 384 × 216, a source of radius 3–6 cm is still, sways, or moves at 1.5 m/s, and a blocker turns. Camera motion tests reprojection. Each of the 24 moving frames has its own reference. The second fixture uses a real 49-star perforated mesh with five hole diameters (0.75, 1.0, 1.4, 1.9 and 2.6 mm) at 8 cm from a closed source of radius 0.25 mm. The orthographic pictures at 768² show its projected apertures at 3 and 8 m. The source and lid travel together at 1.5 m/s and the source opens to radius 5 cm. The aperture comparison measures the inner grid and excludes the outer edge of the finite test panel from the moving reference. The smallest tracked star has its peak and integrated visibility compared with that frame's reference. The actual engine's lit pictures and the visibility pictures are saved by the ignored quality test.

The bias control tests front-facing and 70-degree grazing receivers at 10, 20 and 30 m, at the world origin and translated 200 m. Two depth ULPs failed at 30 m grazing. Eight ULPs alone failed at 10 m grazing translated 200 m. Adding a depth error bound from the world-to-clip translation cancellation, along with world-coordinate roundoff, passed all twelve cases. The floor-under-holder test uses the closed ember radius and blockers at 1, 10 and 30 mm from the source. These distances are inside the ordinary map near plane. The receiver origin bias stays small on nearby surfaces.

### Image comparison on the RTX

RTX 2080 Super, Vulkan, NVIDIA 615.78.08. Each row uses frames 1–23 after eight initial frames and the frame-zero control. RMSE is over the current reference penumbra (visibility 0.05–0.95). Residual flicker is the mean absolute change in the error between consecutive frames over the union of their reference penumbras. It therefore excludes the actual change of the shadow in the reference. Edge lag is the signed error in the position of the 50% visibility contour divided by its same-frame reference speed, in frames. The lag summary uses reference edges that move at least half a pixel per frame. A positive lag follows behind the reference edge. The p95 is reported as well as the mean, including the frames where a turn changes its shadow rapidly.

| Motion | Filter | Penumbra RMSE | Mean flicker | p95 flicker | Median lag (frames) | p95 absolute lag (frames) |
|---|---|---:|---:|---:|---:|---:|
| Sway | A | .1345 | .1538 | .1776 | .098 | 1.521 |
| Sway | B | .1345 | .1517 | .1776 | .098 | 1.521 |
| Sway | C | .0504 | .0179 | .0234 | .072 | 1.036 |
| Sway | C2 | .0367 | .0143 | .0213 | -.013 | .278 |
| Sway | C4 | .0298 | .0119 | .0194 | .016 | .244 |
| Turn | A | .1394 | .1461 | .1587 | .009 | .545 |
| Turn | B | .1394 | .1444 | .1587 | .009 | .545 |
| Turn | C | .0508 | .0323 | .0475 | .007 | .777 |
| Turn | C2 | .0433 | .0280 | .0533 | -.003 | .207 |
| Turn | C4 | .0436 | .0276 | .0644 | -.022 | .148 |
| Walk | A | .1288 | .1336 | .1364 | -.097 | .156 |
| Walk | B | .1288 | .1320 | .1364 | -.097 | .156 |
| Walk | C | .0391 | .0303 | .0381 | -.078 | .106 |
| Walk | C2 | .0227 | .0209 | .0346 | -.020 | .065 |
| Walk | C4 | .0144 | .0145 | .0299 | -.015 | .061 |
| Camera pan | A | .1292 | .1464 | .1513 | -.469 | .968 |
| Camera pan | B | .0671 | .0513 | .0533 | -.743 | .915 |
| Camera pan | C | .0436 | .0176 | .0270 | -.387 | .482 |

Sway has 20 lag samples, turn 22, walk and camera pan 23. Stationary comparisons (RMSE / residual flicker) for A, B and C respectively are .1702/.2063, .0467/.0296, .0386/.0160 at 1 m, .1281/.1471, .0512/.0210, .0448/.0058 at 10 m, and .1272/.1473, .0512/.0208, .0461/.0056 at 30 m. C2 and C4 use the same one sample as C while still. C4 reduces lag and mean flicker in large moving shadows, although the turning sequence still has brief residuals above .05.

The moving-lid rows give the same-frame penumbra error and the smallest tracked star's minimum integrated visibility relative to its reference over the 23 measured frames. The integrated visibility standard deviation is that of the per-frame ratio to reference.

| Receiver | Filter | RMSE | Mean flicker | p95 flicker | Min. star peak ratio | Min. star integral ratio | Integral ratio SD |
|---|---|---:|---:|---:|---:|---:|---:|
| 3 m | A | .1401 | .1212 | .1227 | .768 | .788 | .151 |
| 3 m | B | .1401 | .1196 | .1227 | .768 | .788 | .151 |
| 3 m | C | .0773 | .0673 | .0695 | .679 | .824 | .086 |
| 3 m | C2 | .0623 | .0550 | .0581 | .716 | .914 | .050 |
| 3 m | C4 | .0570 | .0492 | .0523 | .728 | .913 | .029 |
| 8 m | A | .1373 | .1346 | .1369 | .746 | .737 | .134 |
| 8 m | B | .1373 | .1331 | .1369 | .746 | .737 | .134 |
| 8 m | C | .0686 | .0645 | .0667 | .720 | .881 | .056 |
| 8 m | C2 | .0551 | .0519 | .0531 | .706 | .918 | .045 |
| 8 m | C4 | .0485 | .0458 | .0470 | .762 | .929 | .031 |

C4 meets the .05 mean residual-flicker target for the carried lid at both distances. At 3 m, its worst per-frame result is .0529 and its p95 is .0523. Its smallest star remains visible in every measured frame. With the lid stationary, C retains at least .757 and .743 of the peak of each of the 49 reference stars at 3 and 8 m respectively. Opening the lid gives fully lit visibility in the first frame. The actual external 3,462-triangle bowl shadow mesh was also rendered with the ember at its marker and the floor below. Maximum visibility on that floor was zero and the lit floor was black. The mesh remains external to the repository. The normal-graph tests pass for synthetic holder bottoms 1, 10 and 30 mm from the ember, with zero visibility and black linear HDR.


### Paced timing on RTX 2080 Super

The 46 original blocks and five repeated blocks ran at 60 Hz with ordinary graph GPU timestamp queries. Each left out 30 warm-up frames and measured 120 frames. One frame was paced at a time, waiting for its completion without waiting between individual passes. The ray column includes any TLAS update, visibility, filtering and resolve. The second column also includes motion vectors, which temporal anti-aliasing already needs when chosen. All durations are in milliseconds. These are small synthetic scenes, with a large rectangular blocker or the carried perforated lid, not the full Sponza or final demo workloads. The proposed 2.0 ms median and 3.0 ms p95 budget is for 1920 × 1080. At 2560 × 1440, C4 costs 3.0–3.2 ms median and up to 3.3 ms p95 including motion vectors on the small test scenes. The chosen default of the optional ray shadow is C4. C1 is the one-ray choice for slower machines. The A, B and C2 measurements are retained here as comparison evidence. Their selectable implementations were removed after the choice.

The first run started after all Rust compilation ended and the one-minute load reached 1.92 (five and fifteen minute loads 4.00 and 3.43). The final load for that run was 1.27/2.87/3.08. The desktop indexer used three CPU seconds during the original run. No clock or power setting changed. GPU clock sampling at approximately 20 ms was joined to each frame by nearest midpoint. The median/p95 join offset was 5.861/10.974 ms. The median graphics clock was 1650 MHz in all but two blocks in the original run: 1785 MHz in 1440p Adaptive-LidWalk and 1680 MHz in 1440p AdaptiveTwo-LidWalk. At 1440p A Walk the one-minute load rose from 0.94 to 2.38 and elapsed-frame p95 rose to 9.222 ms. The next four blocks began above 2. All five are repeated once below 2. The original data and repeats are both retained. Of the 6,120 measured frames in 51 blocks, one exceeded 16.67 ms (1440p B Turn, original frame 84, 28.834 ms elapsed, 2.088 ms ray GPU time, 3.064 ms total graph GPU time). The repeated block had no such frame. These observations measure the normal paced workload and retain its tails rather than selecting the best runs.

| Block | n | Ray median/p95 ms | Ray + motion ms | Graph GPU ms | Frame elapsed ms | >16.67ms | GPU clock min/med/max MHz | GPU utilization med | Load start / end |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1920x1080-Spatial-Still | 120 | 1.120/1.127 | 1.176/1.185 | 1.708/1.720 | 4.152/4.477 | 0 | 1650/1650/1650 | 10% | 1.92 / 1.92 |
| 1920x1080-Spatial-Sway | 120 | 1.121/1.131 | 1.177/1.189 | 1.708/1.720 | 4.399/4.690 | 0 | 1650/1650/1650 | 10% | 1.92 / 1.77 |
| 1920x1080-Spatial-Turn | 120 | 1.164/1.199 | 1.221/1.255 | 1.753/1.790 | 4.509/4.876 | 0 | 1650/1650/1650 | 11% | 1.77 / 1.77 |
| 1920x1080-Spatial-Walk | 120 | 1.130/1.219 | 1.187/1.275 | 1.718/1.809 | 4.338/4.687 | 0 | 1650/1650/1650 | 9% | 1.71 / 1.71 |
| 1920x1080-Spatial-LidWalk | 120 | 1.227/1.234 | 1.290/1.298 | 1.820/1.830 | 4.925/5.179 | 0 | 1650/1650/1650 | 11% | 1.71 / 1.65 |
| 1920x1080-Temporal-Still | 120 | 1.375/1.385 | 1.431/1.441 | 1.960/1.972 | 4.424/4.857 | 0 | 1650/1650/1650 | 12% | 1.65 / 1.65 |
| 1920x1080-Temporal-Sway | 120 | 1.120/1.131 | 1.177/1.189 | 1.707/1.720 | 4.216/4.726 | 0 | 1650/1650/1650 | 10% | 1.68 / 1.68 |
| 1920x1080-Temporal-Turn | 120 | 1.164/1.201 | 1.221/1.256 | 1.750/1.790 | 4.519/4.793 | 0 | 1650/1650/1650 | 10% | 1.68 / 1.54 |
| 1920x1080-Temporal-Walk | 120 | 1.131/1.219 | 1.188/1.276 | 1.716/1.804 | 4.478/4.793 | 0 | 1650/1650/1650 | 10% | 1.54 / 1.54 |
| 1920x1080-Temporal-LidWalk | 120 | 1.226/1.231 | 1.288/1.294 | 1.813/1.819 | 5.156/5.557 | 0 | 1650/1650/1650 | 11% | 1.58 / 1.58 |
| 1920x1080-Adaptive-Still | 120 | 1.444/1.450 | 1.500/1.506 | 2.029/2.038 | 4.579/4.849 | 0 | 1650/1650/1650 | 12% | 1.58 / 1.45 |
| 1920x1080-Adaptive-Sway | 120 | 1.447/1.462 | 1.504/1.519 | 2.034/2.048 | 4.611/4.987 | 0 | 1650/1650/1650 | 12% | 1.45 / 1.45 |
| 1920x1080-Adaptive-Turn | 120 | 1.520/1.531 | 1.575/1.587 | 2.105/2.122 | 4.812/5.174 | 0 | 1650/1650/1650 | 11% | 1.45 / 1.34 |
| 1920x1080-Adaptive-Walk | 120 | 1.444/1.532 | 1.500/1.587 | 2.031/2.117 | 4.632/5.032 | 0 | 1650/1650/1650 | 12% | 1.34 / 1.23 |
| 1920x1080-Adaptive-LidWalk | 120 | 1.544/1.550 | 1.607/1.614 | 2.136/2.146 | 4.900/5.532 | 0 | 1650/1650/1650 | 13% | 1.23 / 1.23 |
| 1920x1080-AdaptiveTwo-Sway | 120 | 1.546/1.572 | 1.602/1.629 | 2.132/2.159 | 4.716/5.057 | 0 | 1650/1650/1650 | 13% | 1.23 / 1.21 |
| 1920x1080-AdaptiveTwo-Turn | 120 | 1.656/1.674 | 1.713/1.730 | 2.245/2.261 | 4.924/5.256 | 0 | 1650/1650/1650 | 13% | 1.21 / 1.11 |
| 1920x1080-AdaptiveTwo-Walk | 120 | 1.550/1.630 | 1.606/1.686 | 2.136/2.217 | 4.838/5.207 | 0 | 1650/1650/1650 | 12% | 1.11 / 1.11 |
| 1920x1080-AdaptiveTwo-LidWalk | 120 | 1.649/1.659 | 1.711/1.724 | 2.241/2.255 | 5.519/5.926 | 0 | 1650/1650/1650 | 13% | 1.10 / 1.10 |
| 1920x1080-AdaptiveFour-Sway | 120 | 1.666/1.712 | 1.723/1.768 | 2.254/2.297 | 4.974/5.240 | 0 | 1650/1650/1650 | 11% | 1.10 / 1.02 |
| 1920x1080-AdaptiveFour-Turn | 120 | 1.785/1.838 | 1.842/1.895 | 2.373/2.423 | 5.187/5.561 | 0 | 1650/1650/1650 | 14% | 1.02 / 1.01 |
| 1920x1080-AdaptiveFour-Walk | 120 | 1.678/1.769 | 1.735/1.825 | 2.266/2.356 | 4.841/5.182 | 0 | 1650/1650/1650 | 14% | 1.01 / 1.01 |
| 1920x1080-AdaptiveFour-LidWalk | 120 | 1.704/1.714 | 1.767/1.777 | 2.296/2.308 | 5.364/5.639 | 0 | 1650/1650/1650 | 14% | 1.01 / 1.01 |
| 2560x1440-Spatial-Still | 120 | 1.985/1.993 | 2.087/2.093 | 2.961/2.970 | 5.177/5.752 | 0 | 1650/1650/1650 | 18% | 1.01 / 0.93 |
| 2560x1440-Spatial-Sway | 120 | 1.983/2.005 | 2.085/2.107 | 2.960/2.983 | 5.534/5.858 | 0 | 1650/1650/1650 | 18% | 0.93 / 0.93 |
| 2560x1440-Spatial-Turn | 120 | 2.029/2.091 | 2.131/2.191 | 3.006/3.068 | 5.821/6.173 | 0 | 1650/1650/1650 | 18% | 0.93 / 0.94 |
| 2560x1440-Spatial-Walk | 120 | 2.008/2.140 | 2.109/2.241 | 2.982/3.115 | 6.451/9.222 | 0 | 1650/1650/1650 | 15% | 0.94 / 2.38 |
| 2560x1440-Spatial-LidWalk | 120 | 2.118/2.128 | 2.226/2.236 | 3.099/3.114 | 6.402/6.820 | 0 | 1650/1650/1650 | 19% | 2.38 / 2.38 |
| 2560x1440-Temporal-Still | 120 | 2.425/2.433 | 2.528/2.537 | 3.402/3.420 | 5.829/6.241 | 0 | 1650/1650/1650 | 20% | 2.38 / 2.19 |
| 2560x1440-Temporal-Sway | 120 | 1.985/2.005 | 2.087/2.109 | 2.962/2.984 | 5.454/5.895 | 0 | 1650/1650/1650 | 18% | 2.19 / 2.02 |
| 2560x1440-Temporal-Turn | 120 | 2.031/2.091 | 2.131/2.192 | 3.006/3.068 | 6.410/10.754 | 1 | 1650/1650/1650 | 16% | 2.02 / 2.02 |
| 2560x1440-Temporal-Walk | 120 | 2.010/2.141 | 2.109/2.241 | 2.987/3.115 | 5.569/5.916 | 0 | 1650/1650/1650 | 18% | 2.02 / 1.85 |
| 2560x1440-Temporal-LidWalk | 120 | 2.118/2.126 | 2.229/2.236 | 3.103/3.115 | 5.869/6.554 | 0 | 1650/1650/1650 | 22% | 1.85 / 1.71 |
| 2560x1440-Adaptive-Still | 120 | 2.579/2.585 | 2.680/2.687 | 3.555/3.564 | 5.800/6.410 | 0 | 1650/1650/1650 | 21% | 1.71 / 1.71 |
| 2560x1440-Adaptive-Sway | 120 | 2.572/2.597 | 2.673/2.697 | 3.549/3.576 | 6.149/6.443 | 0 | 1650/1650/1650 | 18% | 1.71 / 1.57 |
| 2560x1440-Adaptive-Turn | 120 | 2.672/2.703 | 2.773/2.804 | 3.646/3.679 | 6.585/6.937 | 0 | 1650/1650/1650 | 22% | 1.57 / 1.52 |
| 2560x1440-Adaptive-Walk | 120 | 2.572/2.703 | 2.674/2.807 | 3.548/3.682 | 6.248/6.583 | 0 | 1650/1650/1650 | 21% | 1.52 / 1.52 |
| 2560x1440-Adaptive-LidWalk | 120 | 2.507/2.696 | 2.616/2.803 | 3.434/3.676 | 6.794/7.333 | 0 | 1650/1785/1785 | 23% | 1.52 / 1.40 |
| 2560x1440-AdaptiveTwo-Sway | 120 | 2.739/2.787 | 2.840/2.889 | 3.712/3.764 | 6.488/6.905 | 0 | 1650/1650/1650 | 21% | 1.40 / 1.40 |
| 2560x1440-AdaptiveTwo-Turn | 120 | 2.936/2.984 | 3.038/3.087 | 3.912/3.967 | 6.689/7.000 | 0 | 1650/1650/1650 | 23% | 1.37 / 1.37 |
| 2560x1440-AdaptiveTwo-Walk | 120 | 2.765/2.888 | 2.866/2.989 | 3.739/3.861 | 6.320/6.697 | 0 | 1650/1650/1650 | 18% | 1.37 / 1.34 |
| 2560x1440-AdaptiveTwo-LidWalk | 120 | 2.819/2.865 | 2.930/2.976 | 3.791/3.846 | 6.866/7.460 | 0 | 1650/1680/1680 | 24% | 1.34 / 1.23 |
| 2560x1440-AdaptiveFour-Sway | 120 | 2.946/3.019 | 3.048/3.119 | 3.921/3.995 | 6.415/6.830 | 0 | 1650/1650/1650 | 24% | 1.23 / 1.23 |
| 2560x1440-AdaptiveFour-Turn | 120 | 3.139/3.227 | 3.242/3.329 | 4.117/4.204 | 6.688/7.155 | 0 | 1650/1650/1650 | 22% | 1.21 / 1.21 |
| 2560x1440-AdaptiveFour-Walk | 120 | 2.967/3.106 | 3.073/3.206 | 3.948/4.081 | 6.278/6.805 | 0 | 1650/1650/1650 | 24% | 1.21 / 1.12 |
| 2560x1440-AdaptiveFour-LidWalk | 120 | 2.922/2.931 | 3.032/3.042 | 3.899/3.913 | 6.864/7.389 | 0 | 1650/1650/1650 | 21% | 1.12 / 1.27 |
Joined telemetry offset median/p95 5.861/10.974 ms, max 47.6 ms.


#### Repeated blocks

| Block | n | Ray median/p95 ms | Ray + motion ms | Graph GPU ms | Frame elapsed ms | >16.67ms | GPU clock min/med/max MHz | GPU utilization med | Load start / end |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 2560x1440-Spatial-LidWalk | 120 | 2.107/2.112 | 2.217/2.224 | 3.082/3.095 | 6.334/6.608 | 0 | 1650/1650/1650 | 17% | 1.91 / 1.91 |
| 2560x1440-Spatial-Walk | 120 | 2.005/2.136 | 2.108/2.240 | 2.982/3.113 | 5.697/6.146 | 0 | 1650/1650/1650 | 18% | 1.90 / 1.91 |
| 2560x1440-Temporal-Still | 120 | 2.427/2.433 | 2.529/2.536 | 3.403/3.411 | 6.140/6.356 | 0 | 1650/1650/1650 | 20% | 1.91 / 1.84 |
| 2560x1440-Temporal-Sway | 120 | 1.984/2.004 | 2.085/2.104 | 2.962/2.982 | 5.431/5.809 | 0 | 1650/1650/1650 | 16% | 1.84 / 1.69 |
| 2560x1440-Temporal-Turn | 120 | 2.029/2.087 | 2.132/2.190 | 3.007/3.064 | 5.817/6.193 | 0 | 1650/1650/1650 | 18% | 1.69 / 1.69 |


### Paced timing on Apple M5

Apple M5 10-core GPU, Metal 4, macOS 27.3 (26C62), AC power, head `27105cec`. The original 18 blocks (2,160 samples) produced zero graph GPU durations despite nonzero elapsed frame times. The device offers `TIMESTAMP_QUERY` with a 1 ns period. The same-submission query resolve also returned an older tick when actual pass markers were used. A diagnostic measurement records actual pass timestamps and resolves them in a separate submission after the GPU completes. It measures the span from trace start to resolve end, plus the motion passes. The graph total is unmeasured; the elapsed values include the diagnostic readback overhead. The ordinary graph profiler issue is tracked in #1281. The timing test then required positive, finite measured durations and used the actual pass method on Metal. Since #1281 the ordinary profiler takes the times of the passes itself, and the test reads its report.

The corrected 20 blocks each left out 30 warm-up frames and retained 120 paced samples. No competing build or game was running before the run. The one-minute load was 2.98 before and 3.45 after (five/fifteen minute loads 4.64/5.20 and 4.48/5.10). GPU clock measurements were unavailable. All ten 1080p blocks exceed the proposed median/p95 limits of 3.25/4.5 ms. C1 is 5.0–5.35 ms median and 6.3–7.4 ms p95; C4 is 5.3–6.0 ms median and 6.8–8.0 ms p95. At 1440p C1 is 7.4–7.6 ms median and 8.5–9.6 ms p95; C4 is 8.3–10.4 ms median and 9.7–12.6 ms p95. The small scene meets the RTX budget but misses the M5 budget. The feature remains off by default. The separate M5 investigation will measure trace, spatial and resolve individually and compare unpaced runs; GPU clock effects remain a possible explanation to investigate.

| Block | n | Ray + motion median/p95 ms | Elapsed median/p95 ms | Load start / end | >16.67 ms |
|---|---:|---:|---:|---|---:|
| 1920x1080-Adaptive-Still | 120 | 5.350/7.368 | 11.596/13.764 | 2.98 / 3.06 | 0 |
| 1920x1080-Adaptive-Sway | 120 | 5.244/7.000 | 10.854/13.131 | 3.06 / 3.06 | 1 |
| 1920x1080-Adaptive-Turn | 120 | 5.320/7.303 | 11.982/14.482 | 3.06 / 2.90 | 0 |
| 1920x1080-Adaptive-Walk | 120 | 5.211/6.577 | 11.481/13.039 | 2.90 / 2.90 | 0 |
| 1920x1080-Adaptive-LidWalk | 120 | 4.996/6.322 | 11.044/13.443 | 2.90 / 2.91 | 0 |
| 1920x1080-AdaptiveFour-Still | 120 | 5.325/7.327 | 10.328/12.730 | 2.91 / 2.91 | 0 |
| 1920x1080-AdaptiveFour-Sway | 120 | 5.736/7.274 | 10.345/12.400 | 2.91 / 2.91 | 0 |
| 1920x1080-AdaptiveFour-Turn | 120 | 6.021/8.012 | 11.250/13.341 | 2.91 / 3.24 | 0 |
| 1920x1080-AdaptiveFour-Walk | 120 | 5.809/7.787 | 11.343/12.934 | 3.24 / 3.24 | 0 |
| 1920x1080-AdaptiveFour-LidWalk | 120 | 5.625/6.759 | 12.271/13.937 | 3.30 / 3.30 | 1 |
| 2560x1440-Adaptive-Still | 120 | 7.374/9.472 | 13.380/15.408 | 3.30 / 3.30 | 1 |
| 2560x1440-Adaptive-Sway | 120 | 7.547/9.486 | 12.886/15.141 | 3.12 / 3.12 | 0 |
| 2560x1440-Adaptive-Turn | 120 | 7.466/8.508 | 13.057/14.786 | 3.12 / 3.27 | 0 |
| 2560x1440-Adaptive-Walk | 120 | 7.639/9.578 | 12.886/15.330 | 3.27 / 3.27 | 0 |
| 2560x1440-Adaptive-LidWalk | 120 | 7.451/9.325 | 12.450/15.244 | 3.27 / 3.97 | 3 |
| 2560x1440-AdaptiveFour-Still | 120 | 8.276/9.739 | 13.977/15.575 | 3.97 / 3.89 | 2 |
| 2560x1440-AdaptiveFour-Sway | 120 | 10.130/11.843 | 14.610/16.606 | 3.89 / 3.89 | 5 |
| 2560x1440-AdaptiveFour-Turn | 120 | 10.434/12.615 | 14.494/16.787 | 3.89 / 3.58 | 7 |
| 2560x1440-AdaptiveFour-Walk | 120 | 10.289/12.407 | 14.534/16.875 | 3.58 / 3.58 | 7 |
| 2560x1440-AdaptiveFour-LidWalk | 120 | 9.315/10.951 | 14.518/16.568 | 3.58 / 3.45 | 6 |

The carried-lid quality measurement at 3/8 m gave C1 median residual flicker .0674/.0647 and C4 .0491/.0458. The 25 renderer and nine engine focused tests passed on M5 with Metal API and shader validation enabled; the validation output contained only the enablement messages. These are measurements of the small synthetic fixtures. Full-scene cost remains outstanding.


### Live raster ray cache

The cache revision under #1260 retains mesh acceleration structures, geometry copies and packed coverage between object-list changes. At head `c9458700` on RTX 2080 Super, the 28 renderer and 15 engine focused tests passed with synchronization validation enabled. The 1,000-mesh renderer test changed the source vertices of each new mesh and reclaimed each dead source. It retained one live cached mesh, 292 bytes of persistent arenas at the maximum, and zero cached meshes after releasing the last source. The growth control preserved geometry and packed alpha coverage while the arenas grew.

The 768 × 768 carried-lid comparison keeps the same 60 known distant cubes in both scenes. In the churn run every frame despawns those 60 entities and spawns 60 successors of the same mesh at the same positions. They are outside the receivers and lamp range. Both runs carry the lamp and lid for 60 frames. Mean residual flicker against the reference of each frame is .048077 without churn and .047995 with churn. The entire cache remained at two meshes, 992 triangles and 69,636 bytes of persistent arenas. No BLAS builds, geometry copies or coverage packing occurred during either measured sequence. Despawning the occluder itself removed its shadow from the next rendered frame. The actual engine publication test verified that a pending mesh is already in the raster table before entering the ray scene.

#### First paced cache blocks

The first RTX timing used 1920 × 1080, C4, 60 Hz. Each static/churn block left out 30 warm-up frames and measured 120 frames. CPU submit includes ECS mutation, transform calculation, extraction, raster table work and render submission. Elapsed includes the subsequent GPU wait. Graph GPU is the sum of graph pass durations. The static block has the same 60 distant cubes without replacing their entities. All six blocks started and ended below a one-minute load of 2. The desktop indexer accumulated zero CPU seconds over this run. GPU clock was logged and left unchanged by the test. Faster clocks affect the GPU timing columns. CPU submit is separately measured and the original values are retained.

| Block | CPU submit median/p95/worst ms | Elapsed ms | Ray GPU ms | Ray + motion ms | Graph GPU ms | Graphics clock min/med/max MHz | Load start/end (1 min) |
|---|---:|---:|---:|---:|---:|---|---|
| 1 static | 2.688/3.128/7.911 | 5.433/5.925/10.673 | 1.730/1.737/1.751 | 1.793/1.800/1.813 | 2.319/2.329/2.355 | 1650/1650/1650 | 1.34/1.31 |
| 1 churn | 3.010/3.529/8.294 | 5.776/6.278/11.124 | 1.743/1.752/1.757 | 1.805/1.814/1.820 | 2.335/2.351/2.359 | 1650/1650/1650 | 1.31/1.29 |
| 2 static | 2.793/3.048/7.921 | 5.266/5.850/10.769 | 1.518/1.747/1.754 | 1.580/1.810/1.815 | 2.042/2.343/2.356 | 1650/1950/1950 | 1.29/1.26 |
| 2 churn | 3.167/3.537/5.553 | 5.702/6.239/8.435 | 1.547/1.747/1.753 | 1.610/1.810/1.817 | 2.085/2.339/2.345 | 1650/1905/1905 | 1.26/1.26 |
| 3 static | 2.767/3.088/6.170 | 5.529/5.889/8.922 | 1.732/1.742/1.757 | 1.795/1.805/1.820 | 2.320/2.336/2.363 | 1650/1650/1650 | 1.26/1.24 |
| 3 churn | 2.850/3.373/8.915 | 5.426/6.194/11.728 | 1.491/1.748/1.755 | 1.553/1.811/1.817 | 2.011/2.343/2.352 | 1650/1995/1995 | 1.24/1.22 |

The whole CPU median differences (churn minus static) were +0.322, +0.374 and +0.083 ms. The proposed 0.3 ms CPU increment target is missed in the first two pairs. All 720 elapsed frames stayed below 16.67 ms. Ray and graph GPU p95 times are similar across these pairs. The second timing window measures both ray-enabled and ordinary-map pairs to estimate the incremental ray-cache contribution while retaining the whole-frame target.

The first streamed-model run added 1,000 distinct in-memory model assets, one per paced frame. All 1,000 were admitted. The raster copies arrived one frame after spawn for all 1,000, and ray admission followed raster publication in the same frame 998 times and one frame later twice. The post-stream reclamation check failed because the diagnostic used the public `Assets::remove` method directly, which bypasses the existing asset-removal counter. The raster model cache retained the source buffers, so the weak ray cache still had 1,002 meshes. Finding #1286 records that API trap. The original measurements are retained here as a failed reclamation run, and the corrected experiment uses the normal REQ-ASSET-010 `AssetUses` removal path.

| Failed diagnostic | n | CPU submit median/p95/worst ms | Elapsed ms | Ray GPU ms | Ray + motion ms | Graph GPU ms | >16.67 ms | Graphics clock min/med/max MHz |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Stream, direct removal | 1,001 | 5.116/5.487/9.101 | 10.773/13.471/16.706 | 3.906/6.650/9.020 | 4.000/6.757/9.119 | 5.016/7.596/10.185 | 1 | 540/705/1995 |

The failed stream added exactly 1,000 BLAS builds, retained 1,002 mesh entries and grew the persistent arenas from 69,636 to 233,476 bytes. Its one-minute load was 1.22 before and 1.16 after. The original run is not a cache reclamation pass or a full-scene timing claim. Its one elapsed-frame tail was frame 719, 16.706 ms elapsed, 5.916 ms CPU, 10.171 ms graph GPU.


#### Interleaved ray-on and ray-off repeats

At head `cce646dc`, develop `c16a9cea` had been merged. All 28 renderer and 16 engine focused tests passed with synchronization validation enabled. The unfiltered output contained 170 renderer and 431 engine occurrences of the known `VUID-StandaloneSpirv-None-10684` only ([wgpu issue #7696](https://github.com/gfx-rs/wgpu/issues/7696)), with zero synchronization hazards or other validation IDs. The renderer was measured with the same 1080p fixture and 60 Hz pacing, including the ordinary lamp shadow maps when ray shadows were off. Three complete static/churn pairs with rays on alternated with three complete static/churn pairs with rays off. All 12 blocks retained 120 measured frames after 30 warm-up frames. No block needed a load-related repeat. The ray-off cases have no ray or motion measurement for the optional effect. The graphic clock was 1650 MHz throughout all six ray-off blocks and the first and third ray-on pairs. The second ray-on pair again had faster samples, with median clocks of 1845 and 1950 MHz. Faster clock changes directly affect GPU timing columns. CPU submit is measured independently.

| Block | n | CPU submit median/p95/worst ms | Elapsed ms | Ray GPU ms | Ray + motion ms | Graph GPU ms | >16.67ms | GPU clock min/med/max MHz | GPU utilization med | Load start / end | Indexer CPU s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| r2-1-on-static | 120 | 2.710/3.036/13.760 | 5.454/5.831/16.713 | 1.731/1.737/1.751 | 1.794/1.799/1.813 | 2.318/2.327/2.349 | 1 | 1650/1650/1650 | 17% | 1.71/1.78/2.22 / 1.71/1.78/2.22 | 0 |
| r2-1-on-churn | 120 | 3.049/3.306/8.317 | 5.814/6.096/11.204 | 1.741/1.747/1.759 | 1.805/1.812/1.821 | 2.333/2.345/2.370 | 0 | 1650/1650/1650 | 16% | 1.71/1.78/2.22 / 1.58/1.75/2.21 | 0 |
| r2-1-off-static | 120 | 1.920/2.240/2.958 | 2.996/3.323/3.436 | NA | NA | 0.553/0.559/0.579 | 0 | 1650/1650/1650 | 5% | 1.58/1.75/2.21 / 1.58/1.75/2.21 | 0 |
| r2-1-off-churn | 120 | 2.214/2.666/2.867 | 3.294/3.745/3.871 | NA | NA | 0.551/0.559/0.581 | 0 | 1650/1650/1650 | 4% | 1.58/1.75/2.21 / 1.61/1.75/2.21 | 0 |
| r2-2-on-static | 120 | 2.758/3.107/3.309 | 5.319/5.917/6.100 | 1.586/1.747/1.764 | 1.649/1.809/1.828 | 2.134/2.342/2.357 | 0 | 1650/1845/1845 | 14% | 1.61/1.75/2.21 / 1.48/1.72/2.19 | 0 |
| r2-2-on-churn | 120 | 3.287/3.562/14.643 | 5.786/6.336/17.641 | 1.518/1.749/1.759 | 1.581/1.812/1.821 | 2.046/2.341/2.356 | 1 | 1650/1950/1950 | 12% | 1.48/1.72/2.19 / 1.48/1.72/2.19 | 0 |
| r2-2-off-static | 120 | 1.938/2.095/2.249 | 3.024/3.200/3.375 | NA | NA | 0.554/0.561/0.583 | 0 | 1650/1650/1650 | 3% | 1.48/1.72/2.19 / 1.36/1.70/2.18 | 0 |
| r2-2-off-churn | 120 | 2.207/2.397/4.084 | 3.288/3.520/4.090 | NA | NA | 0.548/0.555/0.565 | 0 | 1650/1650/1650 | 3% | 1.36/1.70/2.18 / 1.25/1.67/2.17 | 0 |
| r2-3-on-static | 120 | 2.761/3.046/14.014 | 5.676/5.969/17.130 | 1.734/1.742/1.752 | 1.796/1.806/1.814 | 2.323/2.335/2.355 | 1 | 1650/1650/1650 | 14% | 1.25/1.67/2.17 / 1.25/1.67/2.17 | 0 |
| r2-3-on-churn | 120 | 3.160/3.394/10.561 | 5.904/6.176/14.887 | 1.733/1.740/1.751 | 1.796/1.805/1.815 | 2.321/2.333/2.357 | 0 | 1650/1650/1650 | 14% | 1.25/1.67/2.17 / 1.15/1.64/2.16 | 0 |
| r2-3-off-static | 120 | 1.904/2.101/2.413 | 2.988/3.203/3.336 | NA | NA | 0.554/0.562/0.580 | 0 | 1650/1650/1650 | 4% | 1.15/1.64/2.16 / 1.15/1.64/2.16 | 0 |
| r2-3-off-churn | 120 | 2.224/2.404/7.444 | 3.310/3.506/7.452 | NA | NA | 0.548/0.555/0.575 | 0 | 1650/1650/1650 | 4% | 1.15/1.64/2.16 / 1.06/1.61/2.15 | 0 |


| Pair | Whole CPU increment with rays ms | Ordinary-map CPU increment ms | Difference of increments ms |
|---|---:|---:|---:|
| 1 | .339 | .294 | .045 |
| 2 | .530 | .269 | .260 |
| 3 | .400 | .320 | .079 |

The whole CPU median increment is 0.34–0.53 ms, above the 0.3 ms target in all three repeat pairs. The ordinary path accounts for 0.27–0.32 ms of the increment, including the ECS and raster table work. The difference of the two measured increments estimates the additional ray scene CPU work at 0.05–0.26 ms, within 0.3 ms. This result was accepted for the ray cache. The existing ordinary object-list cost is recorded in #1289. The ray GPU p95 stays around 1.74–1.75 ms throughout. Three of the 1,440 repeat-block elapsed frames exceeded 16.67 ms. Two were static frames: pair 1 ray-on static frame 181 (16.713 ms elapsed, 13.760 ms CPU, 2.339 ms graph GPU) and pair 3 ray-on static frame 181 (17.130 ms elapsed, 14.014 ms CPU, 2.341 ms graph GPU). The other was pair 2 ray-on churn frame 181 (17.641 ms elapsed, 14.643 ms CPU, 2.356 ms graph GPU). The cause of these CPU-time tails remains unestablished. No clock or power setting changed, and the indexer accumulated zero CPU seconds during the blocks.

#### Corrected 1,000-arrival stream

The repeat used the normal `AssetUses::remove_unused` lifecycle with a zero removal wait, and an ordinary 2 ms budget for accepting raster asset copies. The graph drew one new distinct triangle model per paced frame beside the carried lid and removed each previous asset once it had joined the rays. The model assets had different source vertices. All 1,000 new BLAS builds completed. All raster rows arrived one frame after spawn. For 998 meshes ray admission occurred in the same frame as raster publication and for two it occurred one frame later. A pending piece appears in raster during that interval and throws no shadow from an established traced lamp. During the initial eight-frame transition, ordinary maps can still contribute its shadow. A cache-limit refusal leaves its ray shadow absent until room is freed and admission succeeds. A mesh that is invalid or too large by itself remains omitted until replaced. Each refusal logs the entity and piece.

The renderer retained one model at the start, three at most during the stream and one after removing the last streamed model. The ray cache contained two meshes (992 triangles) initially, four meshes (994 triangles) at its peak and two meshes after the final removal. Persistent GPU storage stayed at 69,636 bytes throughout the 1,000 different arrivals. There were 1,000 additional BLAS builds, 156,000 bytes of new geometry copies and no coverage repacks. The retained-asset problem in the initial raw-removal diagnostic was eliminated by using the existing removal system. The separate public API finding remains #1286.

| Block | n | CPU submit median/p95/worst ms | Elapsed ms | Ray GPU ms | Ray + motion ms | Graph GPU ms | >16.67ms | GPU clock min/med/max MHz | GPU utilization med | Load start / end | Indexer CPU s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| stream-corrected | 1001 | 4.690/4.932/14.576 | 10.133/12.709/17.595 | 3.810/5.992/8.077 | 3.911/6.098/8.173 | 4.913/7.170/9.159 | 1 | 525/750/1905 | 29% | 1.06/1.61/2.15 / 0.89/1.54/2.11 | 0 |


The corrected stream completed all 1,001 timed frames. GPU clock varied from 525 to 1905 MHz with median 750 MHz. These are elapsed and GPU measurements at the observed low clocks, rather than a nominal ray-cost estimate. The graph GPU sum does not include the separate asynchronous BLAS/copy submissions. Elapsed frame measurement includes waiting for the frame's queued GPU work. One elapsed frame exceeded 16.67 ms: frame 180, 17.595 ms elapsed, 14.576 ms CPU and 2.357 ms graph GPU. All original and repeated samples and clock observations are retained. The next step investigates the M5 shadow cost, whose proposed 1080p budget is still missed.

The graph executor’s existing handling of a refused GPU submission is tracked independently in #1290, including the risk of CPU bookkeeping marking an unexecuted TLAS build complete. A failed cache upload submission discards the cache.


Review added capacity-refusal recovery, entity/piece warning messages, and the initial map/ray transition clarification. The final focused run passed 31 renderer and 17 engine tests, with 194 and 444 occurrences respectively of the known shader-layout validation ID only, zero synchronization hazards or other IDs. The measurements above identify the heads on which they were collected; the review fixes change the capacity-failure path and its tests, without tuning the measured workload.
