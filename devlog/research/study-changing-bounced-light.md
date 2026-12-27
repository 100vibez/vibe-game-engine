# Bounced light that changes while the game runs

27 December 2026, issue #1580. What published methods do when light changes, two trials with our own probes, and a ladder of levels for the hardware that a game runs on. The decision, with the trials 3 and 4, is [ADR-0213](../../docs/decisions/ADR-0213-changed-light-is-measured-apart.md).

It continues [Rays and indirect light](study-rays-and-indirect-light.md), which compared the picture at rest. The pages of the renderer's record with the technique of today are [Indirect Light](../../docs/rendering/record-indirect.md) and its [sources](../../docs/rendering/record-sources.md).

## 1. How the sources were read

The texts in the first row were read from the first line to the last. For 17 of the 24 each number was noted with its line, and a program found the quotes again in the text; the numbers of the other seven were noted by hand. Films, pictures and graphs were not seen, so numbers that stand only in a graph are missing. "Our reading" marks what we calculated from a source and what it does not say itself.

| Read | Sources |
|---|---|
| Whole | [Majercik and others 2021](https://arxiv.org/abs/2009.10796); [Datta and others 2023](https://arxiv.org/abs/2301.05125); [Hu and others 2020](https://arxiv.org/abs/2007.14394); [Halen and others 2021](https://www.advances.realtimerendering.com/s2021/SIGGRAPH%20Advances%202021%20-%20Surfel%20GI.pdf); [Boissé and others 2023](https://arxiv.org/abs/2310.19855); [Ouyang and others 2021](https://d1qx31qr3h6wln.cloudfront.net/publications/ReSTIR%20GI.pdf); [Müller and others 2021](https://arxiv.org/abs/2106.12372); [Freeman and others 2026](https://arxiv.org/abs/2607.20384); [Sannikov, a draft](https://github.com/Raikiri/RadianceCascadesPaper); [Deng and others 2025](https://arxiv.org/abs/2506.09909); [Zhu and others 2025](https://arxiv.org/abs/2506.01288); Schied, Peters and Dachsbacher 2018, *Gradient Estimation for Real-Time Adaptive Temporal Filtering*; Seyb and others 2020, ACM Transactions on Graphics 39(4), article 150; from the course *Advances in Real-Time Rendering in Games* at SIGGRAPH: Wright 2021, Wright and others 2022, Silvennoinen 2021, Apers 2024, Iwanicki 2024, Roughton and others 2024, Leblanc and Conte 2025, Sousa 2025, a talk of 2026 on rays at a variable rate; Greenberg 2026; the integration guide of a library for a hashed cache, which has no measurements |
| In part | Tatzgern and others 2024 on caches on surfaces (only the slides of the talk; the paper could not be had); Majercik and others 2019; Majercik and others 2021 on resampling with probes; Binder and others 2019 on hashing |
| Found, not read | Two talks of 2024 on probes in an octree and on a pipeline of baked light, two of 2026, one of 2018 on light computed ahead, and two methods that hardware makers publish as libraries with cascades of distance fields or voxels |

## 2. The methods side by side

Levels: **a** phone, tablet, browser, weak GPU; **b** the middle, M5 and RTX 2080 SUPER; **c** hardware rays or a stronger card. "–" means that the source does not say it. ms are of the source's machine at 1080p if nothing else is said.

| Method and sources | Who gets the rays | What a change forgets | Until the picture is right | Cost | Known faults | Needs | On a phone or in the browser | Level |
|---|---|---|---|---|---|---|---|---|
| **Probes in a grid, with later repairs.** Majercik 2021, Datta 2023 | All awake probes alike; or 8 test rays a probe find where light changes and the rest go there | A texel that changed by 25 or 80 % keeps less; the game lowers the memory of all probes for some frames. Datta repeats the same rays, which tells change from noise | – | 9.9 to 19.7 ms, RTX 2080 Ti (Datta); Majercik gives no ms | Small bright lamps leave ghosts; light through acute corners; far small lamps are not noticed | Any rays | Today's method needs only compute. Rays there: nobody measured | **a** few probes, **b** |
| **Probes that store what their rays hit** and light it again. Leblanc and Conte 2025 | 512 or 1,024 of 10,240 probes a frame, 16 % of them with new rays | Nothing: stored hits get the new light | Each probe lit 3 times a second, all rays new in 2 s | Probes 0.9 to 1.2 ms; at the pixel 5.0 to 7.1 (consoles), 2.7 (RTX 4070) | "Probe interpolation always leaks" | Rays, 73 MB. A baked version stays for weaker machines | The memory is against it. Nobody measured | **b**, **c** |
| **Surfels.** Halen 2021, Apers 2024 | By variance and need, half a sphere, 100,000 to 200,000 rays | A short average beside a long one | Many small lamps: about 5 s, or never | About 7 ms (2021), 2.5 on average (2024), consoles | Light through walls, repaired; one game stops the updates during play to stay in 2 ms | Hardware rays, under 100 MB | One team plans phones with baked light there and surfels only above | **b**, **c** |
| **Cards on surfaces, probes on the screen, a cache in the world.** Wright 2021, 2022 | Texels by how long they wait; directions by last frame's light | At most 4 frames are kept; the cache in the world by turns | – ; "slow reaction" | 2.8 to 11.3 ms with reflections, console | Thin walls leak; small bright emitters are noisy; lag | Distance fields or hardware rays, a filter | Nobody measured | **c** |
| **Probes on the screen, a hashed cache in the world.** Boissé 2023 | A quarter ray a pixel, by the last frame's light | A darker value replaces the old one at once, a much brighter one slowly | – ; about 12 frames by our reading of its formula | 1.9 to 3.4 ms, RX 6900 XT and RTX 3080 | Bounces only from what was in view; low-frequency boiling | Hardware rays, a filter | Nobody measured | **c** |
| **A hashed cache in the world.** Integration guide of a library; Greenberg 2026; Binder 2019 (in part) | Paths of 4 % of the pixels fill it; or it is built anew in every frame | A cap on the frames that are kept; or everything | "Heavy lighting latency" if filled slowly; none if built anew | 160 MB for 4 million entries; built anew 5.0 to 7.3 ms at 864p, console | Blocks of light, thin walls | Atomics of 32 bits are enough; hardware rays for the paths | The storing fits, the paths do not. Nobody measured | storing **b**, paths **c** |
| **Caches in the texture space of surfaces.** Tatzgern 2024 (slides only) | Texels in view | Weight by the number of samples | – | 300 to 700 MB | Edges of the patches show | A second set of texture coordinates, hardware rays | Too much memory | **c** |
| **One ray at a part of the pixels, caches behind it.** Sousa 2025 | Every second or fourth pixel each way | Little: the caches hold the light, the filter over time is short | – | 1.7 to 2.1 ms for all, consoles and PC, 900p to 4K | A filter; what is small is lost | Hardware rays, 14 MB of cache | "Low end hardware can be orders of magnitude slower" | **c** |
| **Reservoirs at the pixel, with a filter.** Ouyang 2021; our own study #178 | Every pixel, or a quarter | Old samples are traced again every 6 frames | Wrong after 12 frames without that check. Ours after the sun jumped: 29 % off after 16 frames, 19 % after 32 | 8 to 18 ms, RTX 3090. Ours at a quarter of the pixels: **4.8, RTX 2080 SUPER; 10.7 to 12.1, M5** | Lag, noise that needs a filter, 475 MB | Hardware rays | No | **c** |
| **Finding change with repeated rays.** Schied 2018, a talk of 2026 | 1 of 9 pixels repeats its last ray; a fixed budget moves to unsteady pixels | By the measured difference | The same frame notices it | Under 3 ms, Titan Xp (2018) | – | Works with any rays | An idea for all levels, not a method | **a b c** |
| **Radiance cascades.** Sannikov (draft), Freeman 2026 | All directions, even | Nothing is kept | First bounce at once | 30 to 50 ms, RTX 3060 (rays in the world); 8.6 to 11.5, RTX 3080 Laptop | Small lamps break its assumption; leaks; no moving things yet | Hardware rays, keys of 64 bits | A game for phones is said to use a 3D form; no number was read | flat worlds **a**; 3D later |
| **Distance fields or voxels in place of triangles.** Hu 2020, Wright 2022 | As the method above it | As the method above it | – | 1.7 ms, RTX 2080 Ti, a scene of 43 shapes | Thin walls leak, animated things are missing | A second copy of the scene | Cheap rays without hardware. Nobody measured | a kind of ray for **a**, **b** |
| **Learnt caches.** Müller 2021, Deng 2025 | One path a pixel; all probes | Old weights fade over about 57 frames (our reading) | First use after 8 frames, colours right after 64 | +2.6 ms without the rays, RTX 3090; 6.7 ms, RTX 5000, and 2 hours of training for a scene | Shimmer | Tensor cores, a library of one maker | No | none today |
| **Light of still lamps and sun stored with the level, a run-time part for what moves.** Seyb 2020, Silvennoinen 2021, Iwanicki 2024, Zhu 2025 | None at run time; a run-time part gets all | Stored layers are added with new weights | At once, for lamps and doors that were stored | 0.2 to 1.5 ms, PS4; 27 to 77 MB; 6 to 133 minutes to bake. All times of day: 4 MB | No lamp that moves; an open door leaks; moved walls need a new bake | An own bake | **The only one with numbers from phones**: about 5 to 6 ms for the whole base pass on an Adreno 660, 37 frames a second on average on four phones (Zhu) | **a** as the base, **b** and **c** as the first picture |
| **Today** | All 11,616 probes alike | All probes, at every change | 849 / 1,029 / 1,161 frames in the hall for 10 / 5 / 2 % | 0.5 to 0.7 ms, M5 | See section 5 | Compute | 78 MB in the hall; not measured | **b** |
| **R: today, repaired** | Probes in use, the uncertain first | Nothing: the difference has a layer of its own | Section 6: **0 / 0 / 22 frames** for a lamp in the hall | As today, and the memory of a layer | The sun needs more rays; what the grid gets wrong stays | Compute | See the ladder | **a**, **b**, base of **c** |
| **S: a cache for each cell and side of a surface** | As R, half a sphere | As R | Counted: a third of the rays of R | – | Edges, thin walls, places in no cell | Compute | Smaller than probes | **b** if R misses |

## 3. What each source says about change

**Probes in a grid.** Majercik 2021 gives every awake probe the same number of rays. A texel that differs by more than 25 % of the largest value loses part of its memory, and above 80 % all of it. The game can also lower the memory of all probes: for a flashlight by 15 % for 4 frames, for the time of day by 50 % for 10. These are the lengths of the measure, not the time until the picture is right. The test sees one estimate and has no variance, so a large noise spike and a real change look the same (our reading). Datta 2023 sends 8 test rays from each probe in view and repeats them in the next frame with the same start and direction. What differs then is the light and not the noise. 500,000 to 900,000 rays follow, chosen by Markov chains. A frame takes 15.6, 9.9 and 19.7 ms in three scenes against 26.8, 13.2 and 31.6 with even rays, on an RTX 2080 Ti. It says that small lamps far from a probe are hard to notice.

**Probes that light their hits again.** Leblanc and Conte 2025 store for each ray of a probe what it hit. Of 10,240 probes, 512 or 1,024 are chosen in a frame; about 16 % of these trace new rays and the others light the stored hits again. Each probe is lit about 3 times a second and traced in full every 2 seconds. That takes 55 of 73 MB. The probes take 0.9 to 1.2 ms on consoles, the light at the pixel 5.0 to 7.1 ms, almost half of it the filter. A baked version, 5 days of computing and 10 to 15 GB, stays for weaker machines.

**Surfels.** Halen 2021 covers what is in view with discs. Each sends rays into half a sphere, more where its variance is high, and holds a long and a short average. When both agree it nearly sleeps. Many small lamps took about 5 seconds or never settled. Apers 2024 has 100,000 surfels and 25,000 probes with 100,000 to 200,000 rays, in 2.5 ms on average at 1440p on a console. Rays end after 20 m and read a probe there, which settles faster. A game with a limit of 2 ms at 60 frames a second stops the updates during play. Another plans baked light on weak devices, phones among them, and surfels above.

**Cards on surfaces.** Wright and others 2022 light a fixed number of texels in a frame, 1024² for direct and 512² for indirect light of an atlas of 4096². If all of it were in use, one pass would take 16 and 64 frames (our reading). The indirect light of a texel is an average of at most 4 frames. The talk speaks of a slow reaction to changes of light. Wright 2021 adds the last gather: probes on the screen for each 16 pixels, whose rays prefer directions that were bright in the last frame, and a sparse cache of probes in the world for light from far away. 3.7 ms at half a ray for a pixel on a console.

**Hashed caches.** Boissé 2023 stores the light at the hits by position and direction and blends its screen probes by how much old and new differ. A darker value is taken at once, a much brighter one over about three blends, some 12 frames (our reading). In the guide of a library, the paths of 4 % of the pixels fill the cache, a cap on the frames sets how fast it reacts, and a flashlight asks for a mode of its own. Greenberg 2026 found a cache that fills slowly to mean "heavy lighting latency" and builds it anew in each frame, in all sizes of cells at once. Nothing lags, but it needs rays and a filter for each pixel. Tatzgern 2024 keeps caches in the texture space of surfaces and weights new light by the number of samples.

**Rays at the pixel.** Sousa 2025 traces one ray for every second or fourth pixel each way and shades nothing at the hit: the light comes from the screen, then from a hashed cache with cells of 25 cm and 14 MB, of which about 20,000 entries are lit in a frame, then from volumes of probes, one of six cascades in a frame. All of it takes 1.7 to 2.1 ms from 900p to 4K and replaced a bake of 4 to 10 hours for each level. Ouyang 2021 keeps one good sample for each pixel and shares it with neighbours. Samples are traced again every 6 frames; without that the light is still wrong after 12. It adds 8 to 18 ms on an RTX 3090 and needs a filter.

**Finding change.** Schied 2018 repeats last frame's ray with the same random numbers at one pixel in nine. The difference sets how much of the old picture stays. The talk of 2026 does this before the rays of a frame are given out, and moves a fixed budget from steady to unsteady pixels.

**Cascades.** The draft of Sannikov builds everything anew in each frame, so nothing is forgotten and nothing waits, at 30 to 50 ms on an RTX 3060 for rays in the world. Freeman 2026 takes 8.6 and 11.5 ms on a laptop's RTX 3080 without the picture itself and shadow rays, for one bounce. Small lamps and moving things are open in both.

**Learnt caches.** Müller 2021 trains a small network while the game runs, for 2.6 ms on an RTX 3090 without the rays. Started from nothing it helps after about 8 frames, and its colours are right after 64. Its weights are averaged so that old ones fade in about 57 frames (our reading), and a slow shimmer stays. It runs on the tensor cores of one maker. Deng 2025 trains 2 hours for each scene.

**Light computed ahead.** In Seyb 2020 each group of lamps and each door has a stored layer, and a change is a new weight in their sum. That takes 0.2 to 1.5 ms on a PlayStation 4 when all layers change in every frame, 27 to 77 MB, and 6 to 133 minutes to compute. Two doors do not know of each other, and an open door leaks. Iwanicki 2024 chooses by a small network which stored probes a place may read, and says that a network for the light itself would break the adding of lamps. Silvennoinen 2021 bends the grid to the ground and stores 1.5 GB in 37 MB. Zhu 2025 is the only source with times from a phone: 4.95 to 5.66 ms for the base pass on an Adreno 660 against 5.12 with light maps (the text does not tie the columns to the rows safely), and 37 frames a second on average over four phones, from 16 to 56.

## 4. What our own records say

| Earlier result | Here |
|---|---|
| Hardware rays 4.5 to 5.7 times as fast for bounces, on both machines ([measured](../measurements/2026-12-rtx-2080-super-rays/README.md)) | Agrees. They are the rays of the top level |
| Reservoirs and a filter from a quarter of the pixels: 4.8 ms on the RTX 2080 SUPER, 10.7 to 12.1 on the M5; 29 % off 16 frames after the sun jumped, 19 % after 32 | Over the limit of 3 ms, and too slow for the limit of 10 % in 30 frames. The filter is two thirds of the cost, so the number is that of our program and not of every method with rays at the pixel |
| The light of the grid is 8 to 19 % from the path-traced one at rest | Stays so with every change proposed here. A faster grid ends at the same light |
| "Not tried yet: a cache of light in the world" ([backlog](../roadmap/rendering-backlog.md), section 7) | Candidate S, and the store behind P |
| The record names memory that adapts for each texel as a direction | A layer of its own does not have to tell change from noise. Trial 2 needed no such test for lamps |

## 5. Trial 1: a lamp that is carried

`vibe-benchmark light-curve --torch` carries the lamp of each scene at 1.5 m/s, 1.5 m above the ground, with a still camera, and compares eight places of the first ten seconds with the lamp at rest there. Apple M5, 640 × 360, largest step 2.

| | Room | Hall | Street |
|---|---|---|---|
| Picture from its light at rest, 19 of 20 parts, least and most of eight places | 8.9 to 12.8 % | 18.9 to 34.5 % | 1.4 to 4.0 % |
| The bounced light of the lamp, of all light | 5.1 to 6.5 % | 0.5 to 2.3 % | 0.8 to 2.3 % |
| That bounced light alone, from its own at rest | 22 to 34 % | 160 to 820 % | 14 to 41 % |
| Behind the lamp | 3 to 88 frames | cannot be told | 12 to 39 frames |
| Flicker at rest: pixels, parts | 0.002, 0.001 | 0.011, 0.005 | 0.014, 0.006 |
| Flicker in the walk | 0.186, 0.170 | 0.264, 0.240 | 0.054, 0.042 |
| Flicker in the walk without any bounced light | 0.073, 0.070 | 0.014, 0.010 | 0.028, 0.022 |
| Shaking in the walk: mean, worst pixel in a hundred | 0.070, 0.147 | 0.087, 0.219 | 0.038, 0.292 |
| Shaking without any bounced light | 0.022, 0.099 | 0.007, 0.021 | 0.015, 0.244 |

Flicker is that of the command `stability`, in steps of 255. Shaking is how far a pixel is from the mean of the frame before and the one after: light that changes evenly has none.

In the hall the lamp gives at most a fortieth of the light, and the error is many times what it gives. It is the light of the sun, the sky and the other lamp: each step of the lamp makes all probes forget most of it.

Times of the GPU at 2560 × 1440, median of 900 frames (95th percentile):

| | Room | Hall | Street |
|---|---|---|---|
| All passes at rest | 7.69 (8.66) ms | 7.96 (9.08) ms | 7.42 (8.45) ms |
| All passes in the walk | 8.98 (9.96) ms | 9.45 (10.57) ms | 8.50 (9.57) ms |
| Probes in the walk | 0.46 (0.67) ms | 0.67 (0.83) ms | 0.61 (0.71) ms |

## 6. Trial 2: only what changed

The lamp is filmed alone, with the sun, the sky and the other lamps off, and added to the rested picture without it. This is what a layer for the changed light would show. The engine was not changed, except for one local switch: the layer begins with no old average. Largest step off.

Frames after which 19 of 20 parts stay within 10 / 5 / 2 %:

| | Room | Hall | Street |
|---|---|---|---|
| Lamp on, today | 31 / 216 / 398 | 849 / 1,029 / 1,161 | 0 / 4 / 40 |
| alone | 5 / 12 / 25 | 0 / 0 / 22 | 0 / 1 / 3 |
| alone, with the four samples that today keeps | 12 / 22 / 42 | 0 / 13 / 49 | 0 / 2 / 21 |
| alone, two turns a frame | 2 / 6 / 14 | 0 / 1 / 13 | 0 / 0 / 1 |
| Lamp off, today | 66 / 281 / 468 | 851 / 1,120 / 1,194 | 0 / 8 / 46 |
| alone | 9 / 18 / 38 | 0 / 0 / 27 | 0 / 1 / 3 |
| Sun by 10°, today | 0 / 176 / 417 | 561 / 911 / 1,194 | 0 / 7 / 43 |
| alone | 16 / 30 / 219 | 149 / 418 / 1,000 | 32 / 52 / 80 |
| alone, two turns a frame | 8 / 20 / 109 | 50 / 197 / 440 | 15 / 28 / 50 |

- The distance is from the layer's own end. That end is 3.0 to 4.3 % (room), 7.3 to 8.0 % (hall) and 0.5 to 0.6 % (street) from today's rested picture. Two rests of the same light with today's engine differ by 2.8, 8.5 and 0.5 %.
- For the sun, the layer measures the whole new light from nothing. Inside the engine the old and the new sun can be traced with the same rays, so that only their difference is noisy. This trial could not show that.

The lamp carried in a layer of its own, with today's four samples:

| | Room | Hall | Street |
|---|---|---|---|
| Picture from its light at rest | 1.3 to 3.6 % | 0.9 to 1.4 % | 0.4 to 2.2 % |
| Bounced light of the lamp alone | 2.7 to 5.4 % | 9 to 27 % | 7.4 to 10.4 % |
| Behind the lamp | 7 to 14 frames | 23 to 39 frames | 12 to 26 frames |
| Flicker in the walk: pixels, parts | 0.081, 0.079 | 0.012, 0.012 | 0.022, 0.021 |
| Shaking: mean, worst pixel in a hundred | 0.030, 0.103 | 0.006, 0.020 | 0.010, 0.066 |

The rested picture under the layer is a mean of 32 pictures and does not move, so the noise of today's rest is not in these numbers.

## 7. The ladder

| | a: phone, tablet, browser, weak GPU | b: the middle | c: on top |
|---|---|---|---|
| Runs on | Everything with compute | M5, RTX 2080 SUPER | Hardware rays, or a stronger card |
| Still light | **Stored with the level**, measured before by our own probes | Stored as the first picture, then measured further | As b |
| Changed light | A layer with a quarter of today's rays (24,576), for what is near | A layer, rays by need, one or two turns | The same cache, filled with 4 to 5 times the rays |
| Read by surfaces | Coarse, filtered by the texture unit | As today | Fine shadows of bounced light by rays at the pixel (P), the cache behind them |
| Cost | **Assumed:** a GPU with an eighth of the M5's speed, 1 ms for rays: about 0.9 to 1.3 ms by calculation. Not measured | At most 3 ms on the M5 | P: 1.7 to 2.1 ms in shipped systems, 4.8 in our study |
| Lamp, frames for 10 / 5 % | At a quarter of the rays, by calculation: room 20 / 48, off 36 / 72; hall 0 / 0. The sun does not meet the limit | Section 6 | Not known |

- **What all levels share:** one cache in the world, the same light at the hits, and one function through which surfaces read it (`light_around`, as today). So a scene is the same kind of picture at every level: coarser in a, finer in c. A scene may not ask for c; it can only say that it prefers it.
- **How a level is chosen:** at the start, from what the adapter can do and from the time that the first turn of rays takes. A project or a scene may set another, and the player's setting wins. It never changes by itself during play.
- **The hard part of level a is not the rays.** Reading the probes at each pixel takes 2.6 ms on the M5 at 2560 × 1440. A phone with an eighth of its speed would need about 12 ms at 1080p, by calculation, and the probes of the hall take 78 MB. So level a needs fewer probes in a small filtered texture, and pays with more light through walls. What the rays cost in memory traffic and heat on a tile-based GPU has to be measured on a device.

## 8. Light stored with the level: yes, for level a as the base, for b and c as the first picture

- **What:** still lamps and the sun, measured once to rest by our own probes and saved with the level. What moves or is switched goes into the layer of section 6. No second baker.
- **What it gives:** in the hall a loaded level takes 143 / 620 / 1,324 frames today, and would start at rest. Mostly still light and one torch is the best case: all rays go to the torch.
- **Price, calculated:** about 1.5 kB for each probe, 17 MB for the 11,616 of one place of the camera, and about 2 seconds of the M5 to measure it. 200 places: 7 minutes and 3.5 GB raw, so it has to be compressed and shared between places.
- **What may not move:** walls and doors, and the sun unless some times of day are stored. A still lamp can be switched only by the layer, or by a stored layer of its own (Seyb). A changed wall is measured again at b and stays wrong at a.
- **When:** after the layer, which is its run-time part.

## 9. What is tried next

1. **R, for the levels a and b:** the layer inside the engine, for lamps, the sun with the same rays for old and new, a new scene, a door and the camera, with rays by need, also at a quarter of the rays. **S**, one entry for each cell and side of a surface, only if R misses the limit in the hall.
2. **P, for level c:** one ray at a quarter of the pixels, with the cache behind it and the least reuse between pixels that the sources call necessary. Its rays are measured with compute and with hardware.

The limit is that of the proposed REQ-RND-143 for all of them: 10 % in 30 frames and 5 % in 120, in all three scenes, for at most 3 ms on the M5.

**Not known:** the RTX 2080 SUPER for sections 5 and 6; any phone; how layers add up when many lamps move at once; when a layer can go into the rested light without a step.
