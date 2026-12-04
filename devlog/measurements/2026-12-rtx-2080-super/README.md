# The renderer on an NVIDIA GeForce RTX 2080 Super

Measured on 2026-12-04 for issue #161. Nothing was repaired or tuned. The machine runs Linux, so the only API is Vulkan.

Intel Sponza did not run then. It was measured later on the same day for issue #170, after the textures were compressed (#176). The answers below include it, and the section [Sponza](#sponza-with-compressed-textures) has the numbers. Everything else is from the first measurement.

## Answers

1. **Deferred or forward?** Deferred is a little faster or equal in the four scenes that could be measured: +1.9% in `objects-2500`, +2.3% in `objects-10000`, +0.5% in `lights-64` and +2.0% in `lights-1024` (medians of nine runs). The runs differ from each other by more than that, so only this is sure: deferred is not slower by 5%. In Sponza, deferred is 10.6% faster (medians of three runs), and each deferred run is faster than each forward run.
2. **Does deferred stay the default by the rule?** Yes, with Vulkan, the only API that was measured. Deferred is at least as fast as forward in Sponza, and not slower in any other scene. Sponza was measured with a later commit than the other scenes.
3. **The three slowest passes in Sponza?** With deferred lighting `opaque` (3.1 ms), `shadows` (1.9 ms) and `transparent` (1.2 ms), but `opaque` and `transparent` differ much between the runs. On the M5 they are `shadows`, `opaque` and `gbuffer`. In the other scenes the slowest are `ssr`, `shadows` and `hiz_generate`, each about 1 ms; `opaque` joins them in the scenes with lights and with forward lighting.
4. **Is the picture as right as on the M5?** Yes, in all twelve scenes: no brightness or mean difference is more than 0.5 percentage points away from the M5. The compressed textures miss a limit of REQ-RND-025 by a little, in one picture (issue #181).
5. **Vulkan or DirectX 12?** Not measured: the machine has no Windows.
6. **Does the base scene of Sponza fit into 8 GB?** Yes, since the textures are compressed. The highest use is 3437 MiB, of which the desktop held 701 MiB before the start. That leaves about 2.7 GiB for the engine, and REQ-RND-025 allows 4 GiB. Without compression, the engine stopped with `Out of Memory` (issue #163).
7. **Ray queries?** Yes with Vulkan: the adapter reports `EXPERIMENTAL_RAY_QUERY` and `EXPERIMENTAL_RAY_HIT_VERTEX_RETURN`. The OpenGL adapter of the same card reports neither.

## Machine

| | |
|---|---|
| Commit | `68e11d2` of `develop`, for every step |
| GPU | NVIDIA GeForce RTX 2080 Super, 8192 MiB, driver 615.78.08 |
| CPU | Intel Core i7-9700K, 8 cores |
| RAM | 16 GB |
| Operating system | Omarchy (Arch Linux), Wayland with Hyprland 0.56.2 |
| Kernel | 7.2.15-1 for steps 2, 3 and 6. 7.2.15-4 for steps 4 and 5: the machine was updated and started again in between |
| Display | 1920×1080 at 60 Hz, and one virtual output of 2560×1440 for remote access. The benchmark draws without a window |
| Power | Desktop machine on mains power, power profile `performance`, CPU governor `powersave` of `intel_pstate` |
| Rust | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| `wgpu` | 30.0.2 |
| Blender | 5.2.5 LTS |

The desktop could not be closed. Before the runs it held 680 to 720 MiB of the card's memory, with a load of 0%.

```text
| NVIDIA-SMI 615.78.08              KMD Version: 615.78.08     CUDA UMD Version: 13.4     |
|   0  NVIDIA GeForce RTX 2080 ...    Off |   00000000:01:00.0  On |                  N/A |
|  0%   48C    P8             21W /  250W |     807MiB /   8192MiB |      0%      Default |
|    0   N/A  N/A            1308      G   Hyprland                                180MiB |
|    0   N/A  N/A            1388      G   quickshell                              428MiB |
|    0   N/A  N/A            1407      G   Xwayland                                  3MiB |
```

## Speed

Vulkan, 1920×1080. Median of three runs, with the lowest and the highest in brackets. Deferred and forward were run in turn.

| Scene | Deferred FPS | Deferred slowest 1% | Forward FPS | Forward slowest 1% | Deferred against forward |
|---|---|---|---|---|---|
| `sponza` | did not run with this commit, see [Sponza](#sponza-with-compressed-textures) | | | | |
| `objects-2500` | 204 (203–205) | 168 (166–170) | 200 (198–200) | 156 (144–163) | +2.3% |
| `objects-10000` | 162 (160–165) | 136 (134–136) | 157 (156–158) | 131 (131–133) | +3.0% |
| `lights-64` | 188 (186–189) | 151 (150–152) | 184 (183–185) | 149 (147–151) | +2.4% |
| `lights-1024` | 174 (173–174) | 145 (127–146) | 170 (169–170) | 142 (142–144) | +2.3% |

- The first six runs asked for all scenes. Each stopped with `Out of Memory` in Sponza, the first scene, and wrote no report. The six reports in `benchmark/` are from six more runs that named the other four scenes.
- The field `gpu` of every report is `NVIDIA GeForce RTX 2080 SUPER, vulkan, NVIDIA 615.78.08`.
- During the six runs (`gpu-log-vulkan.csv`): clock up to 1980 MHz, 51 to 68 °C, load up to 75%, memory up to 1465 MiB.
- The load of the GPU stayed below 100%. A guess: the CPU or the wait after each frame limits these scenes, and not the card.

### The measurement was repeated

The same four scenes were measured two more times on the same day (issue #166), about 80 minutes after the machine was started again, with kernel 7.2.15-4. The engine is the same: the commit `d7100d1` in the names of these reports adds only this folder to `68e11d2`. The table above is the first set.

FPS, median of three runs, with the lowest and the highest in brackets:

| Scene | First: deferred | forward | | Second: deferred | forward | | Third: deferred | forward | | All nine runs |
|---|---|---|---|---|---|---|---|---|---|---|
| `objects-2500` | 204 (203–205) | 200 (198–200) | +2.3% | 216 (169–217) | 208 (157–212) | +3.6% | 208 (203–211) | 208 (201–212) | +0.2% | +1.9% |
| `objects-10000` | 162 (160–165) | 157 (156–158) | +3.0% | 179 (128–180) | 172 (115–172) | +4.3% | 175 (162–178) | 167 (161–168) | +4.7% | +2.3% |
| `lights-64` | 188 (186–189) | 184 (183–185) | +2.4% | 197 (155–203) | 195 (150–196) | +1.0% | 197 (194–198) | 195 (193–195) | +1.3% | +0.5% |
| `lights-1024` | 174 (173–174) | 170 (169–170) | +2.3% | 187 (142–190) | 182 (135–184) | +3.1% | 184 (182–188) | 178 (178–178) | +3.4% | +2.0% |

- The later sets are up to 11% faster than the first one. The cause is not known. Between them the machine was started again, with another kernel, after more than three weeks without a restart.
- The third run of the second set is 22% to 33% slower than its other two runs, in every scene and with both kinds of lighting. Something else used the machine for about 45 s; what it was is not known. It is not left out.
- Within a set, runs of the same kind differ by up to 10% without that run, and by up to 33% with it. The lead of deferred, 0.2% to 4.7% in a set, is smaller than that.
- In 33 of the 36 pairs of runs next to each other, deferred is at least as fast as forward. The three others are in the third set: twice in `objects-2500`, once in `lights-64`.
- No virtual machine was running during the second and third set. For the first set this was not checked.
- `gpu-log-vulkan-repeat-1.csv` and `-2.csv`: up to 68 °C, load up to 84%, memory up to 1377 MiB.

The reports are in `benchmark-repeat-1/` and `benchmark-repeat-2/`.

## Passes of Sponza

They are in the section [Sponza](#sponza-with-compressed-textures).

For the two heaviest of the other scenes, in ms, median of three runs. Each pass is measured alone:

| Pass | `objects-10000` deferred | `objects-10000` forward | `lights-1024` deferred | `lights-1024` forward |
|---|---|---|---|---|
| `shadows` | 1.24 | 1.22 | 0.92 | 0.93 |
| `ssr` | 1.10 | 1.09 | 1.13 | 1.12 |
| `hiz_generate` | 0.84 | 0.83 | 0.81 | 0.81 |
| `opaque` | 0.76 | 2.50 | 0.93 | 1.23 |
| `indirect_light` | 0.67 | 0.67 | 0.80 | 0.81 |
| `gbuffer` | 0.62 | 0.52 | 0.46 | 0.33 |
| `ssao` | 0.56 | 0.78 | 0.55 | 0.55 |
| `taa` | 0.51 | 0.51 | 0.51 | 0.51 |
| `bloom` | 0.46 | 0.45 | 0.45 | 0.45 |

## Pictures

Brightness and mean difference against the path tracer, next to the M5. `reference.md` has all columns.

| Scene | Brightness | M5 | Mean difference | M5 |
|---|---|---|---|---|
| furnace-metal | 99.9% | 99.9% | 0.3% | 0.3% |
| furnace-plastic | 100.0% | 100.0% | 0.1% | 0.1% |
| sun-metal | 101.5% | 101.7% | 3.2% | 2.7% |
| sun-plastic | 100.4% | 100.6% | 0.6% | 0.7% |
| point-light | 100.8% | 100.7% | 1.2% | 1.2% |
| occlusion-corner | 102.5% | 102.5% | 2.5% | 2.6% |
| occlusion-thin | 100.2% | 100.2% | 2.0% | 2.0% |
| occlusion-objects | 102.0% | 102.0% | 2.1% | 2.1% |
| The four scenes with Sponza | see [Sponza](#sponza-with-compressed-textures) | | | |

- No difference is more than 0.5 percentage points. The largest is the mean difference of `sun-metal`, 0.5 points as printed.
- The check of the path tracer with known answers passed, with Blender 5.2.5.
- The run of all scenes stopped with `Out of Memory` at the first scene with Sponza, at 7510 MiB, and wrote no report. `reference.md` is from a second run that named the eight other scenes.

## Tests

`VIBE_REQUIRE_GPU=1 cargo test -p vibe-engine --test render_features` with Vulkan: 108 passed, 0 failed, in 36 s. The output is `tests-vulkan.txt`.

## Window

`all-features-demo` was started with `RUST_LOG=info` and ran for about 30 s. It opened a window of 1600×900, which the window manager made 1014×1106, and its output has no warning and no error.

In that run nothing was looked at. The screen of the machine was locked, the work was done from another machine, and a picture of the screen showed only the lock.

In a second run, a person watched the window. The demo ran and drew as it should. Its output had the line `ERROR vibe_engine::render::setup] Surface error: Timeout` 25 times in 38 s, at first a few seconds apart and then once per second (issue #165). The lines appeared while the window was on another workspace than the one that was shown, after it had been moved there. While the window was shown, there was no such line.

The window was not resized or minimised.

## Sponza with compressed textures

Measured on 2026-12-04 for issue #170, with the commit `26b978d` of `develop`, kernel 7.2.15-4 and the driver 615.78.08. The rest of the machine is the same. Before the runs the desktop held about 700 MiB of the card, with a load of 0%. A server for remote access (VNC) was running. The files are in `sponza/`.

### Speed

Vulkan, 1920×1080, `block_compression`, which is the default. Three runs each, in turn:

| | Run 1 | Run 2 | Run 3 | Median | M5 |
|---|---|---|---|---|---|
| Deferred, FPS | 182 | 192 | 185 | 185 | 88, 83 |
| Deferred, slowest 1% | 87 | 147 | 88 | 88 | 70, 68 |
| Forward, FPS | 168 | 146 | 168 | 168 | 68, 67 |
| Forward, slowest 1% | 129 | 68 | 139 | 129 | 56, 56 |

- The numbers of the M5 are from issue #161, with the engine at `3d02491` and uncompressed textures.
- The slowest 1% differs by a factor of up to 2 between runs of the same kind. Its median is lower with deferred than with forward. The cause is not known, and three runs are too few to say which one is better there.
- Up to 63 °C, and a load of up to 83%.

### Passes

In ms, median of the three runs. Each pass is measured alone:

| Pass | Deferred | Forward | M5 deferred | M5 forward |
|---|---|---|---|---|
| `opaque` | 3.09 | 2.07 | 3.46 | 6.46 |
| `shadows` | 1.91 | 1.86 | 4.37 | 4.36 |
| `transparent` | 1.23 | 0.55 | 1.32 | 1.34 |
| `ssr` | 1.10 | 0.94 | 1.12 | 1.15 |
| `gbuffer` | 0.86 | 0.73 | 2.57 | 2.57 |
| `ssao` | 0.86 | 0.66 | 1.57 | 1.55 |
| `hiz_generate` | 0.74 | 0.74 | 0.71 | 0.72 |
| `taa` | 0.52 | 0.52 | 1.29 | 1.28 |
| `bloom` | 0.44 | 0.43 | 0.57 | 0.60 |
| `tonemap` | 0.17 | 0.17 | 0.33 | 0.31 |

With deferred lighting, `opaque` took 3.09, 1.19 and 3.31 ms in the three runs, and `transparent` 1.23, 0.55 and 1.32 ms. So the order of the passes is not sure. With forward lighting, the runs differ by at most 0.12 ms in each pass of the table.

### Memory and loading

| | First start | Second start | The six runs |
|---|---|---|---|
| Highest memory of the card, with the desktop | 3437 MiB | 3289 MiB | 3289 MiB |
| Before the start | 701 MiB | 691 MiB | 691 MiB |
| Textures of materials | 1678 MB | 1678 MB | 1678 MB |
| Loading | 21.5 s | 2.3 s | 2.0 to 2.2 s |
| Of that, textures | 20.09 s | 1.27 s | 0.85 to 1.00 s |
| FPS, deferred | 188 | 175 | see above |

- REQ-RND-025, criterion 2: the scene is drawn with the desktop in use, and the engine needs about 2.7 GiB. 4 GiB are allowed.
- The limits for the time of loading are for an Apple M5. Here, the first start takes 19.2 s longer than the second one, and reading the textures takes 0.85 to 1.27 s at a later start.

### Pictures

Against the path tracer (Blender 5.2.5), next to the M5. `sponza/reference.md` has all columns:

| Scene | Brightness | M5 | Mean difference | M5 | FLIP | M5 |
|---|---|---|---|---|---|---|
| sponza-sun | 100.7% | 100.8% | 5.7% | 5.9% | 0.0185 | 0.0188 |
| sponza-full | 106.7% | 106.7% | 16.3% | 16.3% | 0.2849 | 0.2854 |
| occlusion-sponza | 103.9% | 103.9% | 5.6% | 5.6% | 0.1187 | 0.1182 |
| occlusion-unseen | 104.8% | 104.7% | 6.0% | 6.0% | 0.1255 | 0.1249 |

No difference is more than 0.5 percentage points. `pictures/` has `sponza-full.png` and `sponza-sun.png`: the path tracer, the engine, and the difference, from top to bottom.

### Quality of the compressed textures

`vibe-reference textures`, three runs with the same numbers. The first run is `sponza/textures.md`. Only the textures of Sponza were measured, without the two materials of ambientCG:

| | `block_compression` | `texture-compressor` | Limits |
|---|---|---|---|
| Colours, average and worst | 47.98 and 40.13 dB | 48.05 and 39.46 dB | 45 and 37 dB |
| Normals, average and worst | 1.68° and 3.51° | 1.56° and 3.24° | 2° and 4° |
| Roughness, average and worst | 42.25 and 38.34 dB | 43.09 and 39.14 dB | 42 and 38 dB |
| sponza-full, mean difference and FLIP | 0.80% and 0.0186 | 0.78% and 0.0185 | 1% and 0.02 |
| From the unseen place, mean difference and FLIP | **1.01% and 0.0201, not met** | 0.97% and 0.0199 | 1% and 0.02 |

- The default encoder misses criterion 6 of REQ-RND-025 by a little, in one of two pictures: issue #181.
- Whether the GPU compressed every texture itself is not known. `vibe-reference` and `vibe-benchmark` do not print the log of the engine, also not with `RUST_LOG=info`, so a message about it would not be seen.

### Credits

The scene is Intel Sponza, by Frank Meinl and Anton Kaplanyan, 2022, [Intel Sample Library](https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-processing-research/samples.html), under CC BY 4.0. The pictures show it with our own sun and sky.

## What was not done

| What | Why |
|---|---|
| DirectX 12, and question 5 | The machine has no Windows |
| Step 5: resize and minimise, and a check for flicker and wrong colours | The first run had a locked screen. The second run was watched, but only that the demo runs was reported |
| `pictures/` | Only the two pictures of Sponza. There is none of the window, and no test failed |
| One kernel for all steps | The machine was updated and started again after step 3. The driver of NVIDIA did not change |
| A machine with nothing else on the GPU | The desktop could not be closed |

`gpu-log-vulkan-sponza.csv` is the log of the six runs that stopped in Sponza, before the textures were compressed.

## Defects

- #163: Intel Sponza does not fit into a GPU with 8 GB, and the engine stops with a panic. Closed by #176.
- #165: a windowed game logs `Surface error: Timeout` about once per second while its window is on a workspace that is not shown.
- #181: the compressed textures miss the picture limit of REQ-RND-025 by a little on this card.
