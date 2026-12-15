# Render Engine Roadmap (Consolidated)

Single source of truth for render-engine work across `crates/vibe-engine` and
`crates/vibe-renderer`. The four plans that it replaced are in
`devlog/archive/rendering-2026-01/`.

The steps are those of the [Renderer Design](../../docs/rendering/design.md#order-of-the-work), which
says why they are in this order, what each one needs and when it is done. This page tracks their
state. The steps replace the phases that were here before 2026-12-03.

For what works today and for known problems, see [rendering status](../status/rendering.md).
Everything that is open, with its issue where there is one, is in the [backlog](rendering-backlog.md).
The tracker on GitHub is #86.

**Last updated:** 2026-12-12 (#471)

---

## Done before the steps

- [x] Automated tests for every feature, run in CI (`crates/vibe-engine/tests/render_features/`).
- [x] Normals, roughness and reflectance for SSAO and SSR.
- [x] Motion vectors for camera movement, and TAA that uses them.
- [x] SSR that follows the material and replaces the sky reflection where a ray hits.
- [x] Debug views that match the picture, and the correct mip range for sky reflections.
- [x] SSAO quality tiers and a blur that respects edges.
- [x] Point and spot light shadows.
- [x] Directional shadows that stay still while the camera moves.
- [x] Normal maps that follow the glTF convention, and mipmaps for textures.

## Step 1: Measure

- [x] Generated benchmark scenes and a fixed camera path (REQ-RND-015). In `tools/benchmark`, with scenes for many materials, the counters and a check of them in CI.
- [x] Counters per frame, checked in CI (REQ-RND-013, #89, #337). The comparison with a capture of a GPU debugger is not recorded.
- [x] CPU and GPU timings per pass (REQ-RND-014, #90, #355), shown in the viewer of Sponza (#483).
- [x] Comparison with a path-traced reference (REQ-RND-019), in `tools/reference` (#116): a picture made by another program (#272), a moving camera (#288) and TAA of a still picture (#305). Flicker between frames is not measured. Reflections on the screen and indirect light alone moved to #201.

## Step 2: Reference scene

- [x] Materials and textures from model files (REQ-RND-009, REQ-RND-010).
- [x] Transparency mode from model files (REQ-RND-011).
- [x] Double-sided surfaces from model files (REQ-RND-012).
- [x] Shadows with holes for materials with an alpha cutoff.
- [ ] The base scene of Intel Sponza looks right and is measured (stage A, REQ-RND-016, accepted on 2026-12-12). It is fetched (`scripts/fetch_sponza.py`, #328), drawn, measured and shown in a window (`examples/sponza-viewer`, #483). Its normal maps look as in the supplied pictures since #557. Its metal doors do not; REQ-RND-016 lists the differences.
- [x] Cheaper ambient occlusion (REQ-RND-017).
- [x] Shadow maps that are kept (REQ-RND-018), for the sun.

## Step 3: Render scene

- [x] Keep the buffers of objects between frames.
- [x] A still frame makes no GPU objects (REQ-RND-035). One scene of the benchmark got slower, see #382.
- [x] Skip objects outside the view.
- [x] Draw equal objects as instances.

## Step 4: Shader library

- [ ] Shader modules and variants. Each piece of maths exists once.
- [ ] Reversed depth.
- [ ] At most four bind groups, and the picture tests at the base level.

## Step 5: Frame graph

The first half is decided in `docs/decisions/ADR-0010-borders-in-the-renderer.md`, with its own steps (#217). All six are done (#225, #228, #265, #274, #384, #421, #431): REQ-RND-029 and REQ-RND-030 are verified.

- [x] Typed resources. Missing inputs are reported when the graph is built, with the name of the pass (#274, #384).
- [ ] Views.
- [x] Features that a game can add, at three points, and its own version of ambient occlusion (#431).
- [ ] Keep passes and sky textures when the window is resized. A pass is kept for one size today.
- [x] Build debug passes only when a debug view is on (#412).

## Step 6: Assets and materials

- [ ] Loading in the background, with a budget. Files are read off the main thread with a budget of time per frame (REQ-ASSET-009). A budget of memory, and placeholders until an asset is there, are left.
- [x] Compressed textures (REQ-RND-025, REQ-RND-026).
- [ ] The texture table.
- [ ] Shared materials and surface functions.
- [x] Skies from HDR images (REQ-RND-022).

## Step 7: Light

- [x] Clusters (REQ-RND-024).
- [ ] A debug view of how full the clusters are.
- [ ] Shadow atlas that keeps maps which did not change.
- [x] Automatic exposure (REQ-RND-023).
- [ ] Physical units.
- [ ] Area lights. No source was studied yet.

## Step 8: Motion

- [x] Motion vectors for moving objects.
- [ ] Skinning.
- [x] Temporal anti-aliasing on the HDR image.
- [ ] Upscaling. Studied (#276, #290); the temporal pass upscales in #283, with a spatial baseline in #285 (parent #268).
- [ ] Temporal accumulation for SSR.

## Step 9: GPU-driven drawing

- [ ] Frustum test and draw commands on the GPU.
- [ ] Skip objects that are hidden behind others.
- [ ] Levels of detail.

## Step 10: Indirect light and air

- [x] Light probes that measure indirect light with rays.
- [ ] Objects that move as part of the rays.
- [x] Reflection probes: boxes placed by hand, drawn when the scene changes (#763, ADR-0095).
- [ ] Fog with light and shadows in it.
- [ ] A physical atmosphere, and refraction. No source was studied yet.

## Step 11: World content

- [ ] Depth of field and motion blur.
- [ ] Decals, particles, terrain, vegetation, water.
- [ ] Bloom and glare refinements.
- [ ] Output for HDR displays. No source was studied yet.

## Step 12: Web

- [ ] The renderer in a browser, at the base level.

## Text

Next to the steps, see `docs/decisions/ADR-0004-text-rendering.md` (accepted).

- [x] Fonts and layout in their own crate (`vibe-text`), and the debug overlay on top (#101, #339). REQ-TEXT-002 and 004 are verified; 001 and 003 are implemented, with tests missing (#496, #497).
- [x] Text on the screen for games (REQ-TEXT-005, verified; #484).
- [x] Text in the world (REQ-TEXT-006, verified; #485).

## Studies

A technique is chosen by a study before it is built (`docs/decisions/ADR-0005-choosing-rendering-techniques.md`). The order, and the sources so far, are in the [survey](../research/rendering-survey-2026-12-03.md).

- [ ] Shading, light units and exposure. The energy of rough surfaces is done, see `docs/decisions/ADR-0006-light-and-frame.md`
- [ ] Geometry and shading architecture. Before step 5. Deferred is in use and measured on an Apple M5 and an RTX 2080 Super, a visibility buffer is not compared
- [ ] Temporal anti-aliasing and motion. Built before its study (ADR-0006), and studied since: [anti-aliasing](../research/study-anti-aliasing.md) (#290) and [temporal upscaling](../research/study-temporal-upscaling.md) (#275, a proposal whose quality is not measured yet). Flicker is not measured against a reference
- [ ] Shadows of the sun. Built before its study, see ADR-0006
- [x] Ambient occlusion. [Done](../research/study-ambient-occlusion.md), except for motion
- [x] Compressed textures. [Done](../research/study-texture-compression.md), measured on a GPU with 8 GB too. The picture limit that was missed there is met since #344 (#181)
- [ ] Casting rays, indirect light and denoising. [First round](../research/study-rays-and-indirect-light.md) on an Apple M5, and the rays on an RTX 2080 Super (#184, #364). The maintainer rejected its pictures, so the limits of REQ-RND-028 are withdrawn and a second round is open (#201)
- [ ] Reflections and many lights, with the same rays
- [x] Sparkling highlights of normal maps. [Compared](../research/study-normal-spread.md) in two rounds, and built as the large commercial renderers do it: the roughness texture gets the spread of the normal map, and a material can let curvature widen its highlight. ADR-0098, REQ-RND-057 (#759). Limits A to D of the study stay missed on some panels

## During all steps

- [ ] Reload changed shaders and settings while the game runs, and keep the old ones on an error.
- [ ] Controls in the editor for features and quality levels.
