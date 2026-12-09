//! Temporal anti-aliasing: mixes each frame with the ones before it.

use std::sync::Mutex;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use wgpu::{BindGroupLayout, ComputePipeline, Device, Texture, TextureView};

use super::frame_settings::FrameSettings;
use crate::pipeline_config::AntiAliasingMode;
use crate::shader;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;

/// The numbers of a frame as the shader reads them.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    size: [f32; 2],
    inverse_size: [f32; 2],
    sample_place: [f32; 2],
    has_history: u32,
    _padding: u32,
}

/// The format of the history. With 16-bit floats, the history loses a part of a step in every
/// frame, and gets darker the more frames it keeps.
const HISTORY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// Two pictures, which take turns in being the old and the new one.
struct History {
    pictures: [Texture; 2],
    /// The new picture in the format of the passes after this one.
    output: Texture,
    /// Frames so far. 0 means that there is nothing old.
    frames: u32,
    /// Number of the frame that was mixed last.
    last_frame: u64,
}

/// Replaces the light of the picture by its mixture with former frames.
pub struct TemporalPass {
    enabled: bool,
    pipeline: ComputePipeline,
    layout: BindGroupLayout,
    history: Mutex<History>,
}

impl TemporalPass {
    /// Creates the pass for pictures of a size.
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let module = shader::create_shader_module(
            device,
            include_str!("../shaders/temporal.wgsl"),
            "Temporal Anti-Aliasing",
        );
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Temporal Anti-Aliasing"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Temporal Anti-Aliasing"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            enabled: true,
            pipeline,
            layout,
            history: Mutex::new(History::new(device, width, height)),
        }
    }
}

impl History {
    fn new(device: &Device, width: u32, height: u32) -> Self {
        let picture = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | usage,
                view_formats: &[],
            })
        };
        let pictures = [0, 1].map(|_| {
            picture(
                "Former Frame",
                HISTORY_FORMAT,
                wgpu::TextureUsages::TEXTURE_BINDING,
            )
        });
        let output = picture("Mixed Frame", HDR_FORMAT, wgpu::TextureUsages::COPY_SRC);
        Self {
            pictures,
            output,
            frames: 0,
            last_frame: 0,
        }
    }
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let picture = |sample_type| wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let color = || picture(wgpu::TextureSampleType::Float { filterable: false });
    let storage = |format| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let types = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        color(),
        picture(wgpu::TextureSampleType::Depth),
        color(),
        color(),
        storage(HISTORY_FORMAT),
        storage(HDR_FORMAT),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Temporal Anti-Aliasing"),
        entries: &entries,
    })
}

fn view(texture: &Texture) -> TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Node for TemporalPass {
    fn name(&self) -> &str {
        "taa"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let mut history = self.history.lock().expect("history lock poisoned");
        if !self.enabled {
            history.frames = 0;
            return Ok(());
        }
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let hdr = resources.hdr_view.as_ref().ok_or_else(|| missing("hdr"))?;
        let depth = resources.depth_view.as_ref();
        let depth = depth.ok_or_else(|| missing("depth"))?;
        let motion = resources
            .get_texture(resources::MOTION_VECTORS)
            .ok_or_else(|| missing(resources::MOTION_VECTORS))?;
        let (width, height) = (hdr.texture().width(), hdr.texture().height());
        let known = &history.pictures[0];
        if (known.width(), known.height()) != (width, height) {
            *history = History::new(ctx.device, width, height);
        }
        // After a pause, the old picture is of no use.
        let follows = resources.frame_index == history.last_frame.wrapping_add(1);

        let size = [width as f32, height as f32];
        // The picture is moved against the offset. Its y axis points down.
        let [x, y] = resources.jitter_offset;
        let params = Params {
            size,
            inverse_size: size.map(f32::recip),
            sample_place: [x * size[0] * 0.5, -y * size[1] * 0.5],
            has_history: u32::from(history.frames > 0 && follows),
            _padding: 0,
        };
        let params = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Temporal Anti-Aliasing"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let turn = (history.frames % 2) as usize;
        let (old, new) = (&history.pictures[turn], &history.pictures[1 - turn]);
        let (old_view, new_view) = (view(old), view(new));
        let output = view(&history.output);
        use wgpu::BindingResource::TextureView;
        let bindings = [
            params.as_entire_binding(),
            TextureView(hdr),
            TextureView(depth),
            TextureView(&motion),
            TextureView(&old_view),
            TextureView(&new_view),
            TextureView(&output),
        ];
        let entries: Vec<_> = (0..)
            .zip(bindings)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Temporal Anti-Aliasing"),
            layout: &self.layout,
            entries: &entries,
        });
        {
            let mut pass = ctx
                .encoder
                .begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Temporal Anti-Aliasing"),
                    timestamp_writes: None,
                });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        }
        // Everything after this pass reads the picture where it always is.
        ctx.encoder.copy_texture_to_texture(
            history.output.as_image_copy(),
            hdr.texture().as_image_copy(),
            history.output.size(),
        );
        history.frames = history.frames.wrapping_add(1).max(1);
        history.last_frame = resources.frame_index;
        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.enabled = settings.anti_aliasing == AntiAliasingMode::TAA;
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR, resources::MOTION_VECTORS]
    }
}
