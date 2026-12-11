//! Renders the scene into a texture that the viewport pane shows.

use crate::entity_renderer::EntityRenderer;
use crate::grid::GridRenderer;
use crate::shell::EditorShell;
use crate::viewport::OrbitCamera;

use super::egui_painter::EguiPainter;

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Offscreen colour and depth targets plus the editor's own scene renderers.
pub struct ViewportTarget {
    grid: GridRenderer,
    entities: EntityRenderer,
    size: [u32; 2],
    color_texture: wgpu::Texture,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    texture_id: egui::TextureId,
}

impl ViewportTarget {
    /// Creates the targets and registers the colour texture with egui.
    pub fn new(device: &wgpu::Device, painter: &mut EguiPainter) -> Self {
        let size = [64, 64];
        let (color_texture, color, depth) = create_views(device, size);
        let texture_id = painter.register_native_texture(device, &color, wgpu::FilterMode::Linear);
        Self {
            grid: GridRenderer::new(device, COLOR_FORMAT),
            entities: EntityRenderer::new(device, COLOR_FORMAT),
            size,
            color_texture,
            color,
            depth,
            texture_id,
        }
    }

    /// Renders the shell's scene at the size its viewport pane asked for.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        painter: &mut EguiPainter,
        shell: &mut EditorShell,
    ) {
        let wanted = shell.viewport.size_px;
        if wanted != self.size && wanted[0] > 0 && wanted[1] > 0 {
            self.size = wanted;
            (self.color_texture, self.color, self.depth) = create_views(device, wanted);
            painter.update_native_texture(
                device,
                &self.color,
                wgpu::FilterMode::Linear,
                self.texture_id,
            );
        }
        shell.viewport.texture = Some(self.texture_id);

        let has_scene = self.prepare(queue, shell);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Viewport Encoder"),
        });
        self.draw(&mut encoder, has_scene);
        queue.submit(std::iter::once(encoder.finish()));
    }

    /// Records the pass that clears the targets and draws the grid and, when there is a
    /// scene, its entities.
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, has_scene: bool) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Viewport Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.02,
                        g: 0.02,
                        b: 0.03,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.grid.render(&mut pass);
        if has_scene {
            self.entities.render(&mut pass);
        }
    }

    /// Uploads the camera and the entities of the active scene. Returns whether there is a
    /// scene to draw.
    fn prepare(&mut self, queue: &wgpu::Queue, shell: &EditorShell) -> bool {
        let aspect = self.size[0] as f32 / self.size[1] as f32;
        let camera: &OrbitCamera = &shell.session.camera;
        let view_proj = camera.view_projection_matrix(aspect);
        self.grid.update_camera(queue, view_proj);
        self.entities.update_camera(queue, view_proj);
        let Some(document) = shell.session.active_document() else {
            return false;
        };
        self.entities
            .prepare(queue, document, shell.session.selection());
        true
    }

    /// Size of the target in pixels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Reads the rendered picture back as tightly packed RGBA rows.
    ///
    /// # Panics
    ///
    /// Panics if the device is lost while the picture is copied.
    #[must_use]
    pub fn read_rgba(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
        let [width, height] = self.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Viewport Readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.color_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(std::iter::once(encoder.finish()));
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let data = buffer
            .slice(..)
            .get_mapped_range()
            .expect("buffer is mapped after the poll");
        data.chunks(row as usize)
            .flat_map(|line| line[..(width * 4) as usize].to_vec())
            .collect()
    }
}

fn create_views(
    device: &wgpu::Device,
    size: [u32; 2],
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let make = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let color = make(
        "Viewport Color",
        COLOR_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = make(
        "Viewport Depth",
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let view =
        |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor::default());
    let (color_view, depth_view) = (view(&color), view(&depth));
    (color, color_view, depth_view)
}
