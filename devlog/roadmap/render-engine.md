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

**Last updated:** 2026-12-09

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
- [ ] Counters per frame, checked in CI (REQ-RND-013, #89). In progress: pull request #337 is open.
- [ ] CPU and GPU timings per pass (REQ-RND-014). The benchmark measures them by waiting for the GPU after each pass. Timers of the GPU and the overlay are missing (#90).
- [x] Comparison with a path-traced reference (REQ-RND-019), in `tools/reference` (#116): a picture made by another program (#272), a moving camera (#288) and TAA of a still picture (#305). Flicker between frames is not measured. Reflections on the screen and indirect light alone moved to #201.

## Step 2: Reference scene

- [x] Materials and textures from model files (REQ-RND-009, REQ-RND-010).
- [x] Transparency mode from model files (REQ-RND-011).
- [x] Double-sided surfaces from model files (REQ-RND-012).
- [x] Shadows with holes for materials with an alpha cutoff.
- [ ] The base scene of Intel Sponza looks right and is measured (stage A, REQ-RND-016, #92). It is drawn and measured; a script that fetches it is missing.
- [x] Cheaper ambient occlusion (REQ-RND-017).
- [x] Shadow maps that are kept (REQ-RND-018), for the sun.

## Step 3: Render scene

- [x] Keep the buffers of objects between frames. Bind groups of effects are still made in every frame.
- [x] Skip objects outside the view.
- [x] Draw equal objects as instances.

## Step 4: Shader library

- [ ] Shader modules and variants. Each piece of maths exists once.
- [ ] Reversed depth.
- [ ] At most four bind groups, and the picture tests at the base level.

## Step 5: Frame graph

The first half is decided in `docs/decisions/ADR-0010-borders-in-the-renderer.md`, with its own steps (#217). By the maintainer's decision of 2026-12-05 it comes before new techniques. Steps 0 to 2 of that record are done (#225, #228, #265); step 3 is open (#274), and steps 4 to 6 are not started.

- [ ] Typed resources. Missing inputs are reported when the graph is built.
- [ ] Views.
- [ ] Features that a game can add.
- [ ] Keep passes and sky textures when the window is resized.
- [ ] Build debug passes only when a debug view is on.

## Step 6: Assets and materials

- [ ] Loading in the background, with a budget.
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
- [ ] Upscaling.
- [ ] Temporal accumulation for SSR.

## Step 9: GPU-driven drawing

- [ ] Frustum test and draw commands on the GPU.
- [ ] Skip objects that are hidden behind others.
- [ ] Levels of detail.

## Step 10: Indirect light and air

- [x] Light probes that measure indirect light with rays.
- [ ] Objects that move as part of the rays.
- [ ] Reflection probes.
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

- [ ] Fonts and layout in their own crate, and the debug overlay on top (REQ-TEXT-001 to REQ-TEXT-004). Before the times per pass are shown.
- [ ] Text on the screen for games (REQ-TEXT-005).
- [ ] Text in the world (REQ-TEXT-006). Needs step 5.

## Studies

A technique is chosen by a study before it is built (`docs/decisions/ADR-0005-choosing-rendering-techniques.md`). The order, and the sources so far, are in the [survey](../research/rendering-survey-2026-12-03.md).

- [ ] Shading, light units and exposure. The energy of rough surfaces is done, see `docs/decisions/ADR-0006-light-and-frame.md`
- [ ] Geometry and shading architecture. Before step 5. Deferred is in use and measured on an Apple M5 and an RTX 2080 Super, a visibility buffer is not compared
- [ ] Temporal anti-aliasing and motion. Built before its study (ADR-0006), and studied since: [anti-aliasing](../research/study-anti-aliasing.md) (#290) and [temporal upscaling](../research/study-temporal-upscaling.md) (#275, a proposal whose quality is not measured yet). Flicker is not measured against a reference
- [ ] Shadows of the sun. Built before its study, see ADR-0006
- [x] Ambient occlusion. [Done](../research/study-ambient-occlusion.md), except for motion
- [x] Compressed textures. [Done](../research/study-texture-compression.md), measured on a GPU with 8 GB too. One picture limit is missed there (#181)
- [ ] Casting rays, indirect light and denoising. [First round](../research/study-rays-and-indirect-light.md) on an Apple M5. The maintainer rejected its pictures, so the limits of REQ-RND-028 are withdrawn and a second round is open (#201). The rays on an RTX 2080 Super are #184
- [ ] Reflections and many lights, with the same rays

## During all steps

- [ ] Reload changed shaders and settings while the game runs, and keep the old ones on an error.
- [ ] Controls in the editor for features and quality levels.
