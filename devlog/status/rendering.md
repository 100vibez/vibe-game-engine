# Rendering: Current State

**Last verified:** 2026-12-16: the features, tests and known problems checked against `develop` (`4a35e12f`) and the issues against GitHub (#933). Every requirement was checked against the code on 2026-12-12 (#471). The tests ran on `develop` on 2026-12-16 at `a6021090`, where only a test of the editor failed (#974).

This page connects [rendering requirements](../../docs/requirements/rendering/) to tests and dated observations. Check the [test runs](https://github.com/100vibez/vibe-game-engine/actions) for the revision you are evaluating. A feature is listed as working only if an automated test renders it and checks the result. To use a feature, see the [rendering guide](../../docs/rendering/overview.md). For planned work, see the [render engine roadmap](../roadmap/render-engine.md), and the [backlog](../roadmap/rendering-backlog.md) for unscheduled ideas.

## Running the tests

```bash
cargo test -p vibe-engine --test render_features
```

The tests draw small scenes without a window, through the same code as `Game`, and measure points of the image. The images are written to `target/render-tests/`. A pull request does not wait for them: the workflow *Full tests* runs them on `develop` on a schedule, on Mesa's software driver, and fails if there is none. On a machine without a GPU they are skipped, unless `VIBE_REQUIRE_GPU` is set.

When a feature changes, change its test and this page in the same pull request.

## Working features

Test names are relative to `crates/vibe-engine/tests/render_features/`.

| Feature | Notes | Tests |
|---|---|---|
| Camera position and rotation | Perspective or orthographic. Of several cameras, the active one draws (REQ-RND-033) | `camera_and_meshes::camera_looks_at_its_target`, `active_camera::*` |
| Orthographic camera | Has a height, and its width follows the picture. The picture does not depend on the distance behind what it shows; reflections, fog, lamps and the sun's cascades follow it (REQ-RND-039, REQ-RND-058) | `orthographic::*`, `orthographic_view::*` |
| Points of the window and of the world | Each is turned into the other (REQ-RND-042) | `camera_view::*` |
| Parent transforms | Meshes, cameras, positions and directions of lights | `camera_and_meshes::child_entities_follow_their_parent`, and unit tests in `render/extraction/` for cameras and lights |
| Cube, plane, sphere, cylinder, capsule | | `camera_and_meshes::every_primitive_mesh_is_drawn` |
| Hidden repeats of a texture | `Material::hide_repeats`, off by default, for plaster, earth, grass and concrete (REQ-RND-085, ADR-0192). Lines, as of tiles and planks, break | `hidden_repeats::*` |
| Materials without screen reflections | `Material::skip_screen_reflections`, off by default, or `"screen_reflections": false` in the `extras` of a glTF material: no search for the surface, which keeps the sky and the probes. Ultra searches for every material (REQ-RND-175) | `reflections_left_out::*` |
| Looks: light in bands | A scene names up to 15 looks (`SurfaceLooks`), a material chooses one (`Material::look`): two or three flat bands for the sun and lamps, a colour for each band and for shadows. In both ways to light a surface, without a picture or a pass of its own (REQ-RND-144, REQ-RND-147, ADR-0218). Rim and outline are not built yet | `surface_looks::*` |
| Clear coat | A clear layer with a highlight and reflections of its own over a material, from `Material::clearcoat` or `KHR_materials_clearcoat`, with one picture for amount and roughness. A slot with three versions: all lights and reflections, the sun and the sky alone, none (REQ-RND-152, ADR-0223). No normal map of the coat | `clear_coat::*` |
| Light through thin surfaces | A leaf, a sheet of paper or a curtain is lit on its near side by the light on its far side, from `KHR_materials_diffuse_transmission` of a model file, with one picture for colour and share. A slot with three versions: all light, the directional lights alone, none (REQ-RND-154, ADR-0225). The colour texture of a material of a model with a cutoff keeps its coverage in every smaller size. Not for a `Material` made in code; the shadow of a thin surface is full | `models::thin::*`, `models::cutout::*` |
| Thin glass | Tinted transmission through glTF parts, preserving emission (REQ-RND-081, ADR-0154) | `models::glass` |
| Ground from a grid of heights | An entity with `Terrain` names a folder of tiles of heights at several spacings. Drawn in rings of pieces around the eye, each ring with posts twice as far apart, without a gap where spacings and tiles meet; lit as a surface of its far colour, in the shadow maps of the sun, cut out under a marked road; a level for each quality. One collider for each spacing. No materials near the eye, read whole at once, not in lamp shadows, probes, water or bounced light (REQ-RND-161, REQ-RND-162, REQ-PHYS-046, REQ-ASSET-045, ADR-0230) | `render_features::terrain::*`, `terrain::tests::*` |
| Levels of detail | Nodes `_LOD0`, `_LOD1` … of one glTF file, chosen for each instance by its size on the screen, with 15 % to the way back and a change of 0.25 s. Shadow maps, lamps and reflection probes choose their own (REQ-RND-155, ADR-0226). No levels made by the engine | `tests/mesh_levels.rs` |
| Objects that cast no shadow, or only cast one | `Mesh::shadow`, and `"extras": {"shadow": "none"}` at a node of a model, with `casts`, `none` and `only`. `none` is left out of the shadow maps of the sun and of every lamp and of the ray shadow of a lamp, and has no map drawn again when it moves. `only` casts there and is in no view: camera, depth, glow from beside the picture, motion, reflection probes, the mirror of water, bounced light. The viewport of the editor shows it in one colour (REQ-RND-157). No row in the inspector yet | `no_shadow::*`, `shadow_only::*` |
| glTF models | With the materials and textures of the file, or with the entity's material. The glow has the emissive strength of the file, in the units of its exporter (REQ-RND-059) | `models::*`, `camera_and_meshes::imported_gltf_mesh_is_drawn` |
| Light in physical units | Lux, candela and cd/m². `CameraExposure` sets the exposure of the camera in EV100 (REQ-RND-047, ADR-0040) | `daylight::*` |
| Directional lights | Up to 4 | `lighting::directional_light_…`, `lighting::four_directional_lights_add_up` (tests 3 plus a weak one) |
| Point lights | Any number | `lighting::point_light_is_local_and_coloured`, `lighting::each_of_a_thousand_…` |
| Spot lights | Any number | `lighting::spot_light_*`, `lighting::each_of_a_thousand_…` |
| Ambient light | | `lighting::ambient_light_brightens_everything` |
| Light on rough surfaces keeps its energy | Metals and plastics | `lighting::white_surface_…`, and the scenes `furnace-*` of the comparison below |
| Indirect light | Off by default. Light from the sky as far as it reaches a place, and light that bounces. Objects that move only receive it; one that stays within 2 cm of its place, as a crate that settles, leaves the probes alone. A surface reads all eight probes of its cell; the grid of a large scene lies where the view comes down into it; a large scene also has probes at the surfaces around the camera, so that a room has the light of its place at every distance (REQ-RND-110, ADR-0191); a probe on a face is moved out along its normal; the probes begin anew when the scene of their rays changes, and the picture passes from the light of the probes before over 118 frames, so that a change of the colour or glow of a surface does not flash; a change that comes within 29 frames of the one before is followed as a change of the light, and the probes begin anew once after the changes, or every 119 frames while they go on (ADR-0140); the probes keep their light without the exposure of the camera, and forget it when another scene takes the place of theirs (ADR-0140, amendment of 2026-12-22); after a change of scene in the background they are measured 40 times before the scene is shown, a setting of the scene (ADR-0166, ADR-0184) (REQ-RND-063, 066, 069, 071, 080, ADR-0140) | `indirect_light::*`, `probe_grid::*`, `far_rooms::*`, `thin_floor::*`, `probe_history::*`, `probe_material::*`, `probe_material_volumes::*`, `probe_exposure::*` |
| Glowing surfaces | Light their surroundings with all their light, whatever their size: the probes send rays to them on purpose. A lamp and its bulb count once (`GlowOfLamp`, REQ-RND-102, ADR-0181) | `glowing_bulbs::*`, `glowing_shapes::*` |
| Even bounced light | Changes by at most 2 of 255 in a frame, a setting of the scene, and leaves nothing behind when a lamp goes off, also with walls that give back 95 % of the light. `Scenes::change_to` and `Scenes::load` do not wait for the light (#1420) (`SceneBouncedLight`, REQ-RND-105, ADR-0184). How long a change of scene may be held is not a setting yet (#1399) | `even_light::*`, `even_light_limits::*`, `light_over_time::*` |
| Volumes of probes | Boxes placed around a room, with probes closer together than the scene's grid, blended into the grid at their border. Read at half resolution before the deferred lighting (REQ-RND-073, ADR-0119) | `probe_volumes::*` |
| Reflection probes | Boxes placed by hand. Smooth surfaces in them mirror the room instead of the sky, corrected for the box; drawn when the scene or the light changes | `reflection_probes::*` |
| Light from the sky | From the sky without a picture, lit by the sun of the scene, or from an HDR picture, set by the illuminance that it gives without its sun (REQ-RND-048, REQ-RND-049) | `lighting::metal_reflects_the_sky`, `lighting::white_surface_…`, `lighting::a_picture_…`, `lighting::a_small_sun_…`, `daylight::*`, `daylight_picture::*` |
| Sky background | The sky without a picture, with the ground of the air below the horizon and a table that is finer near the horizon (REQ-RND-054, REQ-RND-056), or an HDR picture, with adjustable brightness | `lighting::sky_intensity_…`, `lighting::a_picture_…`, `lighting::a_sky_that_cannot_be_loaded_…`, `horizon::*`, `sky_table::*` |
| Aerial perspective | Surfaces are seen through the air of the sky without a picture (REQ-RND-055, ADR-0072) | `aerial_perspective::*` |
| Fog | Linear, exponential, exponential squared, height falloff. The exponential modes can leave a distance from the camera clear (REQ-RND-151). Lit by the sun and the sky, and the sky is seen through it (REQ-RND-077, REQ-RND-078, ADR-0129) | `lighting::fog_hides_distant_objects`, `lit_fog::*` (height falloff is not tested) |
| Light in the air | Off by default. Lamps light exponential fog, with the shadows of their maps, and the sun's shadow maps keep its light from the fog (REQ-RND-094, ADR-0174). With probes, the fog has the light of its place and not that of the open sky (REQ-RND-109, ADR-0190). Up to 1.03 ms on an M5 at 2560 × 1440. Beams still flicker by up to 2.9 of 255 in a few pixels (#1389) | `lit_air::*`, `light_around_air::*`, `beams::*` |
| Base colour, metallic, roughness, emissive | | `materials::base_color_is_visible`, `materials::roughness_…`, `materials::emissive_glows` |
| Base colour, metallic-roughness, normal, emissive and occlusion textures | With mipmaps. Settings beside a picture say how it is sampled and imported, and whether green points down in a normal map (REQ-RND-041, REQ-RND-038). A material can place its textures at their size in metres (REQ-RND-046) | `materials::*_texture_is_applied`, `materials::normal_map*`, `materials::detailed_textures_…`, `texture_settings::*`, `normal_green::*`, `texture_mapping::*` |
| Highlights of normal maps | The spread of a normal map becomes roughness, and curvature can widen a highlight (ADR-0098). REQ-RND-057 misses limits A to D of its study | `highlights::*` |
| Compressed textures | BC7 and BC5 in the memory of the GPU, kept as files after the first start. Two encoders, chosen by a setting | `textures::*` |
| Alpha cutoff | Its shadows have the same holes | `materials::alpha_cutoff_cuts_holes`, `shadows::holes_of_a_material_let_light_through` |
| Double-sided surfaces | From the materials of models | `models::double_sided_…` |
| Transparency | Sorted by the depth of each object along the view (REQ-RND-040) | `materials::transparent_material_…`, `blended_order::*` |
| Directional shadows | 1 to 4 cascades, one light. Maps are kept until something in them changes. Edges stay still while the camera moves (unit test in `csm/cascade.rs`). They reach over what a camera far from the scene shows (REQ-RND-072) | `shadows::shadows_*`, `shadows::shadow_*`, `shadows::light_pointing_straight_down_…`, `shadow_maps::*`, `sun_shadow_reach::*` |
| Point and spot light shadows | 24 shared map layers. A caster subtree can be excluded from one lamp’s raster maps (REQ-RND-090). Sized lamps adapt their map near plane to source size and depth precision (REQ-RND-091). | `shadows::point_light*`, `shadows::spot_lights_cast_shadows`, `lamp_exclusions::req_rnd_090_*`, `sized_lamp_maps::req_rnd_091_*` |
| Contact shadows | Same light as the directional shadows | `shadows::contact_shadows_…` |
| SSAO | Close to a path tracer, see below. Dims indirect light only. Computed at half the resolution | `post_processing::ssao_…`, `ambient_occlusion::*` |
| SSR | Four quality tiers. The light of a hit and the border of a reflection are as wide as the cone of the surface's lobe (REQ-RND-079, REQ-RND-153, ADR-0133, ADR-0224); the low tier has sharp borders and reflects in near mirrors only | `post_processing::ssr_*`, `post_processing::reflections_*`, `reflection_cones::*`, `reflection_borders::*` |
| Bloom | A part of all light, without a threshold by default, and it adds no light (REQ-RND-076, ADR-0126). A scene sets its strength and width, equal at every resolution (REQ-RND-097, ADR-0177). Lamps just beside the picture glow into it, so that their glow does not end at once at the edge (REQ-RND-106, ADR-0187): solid and transparent bodies, sprites, tiles and the sun (REQ-RND-111, ADR-0193). That glow is smoothed over time, so it neither wavers nor falls in stairs (ADR-0195) | `post_processing::bloom_…`, `bloom::*`, `scene_bloom::*`, `glow_at_the_edge::*`, `settings::every_setting_of_bloom_…` |
| Tone mapping | ACES, AgX, Filmic, Reinhard, none | `post_processing::tone_mapping_…`, `post_processing::colours_stay_neutral`, `post_processing::agx_…` |
| Colour grading | A scene sets its white balance, tints, contrast and saturation, before the tone curve (REQ-RND-098, ADR-0178) | `scene_grade::*` |
| Large built-in shapes | A built-in shape whose scale makes a triangle longer than 128 m is drawn divided, so that a card places a pixel on it exactly (REQ-RND-120, ADR-0198) | `large_shapes::*`, `mesh_parts::tests::*` |
| Tone curve of a scene | A scene chooses a tone curve in place of that of its project, also in the editor; `AgX` is the one that keeps the hue of bright warm light, and the default stays (REQ-RND-119, ADR-0197) | `scene_tone_curve::*` |
| Film grain and vignette | A scene sets both, off by default. The grain is the same part of the picture at every height (REQ-RND-101, ADR-0180) | `scene_film::*` |
| Sharpness | A project chooses how much the picture is sharpened, and a scene can have its own, also in the editor; off by default (REQ-RND-135, ADR-0207) | `sharpness::*` |
| Dithering | Tone mapping adds noise of one step before the picture is rounded to the steps of its target, so that slow dark changes show no bands. A project and a scene choose, also in the editor: off, a still pattern (the default) or a new one in every frame; the 2D configuration has none (REQ-RND-108, ADR-0188) | `dithering::*`, `rounding::tests::*` in `vibe-renderer` |
| Depth of field | A camera takes a lens: focus on a distance or an entity, aperture, exact discs for lamps (REQ-RND-099, ADR-0179). Sprites have the blur of their own distance (REQ-RND-100) | `camera_lens::*` |
| Exposure | By hand, or adapted to the brightness of the picture as a light meter gives it (REQ-RND-023) | `exposure::*`, `daylight::*` |
| Local exposure | A region far brighter than middle grey, such as a daylit window seen from a room, keeps its detail (REQ-RND-075, ADR-0125) | `local_exposure::*` |
| FXAA | Four quality levels and their settings (`FxaaSettings`) | `post_processing::fxaa_softens_edges`, `settings::every_setting_of_fxaa_changes_the_picture` |
| TAA | Before bloom and tone mapping. Follows the camera and each object, and is steady with an orthographic camera. Small lamps give bloom their light down to half a pixel (REQ-RND-103, ADR-0182, ADR-0206), except the smallest in a fast turn, and their glow is steady while the camera turns (REQ-RND-112, ADR-0194). Things thinner than a pixel flicker about a third as much once the picture has stood still for about two seconds (REQ-RND-021, ADR-0186), and come and go step by step (ADR-0205), but not in motion, above white, before a ground of nearly the same light, or where only one or two of the 16 sample places hit them. A project or a scene can turn that off, for strobes and flashes of one frame (`keep_thin_things`, `SceneSmoothing`, #1475) | `temporal::*`, `small_lamps::*`, `thin_edges::*` |
| Render scale | | `pipeline::render_scale_keeps_the_picture` |
| Debug views | Depth, HiZ, overdraw, shadow cascades, shadow maps | `debug_views::*` |
| Changes while the game runs | Materials, shadows that are switched off and on, objects that stop | `changes::*` |
| Every combination of features | | `pipeline::every_feature_combination_renders` |
| Every setting of a slot changes the picture | Shadows, contact shadows, ambient occlusion, reflections, bloom, FXAA. A setting changed while the game runs gives the picture of a fresh start | `settings::*` |
| Features of the game | At three points of the frame, and the game's own ambient occlusion (REQ-RND-030) | `game_features::*` |
| Times of every pass | On the CPU and the GPU, switched on while the game runs (REQ-RND-014) | `pass_times::*` |
| Counts of every frame | Draw calls, triangles, new GPU objects and uploads, checked in CI (REQ-RND-013) | `crates/vibe-engine/tests/frame_counts.rs` |
| Shaders read from the sources | In a build for development: a changed file makes again the passes that read it, and one that does not compile keeps the last ones (REQ-RND-074, ADR-0121) | `crates/vibe-engine/tests/shader_sources.rs` |
| A scene drawn into a texture of a program | For the editor's viewport; says what the picture shows and what is missing in it, and when it has settled (REQ-RND-036, 037, 053) | `scene_renderer::*`, `scene_depth::*`, `scene_missing::*`, `settling::*` |

### 2D

See `docs/decisions/ADR-0014-2d-games.md`.

| Feature | Notes | Tests |
|---|---|---|
| A frame without 3D objects | A colour reaches the screen as it is stored (REQ-RND-043) | `without_surface::*` |
| Sprites | A picture or a part of one at the place of an entity, in the order of their depth, with sheets and lists of frames (REQ-RND-044, 045, 050). Many sprites are few draw calls, and only what changed is sent (REQ-RND-067). A sprite can face the camera in a 3D scene (REQ-RND-068). No trail under TAA | `sprites::*` |
| Tile maps | Layers drawn in blocks; a changed tile makes only its block again (REQ-RND-065) | `sprites::tiles`, `sprites::tile_cost` |
| Layers that follow the camera by a part | Sprites and tile layers, on whole pixels of the art (REQ-RND-070) | `sprites::parallax`, `pixel_art::parallax` |
| Pixel art | Each pixel of the art is a square of whole pixels of the screen (REQ-RND-051). A view of a fixed size in pixels is shown by a whole factor with a border (REQ-RND-064) | `pixel_art::*`, `fixed_view::*` |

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

The demo's Archive and a sunlit copy of it, the showcase scene, are timed on the same GPU in [the measurement of 2026-12-22](../measurements/2026-12-showcase/README.md) (#1256).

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

"Finding 17" and the like are findings in the [engine review of 2026-12-02](../research/engine-review-2026-12-02.md), not issues. A problem without an issue number has none on purpose: the issues of a step of the [roadmap](../roadmap/render-engine.md) are written shortly before it starts.

**Wrong result**

- Objects that move do not block or reflect indirect light, and are not in reflection probes. The bounced light of a lamp that moves follows it late (measured in #764), and evenly since REQ-RND-105. What is left of the repairs is part of the stability of the moving picture (#1353): #1324 and #1325.
- A reflection probe shows things inside its box as if they stood on its faces, and gets no sun shadows far from the camera (ADR-0095).
- The motion of transparent objects is not known to TAA.
- Only four point lights or 24 spot lights cast shadows.
- A frame that the GPU queue refuses is an error of the graph and is not counted, and the kept lamp maps, the ray scene and the timer take nothing of it (REQ-RND-107). Other passes still rely on what such a frame only recorded: the histories of the temporal pass and of the soft ray shadows, the kept sun cascades, the reflection probes, the probes at a change of scene and more (#1407). A lost device is not reported once and no renderer is made anew (#1408). In a game as it is today a refused frame with a live device ends the program, so these are met by a program that catches the error of the library.
- The comparison with the path tracer has no reflections in screen space, no TAA and no bloom. A mistake in how they work together with the light was found only by looking at pictures.
- Flicker has no measurement against a reference. Trails are measured in part: `vibe-reference motion` compares frames of a moving camera with the same view held still (#288). Otherwise only single cases are tested.
- A scene that is too large for the grid of probes gets one 52.5 m wide, with a probe every 2.5 m, that stays around a camera in the scene and lies where the view comes down into the scene otherwise (ADR-0100). Surfaces, near and far, have probes of their own there (ADR-0191); the light in the air still has the reach of the grid (#1510, #1511). A room inside such a scene can have a volume of probes (ADR-0119).
- The air of aerial perspective is not shadowed (#770).
- The highlights of normal maps miss limits A to D of their study (REQ-RND-057). The study is not repeated (maintainer, 2026-12-25).

**Settings without effect**

- `shadow_resolution` and `shadow_bias` on directional lights.
- Temporal anti-aliasing and indirect light have no settings. The grid of light clusters, the number of shadow maps of lamps, and the rays and probes of indirect light are fixed in the code.

The other settings without effect were removed in step 1 of ADR-0010 (#228): `features.gpu_culling`, `output.hdr`, `output.target_format`, `temporal` and `PipelineTemplate::Hybrid`, and the values of `DebugVisualization` that did nothing. Objects outside of the view are skipped on the CPU; there is no code that does it on the GPU.

**Missing**

- Shadows in the air of the sky (#770).
- Decals (#818).
- Lights for sprites: decided in ADR-0078, not built.
- Skinning, MSAA and motion blur.

**Performance**

- Point and spot lamps retain unchanged shadow layers. One moving caster redraws all casters on each affected face (REQ-RND-092). In a browser no layer is retained: the library cannot say there whether the queue took a frame (#1422).
- Ambient occlusion takes 1.4 ms in Sponza. REQ-RND-017 allows 1.2 ms, and the limit stays.
- REQ-RND-024 (#482). The [six-object M5 measurement](../measurements/2026-12-m5-lamps/README.md) found 0.736 ms more per frame for 1,024 lamps across the path. Nine of 300 views exceeded 1 ms. The earlier 1.1 ms used a different fixture.
- REQ-RND-035 (#382). `objects-10000` was 4.4% slower on 2026-12-12, where 3% is allowed. Measured again on 2026-12-20 with a reconstructed pair of commits, every scene was within the limit on the Apple M5 and the RTX 2080 Super, and the maintainer accepted that for criterion 6.
- Resizing the window rebuilds all passes, except the measured indirect light and the exposure, which stay (finding 22).
- Reading the compressed textures of Sponza takes 0.43 to 0.66 s; REQ-RND-025 allows 0.5 s. Frames go on meanwhile, since loading left the main thread (REQ-ASSET-009).
