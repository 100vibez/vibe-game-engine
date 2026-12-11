//! Renders the shadow maps of point and spot lights.

use std::sync::{Arc, Mutex};

use wgpu::{
    Device, LoadOp, Operations, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp,
    Texture, TextureViewDescriptor, TextureViewDimension,
};

use crate::culling::Frustum;
use crate::local_shadows::LocalShadowUniform;
use crate::objects::SurfaceKind;
use crate::shadow::{light_bytes, ShadowPipeline, LIGHT_SIZE, SHADOW_DEPTH_FORMAT};
use crate::texture_utils::DefaultTextures;

use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::work::CountedDevice;

/// Renders one depth layer for each entry of
/// [`PassResources::local_shadow_matrices`].
pub struct LocalShadowPass {
    pipeline: ShadowPipeline,
    default_textures: DefaultTextures,
    resolution: u32,
    state: Mutex<State>,
}

struct State {
    /// Depth texture array, replaced when more layers are needed.
    maps: Texture,
    /// The matrices of all layers, for the passes that read the maps.
    uniform: KeptUniform,
    /// The view and projection of each layer, for drawing it. One more is made when a frame
    /// has more layers than any before.
    lights: Vec<KeptUniform>,
}

impl LocalShadowPass {
    /// Creates the pass with the given size for each shadow map.
    #[must_use]
    pub fn new(device: &Device, queue: &wgpu::Queue, resolution: u32) -> Self {
        Self {
            pipeline: ShadowPipeline::new(device),
            default_textures: DefaultTextures::new(device, queue),
            resolution,
            state: Mutex::new(State {
                maps: create_maps(device, resolution, 1),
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

fn create_maps(device: &Device, resolution: u32, layers: u32) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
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
    })
}

impl Node for LocalShadowPass {
    fn name(&self) -> &str {
        "local_shadows"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let matrices = &resources.local_shadow_matrices;
        let mut state = self.state.lock().expect("local shadow maps lock poisoned");
        let state = &mut *state;
        if state.maps.depth_or_array_layers() < matrices.len() as u32 {
            state.maps = create_maps(ctx.device, self.resolution, matrices.len() as u32);
        }
        while state.lights.len() < matrices.len() {
            let light = KeptUniform::new(ctx.device, "Local Shadow Light", LIGHT_SIZE);
            state.lights.push(light);
        }

        let uniform = LocalShadowUniform::new(matrices, self.resolution);
        state.uniform.write(ctx.queue, bytemuck::bytes_of(&uniform));
        let maps = &state.maps;
        let all_layers = maps.create_view(&TextureViewDescriptor {
            label: Some("Local Shadow Maps View"),
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        {
            let mut outputs = resources.outputs.borrow_mut();
            outputs.lamp_shadows = Some(Arc::clone(state.uniform.buffer()));
            outputs.lamp_shadow_maps = Some(Arc::new(all_layers));
        }

        let table = resources.object_table()?;
        let untextured = self
            .pipeline
            .create_untextured(ctx.device, &self.default_textures);

        for ((layer, matrix), buffer) in matrices.iter().enumerate().zip(&mut state.lights) {
            let view = maps.create_view(&TextureViewDescriptor {
                label: Some("Local Shadow Map Layer"),
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            buffer.write(ctx.queue, &light_bytes(matrix));
            let light = self.pipeline.create_light(ctx.device, buffer.buffer());
            let frustum = Frustum::from_view_proj(matrix);
            let list = table.list(ctx.queue, None, |object| {
                object.kind != SurfaceKind::Transparent
                    && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
            });

            let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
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
                .draw(&mut pass, &table, &list, &light, &untextured);
        }
        Ok(())
    }
}
