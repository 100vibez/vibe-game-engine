//! Pack the alpha of the actual raster texture views. This keeps imported/compressed
//! textures and the material fallback on the same path as raster drawing, without CPU
//! decompression or a binding array of arbitrary material textures.

use wgpu::{AddressMode, Buffer, BufferUsages, CommandEncoder, Device, FilterMode, TextureView};

use super::materials::{header, sampling_flags, validate_parameters, NO_COVERAGE, WORDS};
use super::{geometry::check_size, pipeline::RayPipelines, RayError};
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;
use crate::Material;

/// The raster base-colour view at mip zero and its sampling settings.
#[derive(Clone, Copy)]
pub struct RasterCoverage<'a> {
    pub view: &'a TextureView,
    pub size: [u32; 2],
    pub filter: FilterMode,
    pub edges: AddressMode,
}

/// Material data and the texture actually bound by raster drawing. Absent coverage samples
/// white, exactly as the default base-colour texture does.
#[derive(Clone, Copy)]
pub struct RasterRayMaterial<'a> {
    pub material: &'a Material,
    pub coverage: Option<RasterCoverage<'a>>,
}

impl<'a> RasterRayMaterial<'a> {
    /// A material with its current raster coverage, if a colour texture is present.
    #[must_use]
    pub fn new(material: &'a Material, coverage: Option<RasterCoverage<'a>>) -> Self {
        Self { material, coverage }
    }

    pub(super) fn masked(self) -> bool {
        self.material
            .alpha_cutoff
            .is_some_and(|cutoff| cutoff > 0.0)
    }
}

pub(super) struct PackJob<'a> {
    pub coverage: RasterCoverage<'a>,
    pub offset: u32,
}

struct RasterRecords<'a> {
    headers: Vec<u32>,
    jobs: Vec<PackJob<'a>>,
    words: u32,
}

impl<'a> RasterRecords<'a> {
    fn new(device: &Device, sources: &[RasterRayMaterial<'a>]) -> Result<Self, RayError> {
        let count = sources
            .len()
            .checked_mul(WORDS)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| RayError::Limit("raster ray material count".into()))?;
        check_size(
            device,
            "raster ray material headers",
            u64::from(count.max(1)) * 4,
        )?;
        let mut records = Self {
            headers: Vec::with_capacity(count as usize),
            jobs: Vec::new(),
            words: count,
        };
        for &source in sources {
            validate_parameters(source.material)?;
            let (offset, size, flags) =
                if let Some(coverage) = source.coverage.filter(|_| source.masked()) {
                    let offset = records.plane(coverage)?;
                    (
                        offset,
                        coverage.size,
                        sampling_flags(coverage.filter, coverage.edges)?,
                    )
                } else {
                    (NO_COVERAGE, [0; 2], 0)
                };
            records
                .headers
                .extend(header(source.material, offset, size, flags));
        }
        check_size(
            device,
            "raster ray material coverage",
            u64::from(records.words.max(1)) * 4,
        )?;
        Ok(records)
    }

    fn plane(&mut self, coverage: RasterCoverage<'a>) -> Result<u32, RayError> {
        let [width, height] = coverage.size;
        let texels = width
            .checked_mul(height)
            .filter(|n| *n != 0)
            .ok_or_else(|| RayError::Scene("invalid raster alpha coverage dimensions".into()))?;
        if let Some(job) = self
            .jobs
            .iter()
            .find(|job| job.coverage.view == coverage.view)
        {
            return Ok(job.offset);
        }
        let offset = self.words;
        self.words = offset
            .checked_add(texels.div_ceil(4))
            .filter(|n| *n < NO_COVERAGE)
            .ok_or_else(|| RayError::Limit("raster alpha coverage words".into()))?;
        self.jobs.push(PackJob { coverage, offset });
        Ok(offset)
    }
}

pub(super) fn buffer(
    device: &Device,
    encoder: &mut CommandEncoder,
    pipelines: &RayPipelines,
    sources: &[RasterRayMaterial<'_>],
) -> Result<Buffer, RayError> {
    let records = RasterRecords::new(device, sources)?;
    if records.jobs.is_empty() {
        return super::geometry::storage(
            device,
            "Raster ray materials",
            &records.headers,
            BufferUsages::empty(),
        );
    }
    let result = device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Raster ray materials and coverage"),
        size: u64::from(records.words) * 4,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let headers = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Raster ray material headers"),
        contents: bytemuck::cast_slice(&records.headers),
        usage: BufferUsages::COPY_SRC,
    });
    encoder.copy_buffer_to_buffer(&headers, 0, &result, 0, headers.size());
    let packer = pipelines.alpha_pack(device);
    for job in &records.jobs {
        packer.encode(device, encoder, &result, job)?;
    }
    Ok(result)
}

#[derive(Debug)]
pub(super) struct AlphaPacker {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl AlphaPacker {
    pub fn new(device: &Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ray alpha packing layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                buffer_entry(1, wgpu::BufferBindingType::Storage { read_only: false }),
                buffer_entry(2, wgpu::BufferBindingType::Uniform),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ray alpha packing pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::shader::create_shader_module(
            device,
            &shader_file!("rays/pack_alpha.wgsl"),
            "Ray alpha packing",
        );
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Ray alpha packing"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("pack_alpha"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { layout, pipeline }
    }

    pub(super) fn encode(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        result: &Buffer,
        job: &PackJob<'_>,
    ) -> Result<(), RayError> {
        let [width, height] = job.coverage.size;
        let groups = (width * height).div_ceil(4).div_ceil(64);
        let limit = device.limits().max_compute_workgroups_per_dimension;
        let x = groups.min(limit);
        let y = groups.div_ceil(x);
        if y > limit {
            return Err(RayError::Limit("raster alpha dispatch count".into()));
        }
        let parameters = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ray alpha packing parameters"),
            contents: bytemuck::cast_slice(&[job.offset, width, height, x * 64]),
            usage: BufferUsages::UNIFORM,
        });
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ray alpha packing inputs"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(job.coverage.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: result.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: parameters.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Pack ray alpha"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(x, y, 1);
        Ok(())
    }
}

fn buffer_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
