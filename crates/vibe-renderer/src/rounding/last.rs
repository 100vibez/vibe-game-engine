//! The rounding in a pass that takes the tone mapped picture to the display: fast smoothing,
//! or the copy after a feature of the game. Tone mapping then leaves the picture as light,
//! and this pass rounds it, once, after the film grain (REQ-RND-108, ADR-0188).

use std::sync::OnceLock;

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, TextureFormat, TextureView};

use super::{numbers, steps_of, tile_entry, tile_view, Dithering};
use crate::pass::NodeContext;
use crate::work::{CountedDevice, CountedQueue};

/// What `fxaa.wgsl` reads of the way to the display.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ToDisplay {
    /// The steps of the target, or 0 for no noise, and the first texel of the tile.
    rounding: [f32; 2],
    /// 1 where the shader encodes to sRGB, 0 where the target does.
    encode_srgb: f32,
    padding: f32,
}

/// The layout of the bind group: the numbers, and the tile of the noise.
pub(crate) fn layout(device: &Device) -> BindGroupLayout {
    let numbers = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("To The Display"),
        entries: &[numbers, tile_entry(1)],
    })
}

/// What the last pass keeps for the rounding: the steps of the display, the choice of the
/// noise, and the tile, which is made when the pass first runs.
pub(crate) struct LastRounding {
    layout: BindGroupLayout,
    numbers: Buffer,
    tile: OnceLock<TextureView>,
    format: TextureFormat,
    noise: Dithering,
}

impl LastRounding {
    /// For a pass that draws into `format`, with the noise that a project has by default.
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let numbers = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("To The Display"),
            size: std::mem::size_of::<ToDisplay>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout: layout(device),
            numbers,
            tile: OnceLock::new(),
            format,
            noise: Dithering::default(),
        }
    }

    /// Chooses the noise.
    pub fn set(&mut self, noise: Dithering) {
        self.noise = noise;
    }

    /// The bind group for the frame with the number `frame`.
    pub fn group(&self, ctx: &mut NodeContext<'_>, frame: u64) -> BindGroup {
        let to_display = ToDisplay {
            rounding: numbers(steps_of(self.format), self.noise, frame),
            encode_srgb: if self.format.has_srgb_suffix() {
                0.0
            } else {
                1.0
            },
            padding: 0.0,
        };
        ctx.queue
            .upload_buffer(&self.numbers, 0, bytemuck::bytes_of(&to_display));
        let tile = self.tile.get_or_init(|| tile_view(ctx.device, ctx.queue));
        ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("To The Display"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.numbers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(tile),
                },
            ],
        })
    }
}
