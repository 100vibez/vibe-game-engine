//! Draws a harness's frames with the editor's own egui painter, so that the picture
//! snapshots show what the window shows.
//!
//! The adapter is chosen as `egui_kittest` chose it when it drew with `egui-wgpu`: a
//! software driver first, so that the stored pictures match on CI's Mesa driver.

use std::time::Duration;

use egui::TexturesDelta;
use egui_kittest::TestRenderer;
use image::RgbaImage;
use vibe_editor::shell::EditorShell;
use vibe_editor::window::{EguiPainter, PainterOptions, Screen, ViewportTarget};
use vibe_engine::renderer::RenderContext;

use super::gpu_driver::keep_driver_loaded;

/// The format of the picture: a target that is not sRGB, as egui prefers.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// How long a frame may take on the GPU before the test fails.
const WAIT: Duration = Duration::from_secs(10);

/// A renderer for `HarnessBuilder::renderer`. Every stored picture is drawn with it, so it
/// refuses to draw when the run would store pictures of another system than a Mac.
pub fn renderer() -> PainterRenderer {
    let update = std::env::var("UPDATE_SNAPSHOTS").ok();
    if let Err(refusal) = may_draw(update.as_deref(), std::env::consts::OS) {
        panic!("{refusal}");
    }
    PainterRenderer::new()
}

/// Whether a run with this value of `UPDATE_SNAPSHOTS` may draw on this system. The stored
/// pictures are those of a Mac, which allows no pixel to differ (`kittest.toml`). A picture of
/// another system passes there and fails on every Mac (#1372).
fn may_draw(update: Option<&str>, system: &str) -> Result<(), String> {
    let only_compares = matches!(update, None | Some("0" | "false" | "no" | "off"));
    if only_compares || system == "macos" {
        return Ok(());
    }
    Err(format!(
        "UPDATE_SNAPSHOTS is set on {system}, but the stored pictures are drawn on a Mac only: \
         a picture of another system fails on every Mac. Nothing was written. Ask in the pull \
         request for the pictures (CONTRIBUTING.md, 7.4)."
    ))
}

#[test]
fn stored_pictures_are_updated_on_a_mac_only() {
    for update in ["1", "true", "yes", "on", "force"] {
        assert_eq!(may_draw(Some(update), "macos"), Ok(()));
        for system in ["linux", "windows"] {
            let refusal = may_draw(Some(update), system).expect_err("refused");
            assert!(refusal.contains(system), "{refusal}");
        }
    }
    for compares in [None, Some("0"), Some("false"), Some("no"), Some("off")] {
        assert_eq!(may_draw(compares, "linux"), Ok(()));
    }
}

/// A device of its own and the editor's painter, with the options for pictures that are the
/// same on every GPU.
pub struct PainterRenderer {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: EguiPainter,
}

impl PainterRenderer {
    fn new() -> Self {
        keep_driver_loaded();
        let descriptor =
            RenderContext::instance_descriptor().unwrap_or_else(|error| panic!("{error}"));
        let backends = descriptor.backends;
        let instance = wgpu::Instance::new(descriptor);
        let adapters = pollster::block_on(instance.enumerate_adapters(backends));
        let adapter = choose_adapter(adapters).expect("a GPU adapter or a software driver");
        let (device, queue) =
            pollster::block_on(RenderContext::request_device(&adapter)).expect("a device");
        let painter = EguiPainter::new(&device, FORMAT, PainterOptions::PREDICTABLE);
        Self {
            instance,
            adapter,
            device,
            queue,
            painter,
        }
    }

    /// Draws the viewport of `shell` as the window does, for the pictures that follow.
    /// Returns its picture.
    pub fn draw_viewport(&mut self, shell: &mut EditorShell) -> RgbaImage {
        let gpu = (
            self.instance.clone(),
            self.adapter.clone(),
            self.device.clone(),
            self.queue.clone(),
        );
        let mut target = ViewportTarget::new(gpu, &mut self.painter).expect("the renderer");
        target.render(&mut self.painter, shell);
        target.frame_submitted(&mut self.painter);
        let [width, height] = target.size();
        RgbaImage::from_raw(width, height, target.read_rgba()).expect("a picture of the size")
    }

    fn target(&self, size: [u32; 2]) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
}

/// A software driver first, then a discrete GPU, then any other; among equals, Metal,
/// Vulkan, then DirectX 12.
fn choose_adapter(mut adapters: Vec<wgpu::Adapter>) -> Option<wgpu::Adapter> {
    adapters.sort_by_key(|adapter| {
        let info = adapter.get_info();
        let kind = match info.device_type {
            wgpu::DeviceType::Cpu => 0,
            wgpu::DeviceType::DiscreteGpu => 1,
            _ => 2,
        };
        let backend = match info.backend {
            wgpu::Backend::Metal => 0,
            wgpu::Backend::Vulkan => 1,
            wgpu::Backend::Dx12 => 2,
            _ => 6,
        };
        (kind, backend)
    });
    adapters.into_iter().next()
}

impl TestRenderer for PainterRenderer {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        for (id, images) in delta.set.drain() {
            for image in images {
                self.painter
                    .update_texture(&self.device, &self.queue, id, &image);
            }
        }
        for id in delta.free.drain() {
            self.painter.free_texture(id);
        }
    }

    fn render(
        &mut self,
        ctx: &egui::Context,
        output: &egui::FullOutput,
    ) -> Result<RgbaImage, String> {
        let size = ctx.content_rect().size() * ctx.pixels_per_point();
        let screen = Screen {
            size_in_pixels: [size.x.round() as u32, size.y.round() as u32],
            pixels_per_point: ctx.pixels_per_point(),
        };
        let jobs = ctx.tessellate(output.shapes.clone(), ctx.pixels_per_point());
        self.painter
            .prepare(&self.device, &self.queue, &jobs, &screen);
        let texture = self.target(screen.size_in_pixels);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            self.painter.paint(&mut pass, &jobs, &screen);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        read_back(&self.device, &self.queue, &texture)
    }
}

/// Copies `texture` to memory as tightly packed RGBA rows.
fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<RgbaImage, String> {
    let (width, height) = (texture.width(), texture.height());
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture read back"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    let submission = queue.submit(std::iter::once(encoder.finish()));
    let (sender, receiver) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| drop(sender.send(result)));
    device
        .poll(wgpu::PollType::Wait {
            submission_index: submission,
            timeout: Some(WAIT),
        })
        .map_err(|err| format!("the GPU did not finish: {err}"))?;
    receiver
        .recv()
        .map_err(|err| err.to_string())?
        .map_err(|err| format!("the picture cannot be read: {err}"))?;
    let data = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|err| format!("the picture cannot be read: {err:?}"))?;
    let pixels = data
        .chunks(row as usize)
        .flat_map(|line| &line[..(width * 4) as usize])
        .copied()
        .collect();
    RgbaImage::from_raw(width, height, pixels).ok_or_else(|| "wrong picture size".to_string())
}
