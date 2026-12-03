# Rendering: Current State

**Last verified:** 2026-12-03

This page is the source of truth for what the renderer does. A feature is listed as working only if an automated test renders it and checks the result. To use a feature, see the [rendering guide](../../docs/rendering/overview.md). For planned work, see the [render engine roadmap](../roadmap/render-engine.md).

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
| Point lights | Up to 64 | `lighting::point_light_is_local_and_coloured` |
| Spot lights | Up to 32 | `lighting::spot_light_*` |
| Ambient light | | `lighting::ambient_light_brightens_everything` |
| Light from the sky | Built-in gradient only | `lighting::metal_reflects_the_sky`, `lighting::white_surface_…` |
| Sky background | Built-in gradient with adjustable brightness | `lighting::sky_intensity_changes_the_background` |
| Fog | Linear, exponential, exponential squared, height falloff | `lighting::fog_hides_distant_objects` (height falloff is not tested) |
| Base colour, metallic, roughness, emissive | | `materials::base_color_is_visible`, `materials::roughness_…`, `materials::emissive_glows` |
| Base colour, metallic-roughness, normal, emissive and occlusion textures | With mipmaps | `materials::*_texture_is_applied`, `materials::normal_map*`, `materials::detailed_textures_…` |
| Alpha cutoff | | `materials::alpha_cutoff_cuts_holes` |
| Transparency | Sorted by object centre | `materials::transparent_material_…` |
| Directional shadows | 1 to 4 cascades, one light. Edges stay still while the camera moves (unit test in `csm/cascade.rs`) | `shadows::shadows_*`, `shadows::shadow_*`, `shadows::light_pointing_straight_down_…` |
| Point and spot light shadows | 24 shared shadow maps | `shadows::point_light*`, `shadows::spot_lights_cast_shadows` |
| Contact shadows | Same light as the directional shadows | `shadows::contact_shadows_…` |
| SSAO | Dims indirect light only. Computed at half the resolution | `post_processing::ssao_…`, `ambient_occlusion::*` |
| SSR | Four quality tiers | `post_processing::ssr_*` |
| Bloom | Fixed settings | `post_processing::bloom_…` |
| Tone mapping | ACES, Filmic, Reinhard, none | `post_processing::tone_mapping_…`, `post_processing::colours_stay_neutral` (ACES only) |
| Exposure | | Not tested |
| FXAA | One quality level | `post_processing::fxaa_softens_edges` |
| TAA | Still scenes | `post_processing::taa_softens_edges_and_settles` |
| Render scale | | `pipeline::render_scale_keeps_the_picture` |
| Debug views | Depth, HiZ, overdraw, shadow cascades, shadow maps | `debug_views::*` |
| Every combination of features | | `pipeline::every_feature_combination_renders` |

## Compared with a path tracer

`cargo run --release -p vibe-reference` draws the same scenes with the engine and with Blender Cycles. See the [readme of the tool](../../tools/reference/README.md). First results, 2026-12-03, on an Apple M5:

| Scene | Brightness (100% is right) | Reading |
|---|---|---|
| White metal spheres in a white world | 74% | Rough metals lose light. At full roughness, 31% is left of what should come back |
| White plastic spheres in a white world | 106% | A few percent too much light |
| Gold spheres in the sun | 58% | The same loss, and highlights of smooth surfaces are cut off |
| Plastic spheres in the sun | 99% | Close, except for the highlight of the smoothest sphere |
| Plastic spheres and a point light | 100% | Close |
| Sponza, light from the sun only | 98% | Close on the whole. Surfaces that the sun only grazes are too bright |
| Sponza, sun and an evenly bright sky | 1544% | The light of the sky reaches places that cannot see it |

## Known problems

Numbers refer to findings in the [engine review of 2026-12-02](../research/engine-review-2026-12-02.md), where there is one.

**Wrong result**

- TAA does not know how objects moved, so moving ones can leave a trail (#46).
- Materials with an alpha cutoff cast solid shadows.
- Highlights of smooth surfaces (roughness below about 0.25) are too weak, and almost gone at 0.1. `distribution_ggx` in `pbr_forward.wgsl` limits a value that has to be smaller.
- Rough metals are too dark, because light that is reflected more than once between facets is lost.
- Light from the sky ignores walls and roofs.

**Settings without effect**

- `features.gpu_culling`. The culling, GPU scene and indirect drawing code is not connected to the renderer (#17).
- `PipelineTemplate::Deferred` and `Hybrid`. The tests `pipeline::gpu_culling_…` and `pipeline::templates_…` only check that the image stays the same.
- `quality.post_process`, `output.hdr`, `output.target_format` and `temporal`.
- `Tonemapping::AgX` uses ACES.
- `shadow_resolution` and `shadow_bias` on directional lights.
- `QualityPreset` and most of `RenderSettings` (#28).
- `DebugVisualization` values other than depth, HiZ, shadow cascades, shadow atlas and overdraw.

**Missing**

- Cube map and HDR skies, as a background or for lighting (#40).
- Double-sided surfaces of glTF materials (REQ-RND-012).
- MSAA, volumetric light, depth of field, motion blur and automatic exposure.

**Performance**

There are no benchmarks. These are known to be slow:

- Objects outside the view are drawn anyway (#24).
- GPU buffers and bind groups are created again every frame (#21).
- Every pixel is shaded by every light (#43).
- Resizing the window rebuilds all passes (#22).
