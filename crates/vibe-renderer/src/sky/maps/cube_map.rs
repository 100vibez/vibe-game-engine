//! A cube map of the sky that the GPU draws into.

use std::sync::Arc;

use wgpu::{Device, Texture, TextureView, TextureViewDimension};

use super::FORMAT;
use crate::work::CountedDevice;

/// A cube map that is drawn by the GPU.
pub(super) struct CubeMap {
    pub(super) texture: Texture,
    pub(super) view: Arc<TextureView>,
}

impl CubeMap {
    pub(super) fn new(device: &Device, label: &str, size: u32, levels: u32) -> Self {
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: Some(TextureViewDimension::Cube),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        Self {
            texture,
            view: Arc::new(view),
        }
    }

    pub(super) fn level(&self, level: u32) -> TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    }
}
