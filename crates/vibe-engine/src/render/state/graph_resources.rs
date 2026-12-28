//! Transfer the prepared raster frame to its graph consumers.

use std::sync::Arc;
use vibe_renderer::pass::{FrameSettings, PassResources, TargetViews};
use vibe_renderer::{DebugVisualization, QualityTier, RenderConfig, SunShadows};

pub(super) fn sync_graph_frame_resources(target: &mut PassResources, source: &PassResources) {
    target.target_size = source.target_size;
    target.frame_index = source.frame_index;
    target.delta_time = source.delta_time;
    target.surface_format = source.surface_format;
    sync_scene_inputs(target, source);
    target.camera_lists = Arc::clone(&source.camera_lists);
    target.lights = Arc::clone(&source.lights);
    target.sky_version = source.sky_version;
    target.light_version = source.light_version;
    target.lamp_maps_version = source.lamp_maps_version;
    target.reflection_probes = source.reflection_probes.after(target.outputs.take());
    target.probe_volumes = Arc::clone(&source.probe_volumes);
    target.camera_view = source.camera_view;
    target.camera_projection = source.camera_projection;
    target.camera_projection_unjittered = source.camera_projection_unjittered;
    target.lens = source.lens;
    target.film = source.film;
    target.camera_near = source.camera_near;
    target.camera_far = source.camera_far;
    target.shadow_owners.clone_from(&source.shadow_owners);
    target.shadow_world = source.shadow_world;
    target
        .shadow_submission
        .clone_from(&source.shadow_submission);
    target.submission.clone_from(&source.submission);
    target.shadow_light_direction = source.shadow_light_direction;
    target
        .local_shadow_matrices
        .clone_from(&source.local_shadow_matrices);
    target
        .local_shadow_exclusions
        .clone_from(&source.local_shadow_exclusions);
    target.lamp_exclusions.clone_from(&source.lamp_exclusions);
    target.camera_position = source.camera_position;
    target.ibl_bind_group = source.ibl_bind_group.clone();
    target.sky_view = source.sky_view.clone();
    target.sky_table = source.sky_table.clone();
    target.sky_matt = source.sky_matt.clone();
    target.ibl_prefilter_view = source.ibl_prefilter_view.clone();
    target.ibl_prefilter_sampler = source.ibl_prefilter_sampler.clone();
    target.air.clone_from(&source.air);
    target.settings = source.settings.clone();
    target.view.clone_from(&source.view);
    target.scene.clone_from(&source.scene);
    target.targets = TargetViews::default();

    // Copy camera history for motion vectors
    target.prev_view = source.prev_view;
    target.prev_view_proj = source.prev_view_proj;
    target.jitter_offset = source.jitter_offset;
    target.taa_frame_index = source.taa_frame_index;
}

fn sync_scene_inputs(target: &mut PassResources, source: &PassResources) {
    target.water = source.water;
    target.objects.clone_from(&source.objects);
    target.ray_snapshot.clone_from(&source.ray_snapshot);
    target.ray_lamp = source.ray_lamp;
    target.sprites.clone_from(&source.sprites);
    target.world_text.clone_from(&source.world_text);
}

/// What the passes draw with: the configuration, the debug view that the environment asks
/// for, the way to smooth edges that the game starts with, and the shadow cascades.
pub(super) fn frame_settings(config: &RenderConfig) -> FrameSettings {
    let mut config = config.clone();
    if let Ok(mode) = std::env::var("VIBE_DEBUG_MODE") {
        config.debug.mode = match mode.to_ascii_lowercase().as_str() {
            "shadow_cascades" => Some(DebugVisualization::ShadowCascades),
            "shadow_atlas" => Some(DebugVisualization::ShadowAtlas),
            "hiz" => Some(DebugVisualization::HiZ),
            "depth" => Some(DebugVisualization::Depth),
            "overdraw" => Some(DebugVisualization::Overdraw),
            _ => config.debug.mode,
        };
    }
    if let Ok(mip) = std::env::var("VIBE_DEBUG_HIZ_MIP") {
        if let Ok(mip) = mip.parse::<u32>() {
            config.debug.hiz_mip = mip;
        }
    }
    if config.ray_shadows.is_some() && config.lamp_shadows == vibe_renderer::LampShadows::None {
        config.lamp_shadows = vibe_renderer::LampShadows::of(QualityTier::High);
    }
    let cascades = match config.sun_shadows {
        SunShadows::Cascades(cascades) => cascades,
        SunShadows::None => QualityTier::default().csm_config(),
    };
    FrameSettings {
        anti_aliasing: config.anti_aliasing(),
        cascades,
        config,
    }
}
