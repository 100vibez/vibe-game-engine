//! The tables of the air that the sky without a picture reads (Hillaire 2020): the part of
//! the light that passes, the light that is scattered more than once, and the light of the
//! sky on the ground (Bruneton and Neyret 2008, equation 15). They depend on the air only,
//! so they are drawn once.

use std::sync::Arc;

use bytemuck::Zeroable;
use wgpu::{Device, Queue, Sampler, Texture, TextureView};

use super::pipelines::{Inputs, Pipelines};
use super::{Params, FORMAT};
use crate::work::CountedDevice;

/// The size of the table of the transmittance, as Hillaire uses it.
const TRANSMITTANCE_SIZE: [u32; 2] = [256, 64];
/// The size of the table of the light that is scattered more than once.
const MULTIPLE_SIZE: [u32; 2] = [32, 32];
/// The size of the table of the light of the sky on the ground: one texel per 3.2 degrees
/// of the height of the sun.
const GROUND_SIZE: [u32; 2] = [64, 1];

/// The tables of the air, and the sampler that reads them. The pass of the air between the
/// camera and the surfaces reads them too (ADR-0072).
pub(super) struct AirTables {
    transmittance: Arc<TextureView>,
    multiple: Arc<TextureView>,
    ground: Arc<TextureView>,
    sampler: Arc<Sampler>,
}

impl AirTables {
    /// Makes the tables and draws them. `cube` is any cube map, which the drawing binds and
    /// does not read.
    pub fn new(device: &Device, queue: &Queue, pipelines: &Pipelines, cube: &TextureView) -> Self {
        let transmittance = table(device, "Transmittance of the Air", TRANSMITTANCE_SIZE);
        let multiple = table(device, "Light Scattered More Than Once", MULTIPLE_SIZE);
        let ground = table(device, "Light of the Sky on the Ground", GROUND_SIZE);
        let sampler = Arc::new(device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Tables of the Air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        }));
        let tables = Self {
            transmittance: view(&transmittance),
            multiple: view(&multiple),
            ground: view(&ground),
            sampler,
        };
        tables.draw(device, queue, pipelines, cube);
        tables
    }

    /// The table of the transmittance, that of the light scattered more than once, and that
    /// of the light of the sky on the ground.
    pub fn views(&self) -> [&TextureView; 3] {
        [&*self.transmittance, &*self.multiple, &*self.ground]
    }

    pub fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// The three tables, in the order of [`Self::views`], and their sampler, to be kept by
    /// another owner.
    pub fn shared(&self) -> ([Arc<TextureView>; 3], Arc<Sampler>) {
        let tables = [&self.transmittance, &self.multiple, &self.ground].map(Arc::clone);
        (tables, Arc::clone(&self.sampler))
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
        // Each table reads those drawn before it. A table is never read while it is drawn,
        // and one that is not drawn yet is not read: another one stands in for it.
        let (transmittance, multiple) = (&*self.transmittance, &*self.multiple);
        let tables = [
            (&pipelines.transmittance, transmittance, [multiple; 3]),
            (&pipelines.multiple, multiple, [transmittance; 3]),
            (
                &pipelines.ground,
                &*self.ground,
                [transmittance, multiple, transmittance],
            ),
        ];
        for (pipeline, target, read) in tables {
            let group = pipelines.bind_group(device, &params, &self.inputs(read, cube));
            pipelines.draw(&mut encoder, pipeline, target, &group, 0..1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

impl AirTables {
    /// What the drawing of a table binds: the tables `read`, one of which stands in for the
    /// picture.
    fn inputs<'a>(&'a self, read: [&'a TextureView; 3], cube: &'a TextureView) -> Inputs<'a> {
        Inputs {
            picture: read[0],
            sky: cube,
            sampler: &self.sampler,
            tables: read,
            table_sampler: &self.sampler,
        }
    }
}

/// A table of `width` × `height` texels that is drawn and then read.
pub(super) fn table(device: &Device, label: &str, [width, height]: [u32; 2]) -> Texture {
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

fn view(texture: &Texture) -> Arc<TextureView> {
    Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}
