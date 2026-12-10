# Ray queries and the study programs on an NVIDIA GeForce RTX 2080 Super

Measured on 2026-12-10 for issue #184. The programs are those of the study of rays and indirect light ([study](../../research/study-rays-and-indirect-light.md), issue #178), from the branch `study/178-ray-programs`. Nothing in them was tuned for this card. The numbers of the Apple M5 come from the study.

## Answers

1. **Does `wgpu` expose ray queries on this card?** Yes with Vulkan: the adapter reports `EXPERIMENTAL_RAY_QUERY`, and a device with it can be made. The OpenGL adapter of the same card does not report it, and asking for it fails with `UnsupportedFeature`. DirectX 12 is not there: the machine runs Linux.
2. **Do the structures work?** Yes. The fault of Metal ([#9215](https://github.com/gfx-rs/wgpu/issues/9215)) is not there: structures built in two submissions without a wait are right in 20 of 20 runs, for a wall of 2 triangles and for Sponza. The shader can reject hits, and the candidates have the right distance and place.
3. **Do the rays find the right triangle?** Yes: 0 of 1,500 pixels differ from a search over all 3.7 million triangles on the CPU, in each of five runs.
4. **How fast are they?** One bounce in a random direction takes 3.1 ms, and the bounce with a shadow ray at its end 4.2 ms. The software tree of the engine takes 13.9 ms and 24.0 ms for the same rays. The hardware is 4.5 to 5.7 times as fast for these rays (on the M5: 4.5 to 5.5).
5. **What do the structures of Sponza cost?** Building them takes 49 to 54 ms on the GPU. The whole program takes 751 MiB of the card; at most about 530 MiB of that are the structures, their scratch memory and the driver's own share (see [Memory](#memory)).
6. **Time of indirect light.** ReSTIR GI with SVGF from a quarter of the pixels adds 4.8 to 4.9 ms to a frame of Sponza, and 3.7 ms in the room. From all pixels it adds 19.5 to 20.2 ms in Sponza.

## Machine

| | |
|---|---|
| GPU | NVIDIA GeForce RTX 2080 Super, 8192 MiB, driver 615.78.08 (Vulkan driver version 615.78.8.0, Vulkan 1.4.351) |
| Backend | Vulkan, `WGPU_BACKEND=vulkan` |
| `wgpu` | 30.0.2, pinned by the programs |
| CPU | Intel Core i7-9700K, 8 cores |
| RAM | 16 GB |
| Operating system | Omarchy (Arch Linux), kernel 7.2.15-4, Wayland with Hyprland 0.56.2 |
| Power | Desktop machine on mains power, power profile `performance`, CPU governor `powersave` of `intel_pstate` |
| Rust | `rustc 1.100.1 (20ddd0171 2026-11-25)`, `--release` |
| Programs | `study/178-ray-programs` at `24d9aae`, built in a target directory outside the repository |
| Scene | Intel Sponza, base scene (`NewSponza_Main_glTF_003.gltf`), 3,747,018 triangles in 115 meshes, without textures |

### What else used the GPU

Before and during each run, `nvidia-smi` listed the processes on the GPU every 0.3 s, and logged load, memory, temperature and clock every 0.1 s.

- The desktop: Hyprland, quickshell, Xwayland, and the GPU processes of 1Password and Chromium. Before the runs they and the demo below held 939 MiB of the card.
- `physics-demo` of another session, started about 20 hours before and not stopped by it, with 221 MiB. It used 0% to 5% of the GPU's cores by `nvidia-smi pmon`. The load of the GPU before the runs was 17% to 19%, where it was 0% in the earlier measurements of this card. It was not stopped, because it is not ours.
- No other process came to the GPU during any run. No series had to be repeated.
- The CPU was not idle: other sessions were building code, with a load average of 4.8 to 8.8. This touches the times that are taken by the clock: the building of the software tree on the CPU and the frames of `rtstudy`. The times of `rtprobe` and `swprobe` are the GPU's own stamps.

## Method

- Each program was run once to warm up, and then three times. The tables give the median of the three runs, with the lowest and the highest in brackets. The warm-up runs are in the folders too, and agree with the others.
- `rtprobe` and `swprobe` time each pass alone with the GPU's stamps, 60 and 40 times in a run, and print the median and the 95th percentile. The tables use that median.
- `rtstudy` sends 20 frames, then 240 frames without a pause and takes the time by the clock, three times in a run, and keeps the best. It prints the time of a frame and how much longer it is than the frame without indirect light.
- `rtprobe` was run a fourth time to log the memory of its process.

## rtfacts: what the device answers

Two runs with Vulkan, with the same answers. `rtfacts/` has the output.

| Question | Answer |
|---|---|
| Ray queries reported | Yes, `NVIDIA GeForce RTX 2080 SUPER Vulkan; ray query reported: true` |
| Wall of 2 triangles: one call, two submissions without a wait, two submissions with a wait | 20, 20 and 20 of 20 runs see all 11,008 pixels |
| Sponza: the same three ways | 20, 20 and 20 of 20 runs see all 36,864 pixels |
| Nothing confirmed by the shader | 0 pixels hit, 0 expected |
| Everything confirmed | 11,008 hit, 11,008 expected |
| Confirmed where the first barycentric is above 0.5 | 2,774 hit, 2,774 expected |
| The ray forces opaque | 11,008 hit, 11,008 expected |
| Wrong distances or candidates | 0 in each case |

On the M5 the two submissions without a wait gave 0 of 20 right. Here they are right.

The other backends:

| Backend | What happens |
|---|---|
| `WGPU_BACKEND=dx12` | No adapter: `NotFound { ..., requested_backends: Backends(DX12), supported_backends: Backends(VULKAN \| GL), ... }`. `wgpu` on Linux has no DirectX 12 |
| `WGPU_BACKEND=gl` | The adapter `NVIDIA GeForce RTX 2080 SUPER/PCIe/SSE2 Gl` reports no ray queries. `request_device` fails with `RequestDeviceError { inner: Core(UnsupportedFeature(Features { features_wgpu: FeaturesWGPU(EXPERIMENTAL_RAY_QUERY), ... })) }` |

## rtprobe and swprobe: rays

1920×1080, one ray for each pixel, from the first camera of Sponza. In ms, median of three runs (lowest–highest). The GPU's stamps.

| | H: ray queries | S: software, all triangles | S′: software, simplified to 1.1 million | H on the M5 | S on the M5 |
|---|---|---|---|---|---|
| First hit from the camera | 1.57 (1.57–1.57) | 3.50 (3.50–3.51) | 2.48 (2.48–2.48) | 2.7 | 6.9 |
| Shadow ray to the sun | 1.00 (1.00–1.00) | 1.75 (1.52–1.76) | 1.30 (1.30–1.30) | 2.1 | 3.8 |
| One bounce in a random direction | 3.09 (3.08–3.09) | 13.85 (13.84–13.86) | 11.60 (11.58–11.62) | 3.9 | 21.4 |
| The bounce and a shadow ray at its end | 4.24 (4.23–4.24) | 23.97 (23.85–24.09) | 20.30 (20.25–20.30) | 7.5 | 33.5 |
| Building the structure | 49 ms (49–49) on the GPU, the list of objects 0.25 ms | 4.7 s (4.6–4.8) on the CPU | 1.3 s (1.3–1.4) on the CPU | 0.11 s | 1.7 s |
| Memory | see [Memory](#memory) | 363 MB | 108 MB | not known | 363 MB |

- Against the CPU: 0 of 1,500 pixels differ, in all five runs (warm-up, three runs, the run for memory).
- The hardware is 2.2 times as fast for the first hit, 1.8 times for the shadow ray, 4.5 times for the bounce and 5.7 times for the bounce with a shadow ray. On the M5 the last two are 5.5 and 4.5.
- The simplified copy saves the software way 16% of the bounce, as on the M5 (a tenth).
- The shadow ray of `rtprobe` has a 95th percentile of 12.2 ms in every run, where its median is 1.00 ms. A few of the 60 passes are slow. The cause is not known. The other passes have a 95th percentile within 0.8 ms of their median.
- The software tree is built on the CPU, which is older here than the M5 and was shared with other builds (load average up to 8.8). 4.7 s against 1.7 s says little about the engine.
- The fourth run of `rtprobe` (for memory) gave the same within 0.15 ms: first hit 1.71 ms, BLAS 52 ms.

## Memory

Measured with `nvidia-smi --query-compute-apps` during the fourth run of `rtprobe`, and with the total of the card every 0.1 s:

| | MiB |
|---|---|
| The card before the start (desktop and the demo of the other session) | 939 |
| The card while `rtprobe` runs | 1690 to 1694 |
| The process `rtprobe` | 751 |
| Of that, buffers of the program itself: the triangles (135 MB), two buffers of pixels (66 MB and 33 MB) | about 224 |
| The rest: the structures, their scratch memory, the shader's bindings and the driver's own share | at most about 527 |

The structures are not given alone: `wgpu` does not report their size, and the program does not ask. A small run of `rtfacts` with a wall of 2 triangles held 237 MiB in the one sample that was taken. If that is the share of the driver and `wgpu`, the structures of Sponza with their scratch memory take about 290 MiB. That is a guess, and the bound of 527 MiB is what was measured. The issue expected about 1 GB for the triangles; the whole process stays below that.

## rtstudy: time of a frame

1920×1080, paths of one bounce. How much longer a frame takes than the frame without indirect light, in ms, median of three runs (lowest–highest). By the clock. `rtstudy/` has the output.

| | Sponza, all pixels | Sponza, a quarter of the pixels | Room, a quarter of the pixels | M5: Sponza, all | M5: Sponza, a quarter | M5: room |
|---|---|---|---|---|---|---|
| 1 + A: paths alone | 4.18 (4.13–4.22) and 3.74 (3.64–3.90) | 1.08 (1.07–1.19) and 1.07 (0.53–1.14) | 0.19 (0.18–0.21) | 6.6 to 8.2 | 2.0 to 2.6 | 1.5 |
| 1 + B: average over time | 5.01 (4.84–5.02) and 4.55 (4.44–4.58) | 1.30 (1.23–1.32) and 1.22 (0.70–1.23) | 0.45 (0.44–0.45) | 9.5 to 11.8 | 2.9 to 3.7 | 2.2 |
| 1 + C: SVGF | 17.37 (17.21–17.44) and 16.89 (16.84–16.91) | 4.35 (4.24–4.35) and 4.26 (3.79–4.27) | 3.43 (3.42–3.48) | 28.0 to 34.7 | 8.6 to 9.9 | 7.6 |
| 2 + A: ReSTIR GI alone | 6.90 (6.75–6.92) and 6.37 (6.32–6.42) | 1.62 (1.53–1.91) and 1.54 (1.00–1.54) | 0.42 (0.38–0.91) | 14.2 to 15.4 | 4.7 to 5.1 | 2.8 |
| 2 + C: ReSTIR GI and SVGF | 20.18 (19.87–20.19) and 19.54 (19.47–19.87) | 4.86 (4.77–5.06) and 4.77 (4.24–4.78) | 3.71 (3.68–3.78) | 36.3 to 42.8 | 10.7 to 12.1 | 9.4 |
| Probes, settled | 0.61 (0.45–0.71) and 0.58 (0.51–0.58) | 0.19 (0.11–0.42) and 0.22 (-0.31–0.24) | 0.20 (0.17–0.22) | not in the study | | |

The two values for Sponza are its first and its third camera. The frame without indirect light takes 3.9 to 4.2 ms with all pixels and 2.8 to 3.1 ms with a quarter in Sponza, and 1.4 and 1.1 ms in the room.

- The card is 1.6 to 2.5 times as fast as the M5 in each line of Sponza, and 2.2 to 7.9 times in the room, where the times are small. The weight is the same as on the M5: SVGF costs about three times as much as the paths.
- The third camera at a quarter of the pixels has an unsteady base. Its frame without indirect light took 3.09 ms in some measurements and 3.6 to 4.9 ms in others, in each run. Each run measures that frame twice, once as the base and once as the first line of the table. Run 2 took the slow time as its base, and gives the lowest values of that column (0.53, 0.70, 1.00, 3.79 and 4.24 ms). The frames with indirect light differ by at most 0.1 ms between the runs (for example 7.84 to 7.86 ms for ReSTIR GI and SVGF). The medians are from runs 1 and 3, which agree. The cause is not known. A guess: so light a frame does not keep the card at its highest clock.
- From all pixels in the room, SVGF adds 13.8 ms and ReSTIR GI with SVGF 15.9 ms. The study has no such number for the M5.
- During the runs: load up to 100%, up to 76 °C, clock up to 1980 MHz, the card up to 2496 MiB (Sponza) and 1984 MiB (room) with the desktop.

## How the programs were built

`rtfacts`, `rtprobe` and `swprobe` were built as they are on the branch.

`rtstudy` does not build as it is on the branch:

```text
error: couldn't find file `/Users/gpan/Developer/Projects/vibe-game-engine-178/tools/reference/src/flip.rs`
 --> src/main.rs:7:1
  |
7 | mod flip;
  | ^^^^^^^^^
```

Its `#[path]` names the file on the machine where it was written. The same file is in the branch, at `tools/reference/src/flip.rs`. For these runs `rtstudy` was built from a copy outside the repository in which only that one path was changed to the file of the branch. Nothing that is measured changed. The branch itself was not changed.

## What was not done

| What | Why |
|---|---|
| DirectX 12 | The machine runs Linux, and `wgpu` has no DirectX 12 there |
| The size of the structures alone | `wgpu` does not report it, and the program does not ask; see [Memory](#memory) |
| A GPU with nothing else on it | The desktop could not be closed, and a demo of another session ran the whole time |
| An idle CPU | Other sessions were building code |
