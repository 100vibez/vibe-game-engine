//! Temporal anti-aliasing: mixes each frame with the ones before it.

use std::sync::Mutex;

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, ComputePipeline, Device, TextureView};

use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;
use crate::shader::create_shader_module;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// The numbers of a frame as the shader reads them.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    size: [f32; 2],
    inverse_size: [f32; 2],
    sample_place: [f32; 2],
    has_history: u32,
    place: u32,
    /// How much of the thin things is held, from 0 to 1.
    holds: f32,
    /// The factor from light to the picture, without the automatic exposure.
    exposure: f32,
}

/// For how many frames the thin things fade when the project or the scene lets go of them.
const FADE_FRAMES: u8 = 32;

/// The format of the history. With 16-bit floats, the history loses a part of a step in every
/// frame, and gets darker the more frames it keeps.
const HISTORY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// Two pictures, which take turns in being the old and the new one.
struct History {
    pictures: [TextureView; 2],
    /// The new picture in the format of the passes after this one.
    output: TextureView,
    /// Frames so far. 0 means that there is nothing old.
    frames: u32,
    /// Number of the frame that was mixed last.
    last_frame: u64,
    /// For how many more frames the thin things are held if they are not kept.
    held_frames: u8,
}

/// What the pass keeps from frame to frame.
struct State {
    history: History,
    params: KeptUniform,
}

/// Replaces the light of the picture by its mixture with former frames.
pub struct TemporalPass {
    pipeline: ComputePipeline,
    layout: BindGroupLayout,
    state: Mutex<State>,
}

impl TemporalPass {
    /// Creates the pass for pictures of a size.
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let source = [
            shader_file!("temporal.wgsl"),
            shader_file!("temporal_glow.wgsl"),
        ]
        .concat();
        // Local only: VIBE_TAA_SHOW=raw gives the frames as they came, memory what a pixel remembers.
        let plain = "textureStore(result, pixel, vec4<f32>(round_to_half(light), for_bloom));";
        assert!(source.contains(plain));
        let source = match std::env::var("VIBE_TAA_SHOW").as_deref() {
            Ok("raw") => source.replace(
                plain,
                "textureStore(result, pixel, vec4<f32>(textureLoad(current, pixel, 0).rgb, 0.0));",
            ),
            Ok("memory") => source.replace(
                plain,
                "textureStore(result, pixel, vec4<f32>(f32(countOneBits(memory & ALL_PLACES)), \
                 f32((memory >> PLACES) & PROOF_BITS), f32(memory >> HOLD_PLACE), 0.0));",
            ),
            _ => source,
        };
        let module = create_shader_module(device, &source, "Temporal Anti-Aliasing");
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Temporal Anti-Aliasing"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Temporal Anti-Aliasing"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            pipeline,
            layout,
            state: Mutex::new(State {
                history: History::new(device, width, height),
                params: KeptUniform::new(
                    device,
                    "Temporal Anti-Aliasing",
                    std::mem::size_of::<Params>(),
                ),
            }),
        }
    }
}

impl History {
    fn new(device: &Device, width: u32, height: u32) -> Self {
        let picture = |label, format, usage| {
            let texture = device.make_texture(&wgpu::TextureDescriptor {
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
                texture_binding_view_dimension: None,
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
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
            held_frames: 0,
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

impl Node for TemporalPass {
    fn name(&self) -> &str {
        "taa"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let mut state = self.state.lock().expect("history lock poisoned");
        let State { history, params } = &mut *state;
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let hdr = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| missing("hdr"))?;
        let depth = resources.targets.depth.as_ref();
        let depth = depth.ok_or_else(|| missing("depth"))?;
        let motion = resources
            .targets
            .motion_vectors
            .clone()
            .ok_or_else(|| missing("motion_vectors"))?;
        let (width, height) = (hdr.texture().width(), hdr.texture().height());
        let known = history.pictures[0].texture();
        if (known.width(), known.height()) != (width, height) {
            *history = History::new(ctx.device, width, height);
        }
        // After a pause, the old picture is of no use.
        let follows = resources.frame_index == history.last_frame.wrapping_add(1);

        let is_mixed = history.frames > 0 && follows;
        history.held_frames = match history.held_frames {
            _ if resources.settings.config.keep_thin_things => FADE_FRAMES,
            left if is_mixed => left.saturating_sub(1),
            _ => 0,
        };

        let size = [width as f32, height as f32];
        // The picture is moved against the offset. Its y axis points down.
        let [x, y] = resources.jitter_offset;
        let values = Params {
            size,
            inverse_size: size.map(f32::recip),
            sample_place: [x * size[0] * 0.5, -y * size[1] * 0.5],
            has_history: u32::from(is_mixed),
            place: resources.taa_frame_index,
            holds: f32::from(history.held_frames) / f32::from(FADE_FRAMES),
            // A factor of 0 would leave nothing to spread again.
            exposure: resources
                .settings
                .config
                .output
                .exposure
                .exp2()
                .clamp(1e-9, 1e9),
        };
        params.write(ctx.queue, bytemuck::bytes_of(&values));
        // The groups of both turns, so that the second frame makes none.
        let groups = [0, 1].map(|turn| {
            use wgpu::BindingResource::TextureView;
            let bindings = [
                params.buffer().as_entire_binding(),
                TextureView(hdr),
                TextureView(depth),
                TextureView(&motion),
                TextureView(&history.pictures[turn]),
                TextureView(&history.pictures[1 - turn]),
                TextureView(&history.output),
            ];
            let entries: Vec<_> = (0..)
                .zip(bindings)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
                label: Some("Temporal Anti-Aliasing"),
                layout: &self.layout,
                entries: &entries,
            })
        });
        let turn = (history.frames % 2) as usize;
        {
            let mut pass = ctx
                .encoder
                .start_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Temporal Anti-Aliasing"),
                    timestamp_writes: None,
                });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &groups[turn], &[]);
            pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        }
        // Everything after this pass reads the picture where it always is.
        let output = history.output.texture();
        ctx.encoder.copy_texture_to_texture(
            output.as_image_copy(),
            hdr.texture().as_image_copy(),
            output.size(),
        );
        history.frames = history.frames.wrapping_add(1).max(1);
        history.last_frame = resources.frame_index;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
