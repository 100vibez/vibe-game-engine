//! Renders the shadow maps of point and spot lights.

mod retained;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};

use wgpu::{
    BindGroup, Device, LoadOp, Operations, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    StoreOp, Texture, TextureView, TextureViewDescriptor, TextureViewDimension,
};

use crate::culling::Frustum;
use crate::local_shadows::{layers_to_keep, LocalShadowUniform};
use crate::objects::{SurfaceKind, Viewer};
use crate::shadow::{ShadowLight, ShadowPipeline, SHADOW_DEPTH_FORMAT};
use crate::texture_utils::DefaultTextures;

use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// Renders one depth layer for each entry of
/// [`PassResources::local_shadow_matrices`].
pub struct LocalShadowPass {
    pipeline: ShadowPipeline,
    /// For materials without textures.
    untextured: BindGroup,
    resolution: u32,
    state: Mutex<State>,
}

struct State {
    kept: retained::Retained,
    /// Depth texture array, replaced when more layers are needed.
    maps: Texture,
    /// All layers of `maps`, for the passes that read them.
    all_layers: Arc<TextureView>,
    /// The matrices of all layers, for the passes that read the maps.
    uniform: KeptUniform,
    /// The view and projection of each layer, for drawing it. One more is made when a frame
    /// has more layers than any before.
    lights: Vec<ShadowLight>,
}

impl LocalShadowPass {
    /// Creates the pass with the given size for each shadow map.
    #[must_use]
    pub fn new(device: &Device, queue: &wgpu::Queue, resolution: u32) -> Self {
        let pipeline = ShadowPipeline::new(device);
        let (maps, all_layers) = create_maps(device, resolution, 1);
        Self {
            untextured: pipeline.create_untextured(device, &DefaultTextures::new(device, queue)),
            pipeline,
            resolution,
            state: Mutex::new(State {
                kept: retained::Retained::default(),
                maps,
                all_layers,
                uniform: KeptUniform::new(
                    device,
                    "Local Shadow Uniform Buffer",
                    std::mem::size_of::<LocalShadowUniform>(),
                ),
                lights: Vec::new(),
            }),
        }
    }
}

fn create_maps(device: &Device, resolution: u32, layers: u32) -> (Texture, Arc<TextureView>) {
    let maps = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Local Shadow Maps"),
        size: wgpu::Extent3d {
            width: resolution,
            height: resolution,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SHADOW_DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let all_layers = maps.create_view(&TextureViewDescriptor {
        label: Some("Local Shadow Maps View"),
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    });
    (maps, Arc::new(all_layers))
}

impl Node for LocalShadowPass {
    fn name(&self) -> &str {
        "local_shadows"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let table = resources.object_table()?;
        let matrices = &resources.local_shadow_matrices;
        let mut state = self.state.lock().expect("local shadow maps lock poisoned");
        let state = &mut *state;
        let layers = layers_to_keep(matrices.len());
        let new_array = state.maps.depth_or_array_layers() < layers as u32
            || state.kept.needs_isolation(resources);
        if new_array {
            (state.maps, state.all_layers) =
                create_maps(ctx.device, self.resolution, layers.max(1) as u32);
        }
        while state.lights.len() < layers {
            let light = self.pipeline.create_light(ctx.device, "Local Shadow Light");
            state.lights.push(light);
        }

        let uniform = LocalShadowUniform::new(matrices, self.resolution);
        state.uniform.write(ctx.queue, bytemuck::bytes_of(&uniform));
        let maps = &state.maps;
        {
            let mut outputs = resources.outputs.borrow_mut();
            outputs.lamp_shadows = Some(Arc::clone(state.uniform.buffer()));
            outputs.lamp_shadow_maps = Some(Arc::clone(&state.all_layers));
        }

        let reset = state.kept.begin(resources, &table, new_array);
        for ((layer, matrix), light) in matrices.iter().enumerate().zip(&mut state.lights) {
            let Some(reason) = state.kept.layer(layer, resources, &table, reset) else {
                continue;
            };
            crate::work::count_lamp_map(reason);
            let view = maps.create_view(&TextureViewDescriptor {
                label: Some("Local Shadow Map Layer"),
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let light = light.write(ctx.queue, matrix);
            let frustum = Frustum::from_view_proj(matrix);
            let excluded = resources
                .local_shadow_exclusions
                .get(layer)
                .and_then(Option::as_ref);
            let viewer = Viewer::of_lamp(matrix);
            let list = table.list_for(ctx.queue, None, viewer, |object| {
                object.kind != SurfaceKind::Transparent
                    && !excluded.is_some_and(|set| set.contains(&object.entity))
                    && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
            });

            let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
                label: Some("Local Shadow Map Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.pipeline
                .draw(&mut pass, &table, &list, light, &self.untextured);
        }
        Ok(())
    }
}
