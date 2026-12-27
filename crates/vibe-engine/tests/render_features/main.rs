//! Automated rendering tests.
//!
//! Every test renders a small scene offscreen through the same code path as
//! `Game`, then measures specific points of the image. A test fails when its
//! feature is broken or has no visible effect.
//!
//! Images are written to `target/render-tests/` for visual review. Without a
//! GPU adapter the tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod activation;
mod active_camera;
mod aerial_perspective;
mod air_beside_a_door;
mod air_model;
mod ambient_occlusion;
mod beams;
mod before_rounding;
mod blended_order;
mod bloom;
mod camera_and_meshes;
mod camera_lens;
mod camera_view;
mod changes;
mod common;
mod daylight;
mod daylight_picture;
mod debug_views;
mod dithering;
mod even_light;
mod even_light_limits;
mod exposure;
mod fixed_view;
mod game_features;
mod glow_at_the_edge;
mod glowing_bulbs;
mod glowing_cost;
mod glowing_shapes;
#[path = "../gpu_driver/mod.rs"]
mod gpu_driver;
mod hidden_repeats;
mod highlights;
mod horizon;
mod indirect_light;
mod kept_lamp_maps;
mod lamp_bodies;
mod lamp_exclusions;
mod lamp_map_cost;
mod lamp_map_stripes;
mod lamps;
mod large_shapes;
mod level_water;
mod light_around_air;
mod light_before_the_picture;
mod light_over_time;
mod lighting;
mod lit_air;
mod lit_fog;
mod local_exposure;
mod materials;
mod menus;
mod models;
mod neighbour_lamp_cost;
mod normal_bits;
mod normal_green;
mod orthographic;
mod orthographic_view;
mod pass_times;
mod pipeline;
mod pixel_art;
mod post_processing;
mod probe_exposure;
mod probe_grid;
mod probe_history;
mod probe_material;
mod probe_material_volumes;
mod probe_small_moves;
mod probe_volumes;
mod probe_walk;
mod read_once;
mod reference;
mod reflection_cones;
mod reflection_probes;
mod scene_bloom;
mod scene_depth;
mod scene_film;
mod scene_grade;
mod scene_missing;
mod scene_renderer;
mod scene_tone_curve;
mod settings;
mod settling;
mod shadow_maps;
mod shadows;
mod sized_lamp_maps;
mod sky_table;
mod small_lamps;
mod sprites;
mod sun_shadow_reach;
mod temporal;
mod text_in_world;
mod text_on_screen;
mod texture_mapping;
mod texture_settings;
mod textures;
mod thin_edges;
mod thin_floor;
mod view_menus;
mod without_surface;
