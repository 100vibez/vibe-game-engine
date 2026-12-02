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
| Parent transforms | Meshes, cameras, positions of point and spot lights | `camera_and_meshes::child_entities_follow_their_parent` (meshes only) |
| Cube, plane, sphere, cylinder, capsule | | `camera_and_meshes::every_primitive_mesh_is_drawn` |
| glTF models | Geometry only, drawn with the entity's material | `camera_and_meshes::imported_gltf_mesh_is_drawn` |
| Directional lights | Up to 4 | `lighting::directional_light_…`, `lighting::four_directional_lights_add_up` (tests 3 plus a weak one) |
| Point lights | Up to 64 | `lighting::point_light_is_local_and_coloured` |
| Spot lights | Up to 32 | `lighting::spot_light_only_lights_its_cone` |
| Ambient light | | `lighting::ambient_light_brightens_everything` |
| Light from the sky | Built-in gradient only | `lighting::metal_reflects_the_sky`, `lighting::white_surface_…` |
| Sky background | Built-in gradient with adjustable brightness | `lighting::sky_intensity_changes_the_background` |
| Fog | Linear, exponential, exponential squared, height falloff | `lighting::fog_hides_distant_objects` (height falloff is not tested) |
| Base colour, metallic, roughness, emissive | | `materials::base_color_is_visible`, `materials::roughness_…`, `materials::emissive_glows` |
| Base colour, metallic-roughness, normal, emissive and occlusion textures | No mipmaps | `materials::*_texture_is_applied`, `materials::normal_map_…` |
| Alpha cutoff | | `materials::alpha_cutoff_cuts_holes` |
| Transparency | Sorted by object centre | `materials::transparent_material_…` |
| Directional shadows | 1 to 4 cascades, one light | `shadows::shadows_*`, `shadows::shadow_*`, `shadows::light_pointing_straight_down_…` |
| Point and spot light shadows | 24 shared shadow maps | `shadows::point_light*`, `shadows::spot_lights_cast_shadows` |
| Contact shadows | Same light as the directional shadows | `shadows::contact_shadows_…` |
| SSAO | Dims indirect light only | `post_processing::ssao_…` |
| SSR | Four quality tiers | `post_processing::ssr_*` |
| Bloom | Fixed settings | `post_processing::bloom_…` |
| Tone mapping | ACES, Filmic, Reinhard, none | `post_processing::tone_mapping_…`, `post_processing::colours_stay_neutral` (ACES only) |
| Exposure | | Not tested |
| FXAA | One quality level | `post_processing::fxaa_softens_edges` |
| TAA | Still scenes | `post_processing::taa_softens_edges_and_settles` |
| Render scale | | `pipeline::render_scale_keeps_the_picture` |
| Every combination of features | | `pipeline::every_feature_combination_renders` |

## Known problems

Numbers refer to findings in the [engine review of 2026-12-02](../research/engine-review-2026-12-02.md), where there is one.

**Wrong result**

- Normal maps read green as pointing down, while glTF and files named `NormalGL` use up. Bumps in those are lit from the wrong side.
- The depth, HiZ and shadow debug views are upside down. The overdraw view does not count hidden surfaces. The test only checks that each view shows something.
- Medium rough surfaces reflect a sky that is slightly too blurry, because the shader assumes one mip level too many (#39).
- Directional shadow edges can shimmer while the camera moves (#41).
- TAA does not know how objects moved, so moving ones can leave a trail (#46).
- Textures have no mipmaps and can shimmer in the distance.
- Materials with an alpha cutoff cast solid shadows.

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
- Materials and textures from glTF files.
- MSAA, volumetric light, depth of field, motion blur and automatic exposure.

**Performance**

There are no benchmarks. These are known to be slow:

- Objects outside the view are drawn anyway (#24).
- GPU buffers and bind groups are created again every frame (#21).
- Every pixel is shaded by every light (#43).
- Resizing the window rebuilds all passes (#22).
