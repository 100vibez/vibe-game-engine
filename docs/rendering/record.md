# Renderer Record

This record describes how the renderer draws a frame, pass by pass and feature by feature, and sets
each technique against current research. It was read from the code of `develop` at commit `6f12e7e`
on 22 December 2026 and asked for in #1237. Its purpose is to let rendering decisions be judged
against what the engine has to match in 2027–2030, not against what fits today's code.

The record proposes; it does not decide. Every research section ends with options and their costs,
and the maintainer chooses which of them become issues.

## How to read a feature

Each feature on the pages below has the same parts:

| Part | What it says |
|---|---|
| How it works | The algorithm as the code has it, with `file:line` references |
| Defaults and settings | The setting that turns it on, its code default, the default of a new project and the quality tiers |
| Inputs, outputs and limits | Textures and buffers with their formats and sizes, bindings and hard limits |
| Requirements and decisions | The REQ and ADR records behind it |
| Tests and measured costs | The tests that cover it, and measured times with the machine and the date; "no measurement" where there is none |
| Known limits | What it cannot do, and where code and documents disagree |
| Research | The technique and the year of its origin, the state of the art, the gap to 2027–2030, and directions |

References are relative to `crates/vibe-renderer/src/` unless they start with `crates/`, `docs/` or
`devlog/`. A statement marked "(inference)" is a conclusion of the record, not a fact read from the
code or from a source.

## Sources

Every source cited was read for this record, in full or in part, and the
[sources page](record-sources.md) says which. Numbers about other work come from those sources, with
the place in them. Documents that could not be read are listed there too, and no statement rests on
them. Following CONTRIBUTING 6.4, techniques are described by what they do, and a source whose title
names another engine is cited by its authors and year only.

## Pages

| Page | What it covers |
|---|---|
| [The Frame and Its Passes](record-frame.md) | The frame graph, the order of the passes, diagrams for each surface mode, resources and formats |
| [Surfaces](record-surfaces.md) | Culling and draws, depth pre-pass, G-buffer, motion vectors, depth pyramid |
| [Lighting the Surfaces](record-surface-light.md) | Deferred and forward lighting, light clusters, the surface shader and its bindings |
| [Shading and Materials](record-shading.md) | The specular and diffuse BRDF, the material model, the BRDF table |
| [Lights and Units](record-lights.md) | Light types, falloff, units and the missing area lights |
| [Shadows](record-shadows.md) | Sun cascades, lamp shadows, contact shadows |
| [Sky and Light from the Sky](record-sky.md) | Atmosphere tables, HDR sky pictures, image-based light, the sky background |
| [Air and Fog](record-air-fog.md) | Aerial perspective and height fog |
| [Indirect Light](record-indirect.md) | Probe light and the light of probe volumes |
| [Reflections and Occlusion](record-reflections.md) | Reflection probes, how indirect light is combined, SSAO, SSR |
| [Transparent Objects](record-transparency.md) | Sorted blending and thin glass |
| [Sprites and Text](record-2d-text.md) | Sprites, pixel art, fixed views, text in the world and on screen |
| [Post-Processing in HDR](record-post.md) | TAA, scaling, exposure, local exposure, bloom, debug views |
| [Tone Mapping and the Display](record-display.md) | Tone curves, FXAA, the swapchain and HDR output |
| [The Architecture as a Whole](record-architecture.md) | Visibility buffer, GPU-driven drawing, bindless, ray tracing, virtual texturing and geometry, upscaling, the path-traced reference, render graphs, API features |
| [Sources](record-sources.md) | Every source, read in full or in part, and what could not be read |

Decals (#818) and the hiding of texture repeats (#765) are reviewed separately; their reports will be
linked here when they are published.

<!-- summary table: added when all pages are merged -->
