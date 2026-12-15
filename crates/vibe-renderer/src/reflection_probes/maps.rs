//! The textures of the probes: one cube array for all of them, and the cube and the depth that
//! a side is drawn into.

use std::sync::Arc;

use wgpu::{Device, Texture, TextureView, TextureViewDimension};

use super::{CAPTURE_LEVELS, PROBE_LEVELS, PROBE_SIZE};
use crate::sky::MAP_FORMAT;
use crate::work::CountedDevice;

/// The format of the depth of a drawn side.
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The cubes of the probes, and what a probe is drawn into.
pub(crate) struct ProbeMaps {
    /// One cube for each probe, with the levels of the mirrored sky.
    pub array: Texture,
    /// All of them, for reading.
    pub array_view: Arc<TextureView>,
    /// The cube that a probe is drawn into, with all its levels.
    pub drawn: Texture,
    /// The same, for reading.
    pub drawn_view: TextureView,
    /// Each side of its first level, to draw into.
    pub sides: Vec<TextureView>,
    /// The depth of a side.
    pub depth: TextureView,
}

impl ProbeMaps {
    /// The textures for `cubes` probes.
    pub fn new(device: &Device, cubes: u32) -> Self {
        let (cubes, array_dimension) = (cubes.max(1), TextureViewDimension::CubeArray);
        let array = cube_texture(
            device,
            "Reflection Probes",
            (cubes, PROBE_LEVELS),
            array_dimension,
        );
        let array_view = array.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::CubeArray),
            ..Default::default()
        });
        let drawn = cube_texture(
            device,
            "Reflection Probe Drawn",
            (1, CAPTURE_LEVELS),
            TextureViewDimension::Cube,
        );
        let drawn_view = drawn.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        let sides = (0..6).map(|side| face(&drawn, side, 0)).collect();
        let depth = device
            .make_texture(&wgpu::TextureDescriptor {
                label: Some("Reflection Probe Depth"),
                size: wgpu::Extent3d {
                    width: PROBE_SIZE,
                    height: PROBE_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            array_view: Arc::new(array_view),
            array,
            drawn,
            drawn_view,
            sides,
            depth,
        }
    }

    /// The number of cubes that the array holds.
    pub fn cubes(&self) -> usize {
        (self.array.depth_or_array_layers() / 6) as usize
    }
}

/// A view of one side of a level of a cube texture, to draw into.
pub(crate) fn face(texture: &Texture, layer: u32, level: u32) -> TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: layer,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

/// A view of one level of the first cube of a texture, to read.
pub(crate) fn level(texture: &Texture, level: u32) -> TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        base_mip_level: level,
        mip_level_count: Some(1),
        array_layer_count: Some(6),
        ..Default::default()
    })
}

/// A texture of `cubes` cubes with `levels` levels, read as `dimension`.
fn cube_texture(
    device: &Device,
    label: &str,
    (cubes, levels): (u32, u32),
    dimension: TextureViewDimension,
) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: PROBE_SIZE,
            height: PROBE_SIZE,
            depth_or_array_layers: 6 * cubes,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: MAP_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: Some(dimension),
    })
}
