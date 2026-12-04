# The renderer on an NVIDIA GeForce RTX 2080 Super

Measured on 2026-12-04 for issue #161. Nothing was repaired or tuned. The machine runs Linux, so the only API is Vulkan.

## Answers

1. **Deferred or forward?** Deferred is faster in all four scenes that could be measured, by 2.3% to 3.0%: `objects-2500` +2.3%, `objects-10000` +3.0%, `lights-64` +2.4%, `lights-1024` +2.3% (medians of three runs). Sponza could not be measured.
2. **Does deferred stay the default by the rule?** The rule cannot be applied completely. Its second part holds: deferred is not slower in any other scene. Its first part needs Sponza, which does not run on this card (issue #163).
3. **The three slowest passes in Sponza?** Not measured, because Sponza does not run. In the other scenes the slowest are `ssr`, `shadows` and `hiz_generate`, each about 1 ms; `opaque` joins them in the scenes with lights and with forward lighting.
4. **Is the picture as right as on the M5?** Yes, in the eight scenes without Sponza: no number is more than 0.5 percentage points away from the M5. The four scenes with Sponza could not be drawn.
5. **Vulkan or DirectX 12?** Not measured: the machine has no Windows.
6. **Does the base scene of Sponza fit into 8 GB?** No, not on this machine as it was: the engine stops with `Out of Memory` while it loads the textures. The highest use that was seen is 7510 MiB of 8192 MiB, of which the desktop held about 700 MiB. Whether it fits with nothing else on the card is not known.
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
| `sponza` | did not run | | did not run | | |
| `objects-2500` | 204 (203–205) | 168 (166–170) | 200 (198–200) | 156 (144–163) | +2.3% |
| `objects-10000` | 162 (160–165) | 136 (134–136) | 157 (156–158) | 131 (131–133) | +3.0% |
| `lights-64` | 188 (186–189) | 151 (150–152) | 184 (183–185) | 149 (147–151) | +2.4% |
| `lights-1024` | 174 (173–174) | 145 (127–146) | 170 (169–170) | 142 (142–144) | +2.3% |

- The first six runs asked for all scenes. Each stopped with `Out of Memory` in Sponza, the first scene, and wrote no report. The six reports in `benchmark/` are from six more runs that named the other four scenes.
- The field `gpu` of every report is `NVIDIA GeForce RTX 2080 SUPER, vulkan, NVIDIA 615.78.08`.
- During the six runs (`gpu-log-vulkan.csv`): clock up to 1980 MHz, 51 to 68 °C, load up to 75%, memory up to 1465 MiB.
- The load of the GPU stayed below 100%. A guess: the CPU or the wait after each frame limits these scenes, and not the card.

## Passes of Sponza

Not measured: Sponza does not run. The numbers of the M5 have nothing to stand next to.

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
| sponza-sun, sponza-full, occlusion-sponza, occlusion-unseen | did not run | | | |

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

## What was not done

| What | Why |
|---|---|
| DirectX 12, and question 5 | The machine has no Windows |
| Speed and passes of Sponza, and the four pictures with Sponza | `Out of Memory`, issue #163 |
| Step 5: resize and minimise, and a check for flicker and wrong colours | The first run had a locked screen. The second run was watched, but only that the demo runs was reported |
| `pictures/` | There is no picture of Sponza, none of the window, and no test failed |
| One kernel for all steps | The machine was updated and started again after step 3. The driver of NVIDIA did not change |
| A machine with nothing else on the GPU | The desktop could not be closed |

`gpu-log-vulkan-sponza.csv` is the log of the six runs that stopped in Sponza.

## Defects

- #163: Intel Sponza does not fit into a GPU with 8 GB, and the engine stops with a panic.
- #165: a windowed game logs `Surface error: Timeout` about once per second while its window is on a workspace that is not shown.
