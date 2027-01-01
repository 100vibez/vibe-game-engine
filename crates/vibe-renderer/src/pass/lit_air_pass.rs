//! Fills the light in the air (ADR-0174, REQ-RND-094): the volume of the view and the patches
//! close to lamps, in one texture with the air of the sky.

use std::sync::{Arc, Mutex};

use wgpu::{BindGroupLayout, BindingResource, ComputePipeline, Device, Sampler, TextureView};

use crate::gi::ProbeReach;
use crate::lit_air::{AirView, LitAirUniform, MAX_PATCHES};
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

use super::kept_uniform::KeptUniform;
use super::node::{NodeContext, NodeError, PassResources};

mod around;
mod means;
mod seen;

use around::AirAround;
use seen::{seen_source, seen_type, AirSeen, SEEN};

/// The format of the texture: that of the air of the sky.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Cells of the volume of the view. NOTE: these must match `lit_air_places.wgsl`.
const CELLS: [u32; 3] = [160, 90, 48];
/// Columns and rows of a patch.
const PATCH: u32 = 64;
/// Patches behind each other in the texture.
const PATCHES_DEEP: u32 = 6;
/// Threads of a group, along both sides of the picture.
const GROUP: u32 = 8;

/// What the shader reads apart from the lights and the fog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LitAirReads {
    /// The shadows of the sun, from its cascades.
    pub sun: bool,
    /// The shadows of lamps, from their maps.
    pub lamps: bool,
    /// The light around the air, from the probes (ADR-0190).
    pub probes: bool,
    /// The depth of the surfaces, behind which no air is seen.
    pub depth: bool,
}

/// What the readers of the light in the air bind.
#[derive(Clone)]
pub struct LitAirOutput {
    /// The air of the sky, the volume and the patches.
    pub volume: Arc<TextureView>,
    /// Reads between the middles of cells.
    pub sampler: Arc<Sampler>,
    /// `LitAirUniform`: where each part is.
    pub places: Arc<wgpu::Buffer>,
}

impl LitAirOutput {
    /// The three bindings of a reader, in the order of [`lit_air_entries`].
    pub(crate) fn bindings(&self) -> [BindingResource<'_>; 3] {
        [
            BindingResource::TextureView(&self.volume),
            BindingResource::Sampler(&self.sampler),
            self.places.as_entire_binding(),
        ]
    }
}

/// The bindings of a fragment shader that reads the light in the air, from the number `first`.
pub(crate) fn lit_air_entries(first: u32) -> [wgpu::BindGroupLayoutEntry; 3] {
    let types = [
        volume_type(),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        uniform_type(),
    ];
    let mut binding = first;
    types.map(|ty| {
        binding += 1;
        wgpu::BindGroupLayoutEntry {
            binding: binding - 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        }
    })
}

const fn volume_type() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D3,
        multisampled: false,
    }
}

const fn uniform_type() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

/// Fills the light in the air in every frame with fog that scatters it.
pub struct LitAirPass {
    reads: LitAirReads,
    /// The light around the air, when the probes are read.
    around: Option<AirAround>,
    /// How far the air is seen, when there is a depth.
    seen: Option<AirSeen>,
    layout: BindGroupLayout,
    volume: ComputePipeline,
    patches: ComputePipeline,
    places: Mutex<KeptUniform>,
    sampler: Arc<Sampler>,
    shadow_sampler: Sampler,
    /// The texture, for an air of the sky of the size it was made for.
    target: Mutex<Option<([u32; 3], Arc<TextureView>)>>,
}

impl LitAirPass {
    /// Creates the pass and its pipelines. The texture is made in the first frame.
    #[must_use]
    pub fn new(device: &Device, reads: LitAirReads) -> Self {
        let layout = create_layout(device, reads);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Lit Air"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader::create_shader_module(device, &source(reads), "Lit Air");
        let pipeline = |entry| {
            device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let linear = wgpu::SamplerDescriptor {
            label: Some("Lit Air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let size = std::mem::size_of::<LitAirUniform>();
        Self {
            reads,
            around: reads.probes.then(|| AirAround::new(device, reads.depth)),
            seen: reads.depth.then(|| AirSeen::new(device)),
            volume: pipeline("fill_volume"),
            patches: pipeline("fill_patches"),
            layout,
            places: Mutex::new(KeptUniform::new(device, "Lit Air", size)),
            sampler: Arc::new(device.create_sampler(&linear)),
            shadow_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                compare: Some(wgpu::CompareFunction::LessEqual),
                ..linear
            }),
            target: Mutex::new(None),
        }
    }

    /// The texture for an air of the sky of `sky_air` texels.
    fn target(&self, device: &Device, sky_air: [u32; 3]) -> Arc<TextureView> {
        let mut target = self.target.lock().expect("lit air lock poisoned");
        if let Some((_, view)) = target.as_ref().filter(|(size, _)| *size == sky_air) {
            return Arc::clone(view);
        }
        let view = Arc::new(create_texture(device, sky_air));
        *target = Some((sky_air, Arc::clone(&view)));
        view
    }

    /// The numbers of this frame: dark in a frame without fog that scatters light.
    fn places(resources: &PassResources, sky_air: [u32; 3]) -> Result<LitAirUniform, NodeError> {
        let scene = resources.scene()?;
        if !scene.fog_scatters {
            return Ok(LitAirUniform::dark(sky_air));
        }
        let view = AirView {
            view: resources.camera_view,
            projection: resources.camera_projection,
            place: resources.camera_position,
        };
        let reach = resources.outputs.borrow().probe_reach;
        let reach = reach.unwrap_or(ProbeReach::EVERYWHERE);
        Ok(LitAirUniform::new(sky_air, &view, &scene.lamp_values).around(&reach))
    }

    /// Fills the light, and gives it to the passes after this one. `depth` is that of the surfaces.
    pub fn fill(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        depth: Option<&TextureView>,
    ) -> Result<(), NodeError> {
        let sky_air = resources.outputs.borrow().air.clone();
        let sky_air = sky_air.as_ref().map(|(view, _)| view.texture());
        let size = sky_air.map_or([0; 3], |air| {
            [air.width(), air.height(), air.depth_or_array_layers()]
        });
        let volume = self.target(ctx.device, size);
        if let Some(air) = sky_air {
            ctx.encoder.copy_texture_to_texture(
                air.as_image_copy(),
                volume.texture().as_image_copy(),
                air.size(),
            );
        }
        let places = Self::places(resources, size)?;
        let mut buffer = self.places.lock().expect("lit air places lock poisoned");
        buffer.write(ctx.queue, bytemuck::bytes_of(&places));
        if places.is_lit() {
            if let (Some(seen), Some(depth)) = (&self.seen, depth) {
                seen.find(ctx, resources, depth)?;
            }
            self.dispatch(ctx, resources, (&volume, buffer.buffer()), places.patches())?;
        }
        resources.outputs.borrow_mut().lit_air = Some(LitAirOutput {
            volume,
            sampler: Arc::clone(&self.sampler),
            places: Arc::clone(buffer.buffer()),
        });
        Ok(())
    }

    fn bind(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        (volume, places): (&TextureView, &wgpu::Buffer),
    ) -> Result<wgpu::BindGroup, NodeError> {
        let outputs = resources.outputs.borrow();
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let (view, scene) = (resources.view()?, resources.scene()?);
        let mut bound = vec![
            (0, view.camera.as_entire_binding()),
            (1, view.lighting.as_entire_binding()),
            (2, scene.lamps.as_entire_binding()),
            (3, view.lamp_lists.as_entire_binding()),
            (4, scene.fog.as_entire_binding()),
            (5, places.as_entire_binding()),
            (6, BindingResource::TextureView(volume)),
        ];
        if self.reads.sun || self.reads.lamps {
            bound.push((7, BindingResource::Sampler(&self.shadow_sampler)));
        }
        if self.reads.sun {
            let maps = outputs.shadow_maps.as_deref();
            let maps = maps.ok_or_else(|| missing("sun shadow maps"))?;
            let cascades = outputs.cascades.as_ref();
            let cascades = cascades.ok_or_else(|| missing("cascades"))?;
            bound.push((8, BindingResource::TextureView(maps)));
            bound.push((9, cascades.as_entire_binding()));
        }
        if self.reads.lamps {
            let maps = outputs.lamp_shadow_maps.as_deref();
            let maps = maps.ok_or_else(|| missing("lamp shadow maps"))?;
            let matrices = outputs.lamp_shadows.as_ref();
            let matrices = matrices.ok_or_else(|| missing("lamp shadow matrices"))?;
            bound.push((10, BindingResource::TextureView(maps)));
            bound.push((11, matrices.as_entire_binding()));
        }
        let around = self.around.as_ref().map(|around| (12, around.found()));
        let seen = self.seen.as_ref().map(|seen| (SEEN, seen.found()));
        let found = around.into_iter().chain(seen);
        bound.extend(found.map(|(binding, view)| (binding, BindingResource::TextureView(view))));
        let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
        let entries: Vec<_> = bound.into_iter().map(entry).collect();
        Ok(ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Lit Air"),
            layout: &self.layout,
            entries: &entries,
        }))
    }

    fn dispatch(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        filled: (&TextureView, &wgpu::Buffer),
        patches: u32,
    ) -> Result<(), NodeError> {
        if let Some(around) = &self.around {
            let seen = self.seen.as_ref().map(AirSeen::found);
            around.fill(ctx, resources, filled.1, &self.sampler, seen)?;
        }
        let group = self.bind(ctx, resources, filled)?;
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Lit Air"),
                timestamp_writes: None,
            });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.volume);
        pass.dispatch_workgroups(CELLS[0].div_ceil(GROUP), CELLS[1].div_ceil(GROUP), 1);
        if patches > 0 {
            pass.set_pipeline(&self.patches);
            pass.dispatch_workgroups(PATCH / GROUP, PATCH / GROUP, patches);
        }
        Ok(())
    }
}

/// The texture: the air of the sky at the origin, the volume, and the patches.
fn create_texture(device: &Device, sky_air: [u32; 3]) -> TextureView {
    let across = (MAX_PATCHES as u32).div_ceil(PATCHES_DEEP);
    device
        .make_texture(&wgpu::TextureDescriptor {
            label: Some("Lit Air"),
            size: wgpu::Extent3d {
                width: sky_air[0] + CELLS[0] + across * PATCH,
                height: CELLS[1].max(sky_air[1]),
                depth_or_array_layers: CELLS[2].max(sky_air[2]),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// The shader of the pass with what it reads.
fn source(reads: LitAirReads) -> String {
    let mut parts = vec![
        shader_file!("lit_air.wgsl"),
        // `lit_air_lookup.wgsl` also reads the texture, which this pass only writes.
        shader_file!("lit_air_places.wgsl"),
        shader_file!("lit_air_ray.wgsl"),
        shader_file!("place_of_depth.wgsl"),
        shader_file!("lights.wgsl"),
        shader_file!("fog.wgsl"),
    ];
    if reads.sun || reads.lamps {
        parts.push(shader_file!("lit_air_shadow_sampler.wgsl"));
    }
    if reads.sun {
        parts.extend([
            shader_file!("lit_air_sun.wgsl"),
            shader_file!("sun_maps.wgsl"),
        ]);
    } else {
        parts.push(shader_file!("lit_air_no_sun.wgsl"));
    }
    if reads.lamps {
        parts.extend([
            shader_file!("lit_air_lamp_maps.wgsl"),
            shader_file!("lamp_maps.wgsl"),
        ]);
    } else {
        parts.push(shader_file!("lit_air_no_lamp_maps.wgsl"));
    }
    if reads.probes {
        parts.push(shader_file!("lit_air_around.wgsl"));
    } else {
        parts.push(shader_file!("lit_air_no_probes.wgsl"));
    }
    parts.push(seen_source(reads.depth));
    parts.concat()
}

fn create_layout(device: &Device, reads: LitAirReads) -> BindGroupLayout {
    use wgpu::BindingType as T;
    let read = T::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let maps = T::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let uniform = uniform_type();
    let written = T::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: FORMAT,
        view_dimension: wgpu::TextureViewDimension::D3,
    };
    let mut types = vec![
        (0, uniform),
        (1, uniform),
        (2, read),
        (3, read),
        (4, uniform),
        (5, uniform),
        (6, written),
    ];
    if reads.sun || reads.lamps {
        let compares = T::Sampler(wgpu::SamplerBindingType::Comparison);
        types.push((7, compares));
    }
    if reads.sun {
        types.extend([(8, maps), (9, uniform)]);
    }
    if reads.lamps {
        types.extend([(10, maps), (11, uniform)]);
    }
    if reads.probes {
        types.push((12, volume_type()));
    }
    if reads.depth {
        types.push((SEEN, seen_type()));
    }
    layout_of(device, "Lit Air", types)
}

/// The layout of a compute pass, from the number and the type of each binding.
fn layout_of(
    device: &Device,
    label: &str,
    types: impl IntoIterator<Item = (u32, wgpu::BindingType)>,
) -> BindGroupLayout {
    let entry = |(binding, ty)| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let entries: Vec<_> = types.into_iter().map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::{source, LitAirReads};
    use wgpu::naga;

    #[test]
    fn the_shader_is_valid_with_everything_that_it_can_read() {
        for choice in 0..16 {
            let [sun, lamps, probes, depth] = [1, 2, 4, 8].map(|bit| choice & bit != 0);
            let source = source(LitAirReads {
                sun,
                lamps,
                probes,
                depth,
            });
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            let flags = naga::valid::ValidationFlags::all();
            naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
                .validate(&module)
                .expect("valid");
        }
    }
}
