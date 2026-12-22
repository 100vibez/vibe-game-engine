# ADR-0009: Rays have two back ends, and indirect light is gathered at the pixel and denoised

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Serves | REQ-RND-020, REQ-RND-027, REQ-RND-028 |

## Context

Indirect light is measured by a grid of probes, with rays that compute shaders cast through a simplified copy of the scene. The picture of Sponza differs from the path tracer by 16.3%, which is the largest difference of the renderer. Small shadows of indirect light are missing, and objects that move neither block nor reflect it. ADR-0006 lists the technique as chosen without a comparison, and ADR-0007 puts its study first.

The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-rays-and-indirect-light.md) has the sources, the candidates and the measurements. The ray foundation was built in ADR-0170 and accepted with PR #1265; gathering and denoising remain in the study.

## Options considered

### How rays are cast

1. **The tree of boxes in compute shaders, as today.** It runs everywhere. A ray in a random direction for each pixel of 1920×1080 takes 19 to 21 ms in Sponza on an Apple M5, and the tree takes 0.5 to 1.7 s to build on the CPU.
2. **Ray queries of the device.** 3.9 ms for the same rays, 0.11 s to build, and objects can move for 0.5 ms in a frame. Experimental in `wgpu` 30: it needs `unsafe`, its interface can change, structures cannot be updated, and one fault of Metal was reproduced (`wgpu` issue 9215). The web does not have it.
3. **Both, behind one interface.** The code for light is written once. Two back ends have to give the same answers.
4. **Distance fields** (Wright et al., SIGGRAPH 2022). Not compared: they need a tool for each mesh, and cannot see thin walls and skinned meshes.

### How indirect light is gathered

1. **Probes in a grid, as today.** Cheap and calm. 17% to 19% away from the reference in Sponza.
2. **A path from each pixel, and a denoiser.** 12% with the published denoiser, and it loses 7% to 14% of the light.
3. **Paths that are reused over time and from neighbours (ReSTIR GI), and a denoiser.** 5% to 8%, also from a quarter of the pixels. It follows a change of light slowly, as measured.
4. **Probes on the screen,** as Wright et al. (SIGGRAPH 2022) and GI-1.0. Not compared. They are the fastest published answer.

### How the noise is removed

1. **SVGF as published.** Open and measured. It takes 6 to 7 ms at a quarter of the pixels in the study program, which is more than everything else together.
2. **NRD of NVIDIA.** What most games ship. Its license forbids use that would put it under an open source license.
3. **A denoiser of the vendor** (DLSS Ray Reconstruction, FSR Ray Regeneration, MetalFX). Each runs on the hardware of one vendor, and `wgpu` reaches none of them.
4. **Our own, in WGSL, behind an interface,** which starts from option 1.

## Decision

The maintainer accepted option 3 for rays with PR #1265. The study proposed option 3 for gathering with option 1 kept, and option 4 for noise. Those two decisions remain open as recorded below.

**Open again since 2026-12-05** for the gathering and the noise: the maintainer rejected the pictures, and a second round of the study runs (its section 9). The part about rays is not affected.

- **One interface for rays.** Ray queries are the default where the device reports them and a check at the start finds a known triangle. The tree of boxes is the default everywhere else, and the fallback when the check fails. A setting can force either. The experimental feature of `wgpu` stays inside one module.
- **Indirect light is a setting with three values:** off, probes, rays. `Probes` is what the engine has today and what the base level uses. With `Rays`, a quarter of the pixels cast one path each, the paths are reused as in ReSTIR GI, and the probes give the light of further bounces.
- **The denoiser is a part that can be replaced.** The first one is SVGF. Each later one has to be better in the measurements of the study, on the views that are not used for tuning as well.
- **Probes on the screen are compared** before more work goes into the denoiser, if the limit for time or for motion of REQ-RND-028 is still missed after the first version.

## Consequences

- `Rays` is the first feature that is better on some hardware than on other. The picture at the base level stays as it is today.
- The engine asks for an experimental feature of `wgpu`. An update of `wgpu` can need work in that module.
- Two back ends for rays are tested against each other in each test of rays.
- On Metal, the structures of the meshes and the list of objects are built in one call, until the fault of `wgpu` is corrected.
- Skinned meshes are not part of the rays yet.
- The denoiser is the largest open part: the published one is too slow, and the lag after a change of light is not solved by any candidate as measured.
- Reflections and many lights can use the same rays and the same denoiser. Each gets its own study.
- The limits were measured on one machine. The RTX 2080 Super follows in issue #184.
