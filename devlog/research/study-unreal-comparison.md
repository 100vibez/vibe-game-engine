# Study: A Comparison with Unreal Engine 5 Without a Person

| Field | Value |
|---|---|
| State | First step done: it is possible. The comparison itself is proposed, see below |
| Started | 2026-12-04, issue #162 |
| Rule | [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |
| Version | Unreal Engine 5.9.0 preview-2, the build for Linux from Epic |
| Machine | The one of the [measurement on the RTX 2080 Super](../measurements/2026-12-rtx-2080-super/README.md), with 16 GB of RAM |

## Question

Can Unreal draw and measure our reference scene on one command, with the same camera, light and units, and give the same result twice?

## Answer

**Yes.** All five points of the issue work from scripts, without a window and without a person. Two things have to be understood before numbers are compared: the slow frame and the brightness, both under "What is not understood".

The speed and the pictures of Unreal are not in this repository (REQ-RND-015). They are first tries, made while the settings were still being looked for, and are not a comparison.

| Point | Result |
|---|---|
| 1. Import the scene from the same glTF file | Works with the importer of the engine (Interchange) and a Python script: 115 meshes, 28 materials, 72 textures and 6 cameras. The positions fit: the first camera of the file is where ours is, within 3 mm |
| 2. Camera, sun and sky from our description | Works. A sun of 4 lux is our irradiance of 4, and a sky light with a picture that is 1.0 everywhere is our sky |
| 3. A picture in linear light | Works with the Movie Render Queue, as EXR with the tone curve switched off |
| 4. The camera path, with times | Works in game mode with the CSV profiler: the time of each frame, and of the GPU passes |
| 5. The same result twice | Pictures: a mean difference of 0.27% and a brightness of 99.94% between two runs. Speed: six runs within 5% |

## Check with known answers

| Place | Expected | Found |
|---|---|---|
| A surface that shines with 1 | 1 | 1.000 |
| A matt floor, albedo 0.5, in the sun | 0.606 | 0.617 |

The second one is 1.8% too bright. The path tracer has to be within 0.5%. The cause is not known. A guess: the shining surface beside it lights the floor.

## What it takes

| | |
|---|---|
| Download and size of the engine | 42 GB, and 82 GB unpacked |
| First start of a project | About 25 minutes, nearly all for compiling shaders |
| Import of Sponza | 256 s, with up to 14.2 GB of RAM and 5.8 GB of swap in use on the whole machine. 2.3 GB on the disk |
| One picture | 35 s, and about 2 minutes when shaders have to be compiled |
| One run of the camera path | Less than a minute |

## What had to be found out

- **Blended materials are not drawn with Nanite.** The importer switches Nanite on for all meshes. It has to be switched off for the four meshes with the dirt decals.
- **The kind of ray tracing matters much.** With the signed distance fields of Lumen, places in the shadow got 30% to 53% of the light of the path tracer. With ray tracing on the card they did not get too dark.
- **Energy conservation of materials is off by default** (`r.Material.EnergyConservation`). It changes the brightness of the picture by some percent.
- **Passes that run beside others are not in the list of passes.** Indirect light seems to cost nothing until asynchronous compute is switched off (`r.RDG.AsyncCompute=0`), which also makes the frame slower. So one run is for the speed, and another one for the passes.
- **Exit codes cannot be trusted.** The editor ends with 0 after an error in a Python script. The scripts read the log.
- **Plugin for AI assistants.** It is switched off in the project, because of the warning that issue #162 quotes.

## What is not understood

1. **One slow frame.** In every run, the same frame of the path takes about 0.4 s. It decides the "slowest 1%" alone, and takes about 13% of the time of the walk. It does not come from the GPU passes, and waiting for the GPU in each frame (`r.FinishCurrentFrame=1`) does not remove it.
2. **Frame time and GPU time do not fit.** The average time of a frame is below the time of the GPU for it. Our benchmark waits for the GPU after each frame. A way to measure both engines in the same way is not found yet.
3. **The picture is brighter than that of the path tracer,** by 16% with ray tracing on the card and energy conservation. It was not tuned further, because settings that are chosen until the picture fits would say nothing.
4. **The pictures of game mode were not checked.** The only one was taken at the first frame, before textures and indirect light were ready. Whether the walk shows the same light as the picture of the Movie Render Queue is open, and has to be checked before speed is compared.

## Proposal for the comparison

**Replaced** by the [plan for the comparison](../../docs/rendering/engine-comparison.md). The proposal below set Unreal at its best quality against features that we do not have, so it compared different work. It is kept as it was written.

Nothing here is decided. ADR-0007 asks for the settings to be written down before the results are seen. The first tries have been seen, so the maintainer should accept the settings before the real runs.

| | Proposal | Why |
|---|---|---|
| Scenes | `sponza-full` for the picture, and the camera path of `vibe-benchmark` for the speed | Both exist, with the same numbers in both engines |
| Size | 960×540 for pictures and 1920×1080 for speed, without upscaling. Upscaling is a second comparison | As our tools do |
| Quality | Level "Epic", with Lumen with ray tracing on the card, virtual shadow maps and Nanite. A second run with the signed distance fields | "Epic" is what the engine chose on this machine. The second run is what cards without ray tracing get |
| Materials | Energy conservation on | Our engine and the path tracer have it |
| Anti-aliasing | Temporal, in both | Our benchmark has it on |
| Picture | Brightness, mean difference and FLIP against the path tracer, with the code of `vibe-reference` | The same judge for both. The first tries used a copy of the formulas, without FLIP |
| Speed | FPS and slowest 1% with the formulas of `tools/benchmark`, three runs of each engine in turn | |
| Version | The stable 5.9 when it is out, or 5.8 | A preview is a weak reference |

Before that: explain the slow frame, find a common way to measure time, and check the picture of game mode.

## Open decisions for the maintainer

1. Whether the settings above are accepted.
2. Whether the scripts get a repository on GitHub, and whether it is public. They are in a local one now.
3. Whether the comparison waits for a stable version.
