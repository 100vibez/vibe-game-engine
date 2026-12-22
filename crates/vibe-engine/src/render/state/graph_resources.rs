//! Transfer the prepared raster frame to its graph consumers.

use std::sync::Arc;
use vibe_renderer::pass::{PassResources, TargetViews};

pub(super) fn sync_graph_frame_resources(target: &mut PassResources, source: &PassResources) {
    target.target_size = source.target_size;
    target.frame_index = source.frame_index;
    target.delta_time = source.delta_time;
    target.surface_format = source.surface_format;
    target.objects.clone_from(&source.objects);
    target.ray_snapshot.clone_from(&source.ray_snapshot);
    target.sprites.clone_from(&source.sprites);
    target.world_text.clone_from(&source.world_text);
    target.camera_lists = Arc::clone(&source.camera_lists);
    target.light_version = source.light_version;
    target
        .reflection_probes
        .clone_from(&source.reflection_probes);
    target.probe_volumes = Arc::clone(&source.probe_volumes);
    target.camera_view = source.camera_view;
    target.camera_projection = source.camera_projection;
    target.camera_projection_unjittered = source.camera_projection_unjittered;
    target.camera_near = source.camera_near;
    target.camera_far = source.camera_far;
    target.shadow_light_direction = source.shadow_light_direction;
    target
        .local_shadow_matrices
        .clone_from(&source.local_shadow_matrices);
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
    target.outputs = std::cell::RefCell::default();

    // Copy camera history for motion vectors
    target.prev_view = source.prev_view;
    target.prev_view_proj = source.prev_view_proj;
    target.jitter_offset = source.jitter_offset;
    target.taa_frame_index = source.taa_frame_index;
}
