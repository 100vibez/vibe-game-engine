# Rendering: Current State

**Last verified:** 2026-12-12: every requirement checked against the code, and the issues against GitHub (#471). The tests were last run on 2026-12-11 (#455).

This page is the source of truth for what the renderer does. A feature is listed as working only if an automated test renders it and checks the result. To use a feature, see the [rendering guide](../../docs/rendering/overview.md). For planned work, see the [render engine roadmap](../roadmap/render-engine.md), and the [backlog](../roadmap/rendering-backlog.md) for everything that is open.

## Running the tests

```bash
cargo test -p vibe-engine --test render_features
```

The tests draw small scenes without a window, through the same code as `Game`, and measure points of the image. The images are written to `target/render-tests/`. CI runs the tests on Mesa's software driver and fails if there is none. On a machine without a GPU they are skipped, unless `VIBE_REQUIRE_GPU` is set.

When a feature changes, change its test and this page in the same pull request.

## Working features

Test names are relative to `crates/vibe-engine/tests/render_features/`.

| Feature | Notes | Tests |
|---|---|---|
| Camera position and rotation | One camera | `camera_and_meshes::camera_looks_at_its_target` |
| Parent transforms | Meshes, cameras, positions and directions of lights | `camera_and_meshes::child_entities_follow_their_parent`, and unit tests in `render/extraction/` for cameras and lights |
| Cube, plane, sphere, cylinder, capsule | | `camera_and_meshes::every_primitive_mesh_is_drawn` |
| glTF models | With the materials and textures of the file, or with the entity's material | `models::*`, `camera_and_meshes::imported_gltf_mesh_is_drawn` |
| Directional lights | Up to 4 | `lighting::directional_light_…`, `lighting::four_directional_lights_add_up` (tests 3 plus a weak one) |
| Point lights | Any number | `lighting::point_light_is_local_and_coloured`, `lighting::each_of_a_thousand_…` |
| Spot lights | Any number | `lighting::spot_light_*`, `lighting::each_of_a_thousand_…` |
| Ambient light | | `lighting::ambient_light_brightens_everything` |
| Light on rough surfaces keeps its energy | Metals and plastics | `lighting::white_surface_…`, and the scenes `furnace-*` of the comparison below |
| Indirect light | Off by default. Light from the sky as far as it reaches a place, and light that bounces. Objects that move only receive it | `indirect_light::*` |
| Reflection probes | Boxes placed by hand. Smooth surfaces in them mirror the room instead of the sky, corrected for the box; drawn when the scene or the light changes | `reflection_probes::*` |
| Light from the sky | From the built-in gradient or an HDR picture | `lighting::metal_reflects_the_sky`, `lighting::white_surface_…`, `lighting::a_picture_…`, `lighting::a_small_sun_…` |
| Sky background | Built-in gradient or an HDR picture, with adjustable brightness | `lighting::sky_intensity_…`, `lighting::a_picture_…`, `lighting::a_sky_that_cannot_be_loaded_…` |
| Fog | Linear, exponential, exponential squared, height falloff | `lighting::fog_hides_distant_objects` (height falloff is not tested) |
| Base colour, metallic, roughness, emissive | | `materials::base_color_is_visible`, `materials::roughness_…`, `materials::emissive_glows` |
| Base colour, metallic-roughness, normal, emissive and occlusion textures | With mipmaps | `materials::*_texture_is_applied`, `materials::normal_map*`, `materials::detailed_textures_…` |
| Compressed textures | BC7 and BC5 in the memory of the GPU, kept as files after the first start. Two encoders, chosen by a setting | `textures::*` |
| Alpha cutoff | Its shadows have the same holes | `materials::alpha_cutoff_cuts_holes`, `shadows::holes_of_a_material_let_light_through` |
| Double-sided surfaces | From the materials of models | `models::double_sided_…` |
| Transparency | Sorted by object centre | `materials::transparent_material_…` |
| Directional shadows | 1 to 4 cascades, one light. Maps are kept until something in them changes. Edges stay still while the camera moves (unit test in `csm/cascade.rs`) | `shadows::shadows_*`, `shadows::shadow_*`, `shadows::light_pointing_straight_down_…` |
| Point and spot light shadows | 24 shared shadow maps | `shadows::point_light*`, `shadows::spot_lights_cast_shadows` |
| Contact shadows | Same light as the directional shadows | `shadows::contact_shadows_…` |
| SSAO | Close to a path tracer, see below. Dims indirect light only. Computed at half the resolution | `post_processing::ssao_…`, `ambient_occlusion::*` |
| SSR | Four quality tiers | `post_processing::ssr_*`, `post_processing::reflections_*` |
| Bloom | Fixed settings | `post_processing::bloom_…` |
| Tone mapping | ACES, AgX, Filmic, Reinhard, none | `post_processing::tone_mapping_…`, `post_processing::colours_stay_neutral`, `post_processing::agx_…` |
| Exposure | By hand, or adapted to the brightness of the picture | `exposure::*` (by hand: not tested) |
| FXAA | Three quality levels and their settings (`FxaaSettings`) | `post_processing::fxaa_softens_edges`, `settings::every_setting_of_fxaa_changes_the_picture` |
| TAA | Before bloom and tone mapping. Follows the camera and each object | `temporal::*` |
| Render scale | | `pipeline::render_scale_keeps_the_picture` |
| Debug views | Depth, HiZ, overdraw, shadow cascades, shadow maps | `debug_views::*` |
| Changes while the game runs | Materials, shadows that are switched off and on, objects that stop | `changes::*` |
| Every combination of features | | `pipeline::every_feature_combination_renders` |
| Every setting of a slot changes the picture | Shadows, contact shadows, ambient occlusion, reflections, bloom, FXAA. A setting changed while the game runs gives the picture of a fresh start | `settings::*` |
| Features of the game | At three points of the frame, and the game's own ambient occlusion (REQ-RND-030) | `game_features::*` |
| Times of every pass | On the CPU and the GPU, switched on while the game runs (REQ-RND-014) | `pass_times::*` |
| Counts of every frame | Draw calls, triangles, new GPU objects and uploads, checked in CI (REQ-RND-013) | `crates/vibe-engine/tests/frame_counts.rs` |

## Compared with a path tracer

`cargo run --release -p vibe-reference` draws the same scenes with the engine and with Blender Cycles. See the [readme of the tool](../../tools/reference/README.md). On an Apple M5, with the engine of 2026-12-03 and of 2026-12-04:

| Scene | Brightness (100% is right) | Now | Mean difference | Now |
|---|---|---|---|---|
| White metal spheres in a white world | 73.7% | 99.9% | 26.3% | 0.3% |
| White plastic spheres in a white world | 105.5% | 100.0% | 5.5% | 0.1% |
| Gold spheres in the sun | 73.7% | 101.7% | 26.3% | 2.7% |
| Plastic spheres in the sun | 100.4% | 100.6% | 2.2% | 0.7% |
| Plastic spheres and a point light | 100.6% | 100.7% | 2.7% | 1.2% |
| Ambient occlusion in a corner | | 102.5% | 9.0% | 2.6% |
| Ambient occlusion behind thin things | | 100.2% | 3.6% | 2.0% |
| Ambient occlusion of objects on a floor | | 102.0% | 3.8% | 2.1% |
| Ambient occlusion in Sponza | | 103.9% | 8.6% | 5.6% |
| The same at a place that was not used for choosing settings | | 104.7% | 9.6% | 6.0% |
| Sponza, light from the sun only | 98.3% | 100.8% | 14.0% | 5.9% |
| Sponza, sun and an evenly bright sky, now with indirect light | 1,544% | 106.7% | 1,444% | 16.3% |

The last line is the weakest. Its light is measured by probes that are far apart, so small shadows of indirect light are missing.

## Speed

`cargo run --release -p vibe-benchmark` draws fixed scenes with a moving camera. See the [readme of the tool](../../tools/benchmark/README.md). On an Apple M5 at 1920×1080, with all effects:

| Scene | 2026-12-03, without indirect light | 2026-12-04, with indirect light | 2026-12-11 (`76413e5`) |
|---|---|---|---|
| Sponza | 57 FPS (17.5 ms) | 94 FPS (10.7 ms) | 85 FPS (11.7 ms) |
| 2,500 objects | 23 FPS (44.2 ms) | 137 FPS (7.3 ms) | 120 FPS (8.3 ms) |
| 10,000 objects | 6 FPS (181 ms) | 118 FPS (8.5 ms) | 104 FPS (9.6 ms) |
| 64 lights | 22 FPS (45.4 ms) | 121 FPS (8.3 ms) | 110 FPS (9.1 ms) |
| 1,024 lights | Not possible | 119 FPS (8.4 ms) | 110 FPS (9.1 ms) |
| 64 materials | | | 99 FPS (10.1 ms) |
| 1,024 materials | | | 89 FPS (11.2 ms) |

The column of 2026-12-11 is the median of five runs, measured for #455 as REQ-RND-031 asks. Runs of one build spread by up to 15% there (Sponza 75 to 88 FPS), so a change of a few percent between the columns is not a finding. Why the numbers are lower than on 2026-12-04 has not been looked into.

The same scenes on an NVIDIA GeForce RTX 2080 Super, with the pictures of the comparison above, are in [the measurement of 2026-12-04](../measurements/2026-12-rtx-2080-super/README.md).

The first run after a rest of two minutes or more is 5% to 11% faster than the runs that follow it. Whether heat or a limit on power is the cause is not known (REQ-RND-031, notes).

Frames after the first make no buffer, texture, bind group or pipeline until the size of the picture or a setting changes, also when the camera or objects move (REQ-RND-035, tests in `crates/vibe-engine/tests/frame_counts.rs`).

Loading Sponza takes 4.8 seconds. It took 6.5 before, without the simplified meshes for the rays.

Sponza with a still camera, for each pass. Passes below 0.3 ms are left out. A pass that is measured alone takes about 0.2 ms longer than in a normal frame:

| Pass | Time |
|---|---|
| Light on solid objects | 3.2 ms |
| Surface data (depth, normals, colours) | 3.1 ms |
| Transparent decals | 1.6 ms |
| Ambient occlusion | 1.4 ms |
| Temporal anti-aliasing | 1.2 ms |
| Reflections | 1.1 ms |
| Depth pyramid | 0.7 ms |
| Bloom | 0.6 ms |
| Tone mapping | 0.3 ms |

While the camera moves, the shadow maps of the sun are drawn again from time to time. In Sponza, the pass then takes 4.2 ms on average when it is measured alone.

## Known problems

"Finding 17" and the like are findings in the [engine review of 2026-12-02](../research/engine-review-2026-12-02.md), not issues.

**Wrong result**

- Objects that move do not block or reflect indirect light, and are not in reflection probes.
- A reflection probe shows things inside its box as if they stood on its faces, and gets no sun shadows far from the camera.
- The motion of transparent objects is not known to TAA.
- Only four point lights or 24 spot lights cast shadows.
- The comparison with the path tracer has no reflections in screen space, no TAA and no bloom. A mistake in how they work together with the light was found only by looking at pictures.
- Flicker has no measurement against a reference. Trails are measured in part: `vibe-reference motion` compares frames of a moving camera with the same view held still (#288). Otherwise only single cases are tested.
- A scene that is too large for the grid of probes gets one 52.5 m wide, with a probe every 2.5 m, that stays around a camera in the scene and lies where the view comes down into the scene otherwise (ADR-0098). A view from high up at a slant shows more ground than it covers; cascades of coarser grids would cover the rest.

**Settings without effect**

- `shadow_resolution` and `shadow_bias` on directional lights.
- Temporal anti-aliasing and indirect light have no settings. The grid of light clusters, the number of shadow maps of lamps, and the rays and probes of indirect light are fixed in the code.

The other settings without effect were removed in step 1 of ADR-0010 (#228): `features.gpu_culling`, `output.hdr`, `output.target_format`, `temporal` and `PipelineTemplate::Hybrid`, and the values of `DebugVisualization` that did nothing. Objects outside of the view are skipped on the CPU; there is no code that does it on the GPU.

**Missing**

- MSAA, volumetric light, depth of field and motion blur.

**Performance**

- Shadows of point and spot lights are drawn again in every frame.
- Ambient occlusion takes 1.4 ms in Sponza. REQ-RND-017 allows 1.2 ms.
- 1,024 lamps cost 1.1 ms. REQ-RND-024 allows 1 ms.
- Resizing the window rebuilds all passes, except the measured indirect light and the exposure, which stay (finding 22).
- Reading the compressed textures of Sponza takes 0.43 to 0.66 s; REQ-RND-025 allows 0.5 s. Frames go on meanwhile, since loading left the main thread (REQ-ASSET-009).
