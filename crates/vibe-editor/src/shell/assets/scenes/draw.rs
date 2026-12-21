//! Draw one frame using the scene's own camera and the window's GPU.

use image::RgbaImage;
use vibe_assets::AssetRoot;
use vibe_engine::render::{SceneRenderer, TextureSettings};
use vibe_renderer::{RenderConfig, RenderContext};
use vibe_scene::{SceneDocument, SpawnProblem};

use super::SIDE;
use crate::window::GpuHandles;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Use a fresh world and asset stores. The default configuration has no temporal
/// effects and settles in one frame. The engine selects and warns about cameras.
pub(super) fn render(
    gpu: GpuHandles,
    root: &AssetRoot,
    scene: &SceneDocument,
) -> Result<RgbaImage, String> {
    let context = RenderContext::on_device(gpu, FORMAT, (SIDE, SIDE));
    let device = context.device.clone();
    let queue = context.queue.clone();
    let mut renderer = SceneRenderer::new(
        context,
        RenderConfig::default(),
        &TextureSettings::default(),
        root.clone(),
    )?;
    for warning in renderer.show(scene).map_err(|error| error.to_string())? {
        if matches!(warning.problem, SpawnProblem::InvalidData(_)) {
            return Err(warning.to_string());
        }
    }
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Scene thumbnail"),
        size: wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    renderer.draw(&target.create_view(&Default::default()), 1.0 / 60.0)?;
    if let Some(failure) = renderer.failures().first() {
        let name = failure.name.as_ref().map_or("Asset", |name| name.as_str());
        return Err(format!("{name}: {}", failure.reason));
    }
    if !renderer.left_out().is_empty() {
        return Err("Not enough GPU space for the scene".into());
    }
    read(&device, &queue, &target)
}

fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
) -> Result<RgbaImage, String> {
    let row = SIDE * 4;
    let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let stride = row.div_ceil(alignment) * alignment;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Scene thumbnail pixels"),
        size: u64::from(stride * SIDE),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                bytes_per_row: Some(stride),
                ..Default::default()
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| error.to_string())?;
    rx.recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let pixels = slice
        .get_mapped_range()
        .map_err(|error| error.to_string())?;
    let rgba = pixels
        .chunks_exact(stride as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect();
    RgbaImage::from_raw(SIDE, SIDE, rgba).ok_or_else(|| "Invalid scene thumbnail dimensions".into())
}
