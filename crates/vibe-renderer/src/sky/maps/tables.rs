//! The tables of the air that the sky without a picture reads (Hillaire 2020): the part of
//! the light that passes, and the light that is scattered more than once. They depend on the
//! air only, so they are drawn once.

use bytemuck::Zeroable;
use wgpu::{Device, Queue, Sampler, Texture, TextureView};

use super::pipelines::{Inputs, Pipelines};
use super::{Params, FORMAT};
use crate::work::CountedDevice;

/// The size of the table of the transmittance, as Hillaire uses it.
const TRANSMITTANCE_SIZE: [u32; 2] = [256, 64];
/// The size of the table of the light that is scattered more than once.
const MULTIPLE_SIZE: [u32; 2] = [32, 32];

pub(super) struct AirTables {
    transmittance: TextureView,
    multiple: TextureView,
    sampler: Sampler,
}

impl AirTables {
    /// Makes the tables and draws them. `cube` is any cube map, which the drawing binds and
    /// does not read.
    pub fn new(device: &Device, queue: &Queue, pipelines: &Pipelines, cube: &TextureView) -> Self {
        let transmittance = table(device, "Transmittance of the Air", TRANSMITTANCE_SIZE);
        let multiple = table(device, "Light Scattered More Than Once", MULTIPLE_SIZE);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Tables of the Air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let tables = Self {
            transmittance: view(&transmittance),
            multiple: view(&multiple),
            sampler,
        };
        tables.draw(device, queue, pipelines, cube);
        tables
    }

    /// The table of the transmittance, and that of the light scattered more than once.
    pub fn views(&self) -> [&TextureView; 2] {
        [&self.transmittance, &self.multiple]
    }

    pub fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    fn draw(&self, device: &Device, queue: &Queue, pipelines: &Pipelines, cube: &TextureView) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Tables of the Air"),
        });
        // The tables read no numbers, and they are drawn once.
        let params = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Tables of the Air"),
            contents: bytemuck::bytes_of(&Params::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        // A table is never read while it is drawn: the other one stands in for it.
        let tables = [
            (
                &pipelines.transmittance,
                &self.transmittance,
                &self.multiple,
            ),
            (&pipelines.multiple, &self.multiple, &self.transmittance),
        ];
        for (pipeline, target, other) in tables {
            let group = pipelines.bind_group(device, &params, &self.inputs(other, cube));
            pipelines.draw(&mut encoder, pipeline, target, &group, 0..1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

impl AirTables {
    /// What the drawing of the other table binds, with `other` in place of every table.
    fn inputs<'a>(&'a self, other: &'a TextureView, cube: &'a TextureView) -> Inputs<'a> {
        Inputs {
            picture: other,
            sky: cube,
            sampler: &self.sampler,
            tables: [other, other],
            table_sampler: &self.sampler,
        }
    }
}

fn table(device: &Device, label: &str, [width, height]: [u32; 2]) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn view(texture: &Texture) -> TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
