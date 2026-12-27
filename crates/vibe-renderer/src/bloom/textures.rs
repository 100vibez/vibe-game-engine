//! The textures of the glow, which are wider than the picture when what is beside it counts.

use std::sync::Arc;

use wgpu::{Buffer, Device, TextureView};

use super::beside::{Beside, Canvas};
use super::settings::border;
use super::{BloomParams, BloomPipeline};
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::pipeline_builder::Unmade;
use crate::work::{CountedDevice, CountedQueue};

impl BloomPipeline {
    /// Creates intermediate textures for bloom mip chain.
    pub(super) fn create_textures(&mut self, device: &Device) {
        self.canvas = self.wanted_canvas();
        if self.canvas.border == 0 {
            self.beside = None;
        } else if let Some(beside) = &mut self.beside {
            beside.fit(self.canvas);
        } else {
            self.beside = Some(Beside::new(device, self.canvas));
        }
        self.mip_textures.clear();
        self.mip_views.clear();
        self.downsample_params.clear();
        self.upsample_params.clear();

        let mip_count = self.weights.len();

        // Create textures for each mip level
        let (width, height) = self.canvas.wide();
        let mut mip_width = width / 2;
        let mut mip_height = height / 2;

        for i in 0..mip_count {
            // Ensure minimum size
            mip_width = mip_width.max(1);
            mip_height = mip_height.max(1);

            let texture = device.make_texture(&wgpu::TextureDescriptor {
                label: Some(&format!("Bloom Mip {i}")),
                size: wgpu::Extent3d {
                    width: mip_width,
                    height: mip_height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });

            let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));

            self.mip_textures.push(texture);
            self.mip_views.push(view);

            mip_width /= 2;
            mip_height /= 2;
        }
    }

    /// The size that the settings and the picture ask for.
    pub(super) fn wanted_canvas(&self) -> Canvas {
        Canvas {
            width: self.width,
            height: self.height,
            border: border(self.height, self.settings.edge),
        }
    }

    /// Makes the textures again when the settings ask for others.
    pub(super) fn fit_textures(&mut self, device: &Device) {
        if self.mip_views.len() != self.weights.len() || self.canvas != self.wanted_canvas() {
            self.create_textures(device);
        }
    }

    /// What the passes read as the small picture beside the picture.
    pub(super) fn small_picture(&self) -> &TextureView {
        let beside = self.beside.as_ref().and_then(Beside::view);
        beside.unwrap_or(&self.nothing_beside)
    }

    /// The pipelines for what glows beside the picture that a frame needs for the first time.
    pub(crate) fn unmade_beside(&self, resources: &PassResources) -> Option<Unmade> {
        self.beside.as_ref()?.unmade(resources, self.smoothed)
    }

    /// Draws what glows beside the picture of this frame, for the next [`Self::render`].
    pub(crate) fn draw_beside(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        exposure: &Buffer,
    ) -> Result<(), NodeError> {
        self.fit_textures(ctx.device);
        let Some(beside) = &mut self.beside else {
            return Ok(());
        };
        let before = beside.sides();
        beside.draw(ctx, resources, (exposure, self.smoothed))?;
        // Parameters that are made later in this frame have the sides already.
        let first = self.downsample_params.first();
        if let Some(first) = first.filter(|_| beside.sides() != before) {
            let place = std::mem::offset_of!(BloomParams, sides) as u64;
            let sides = beside.sides();
            ctx.queue
                .upload_buffer(first, place, bytemuck::bytes_of(&sides));
        }
        Ok(())
    }
}
