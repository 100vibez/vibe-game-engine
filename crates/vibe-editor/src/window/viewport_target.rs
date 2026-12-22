//! Draws the picture of the Viewport pane: the scene with the engine's renderer, and the grid
//! and the outline of the selection over it. It also measures how much of each marker of the
//! pane the scene hides (REQ-EDITOR-157).

use vibe_engine::editor_channel::FrameGpu;

use crate::grid::GridRenderer;
use crate::session::EditorSession;
use crate::shell::EditorShell;

use super::egui_painter::EguiPainter;
use super::marker_depth::MarkerDepth;
use super::outline::{OutlineRenderer, OutlineTargets};
use super::scene_picture::{GpuHandles, ScenePicture};

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// How egui reads the same texture. It mixes colours as they are stored, and the GPU would
/// turn those of an sRGB texture into linear light, which shows the picture too dark.
const SHOWN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The texture that the pane shows, and what draws into it.
pub struct ViewportTarget {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene: ScenePicture,
    grid: GridRenderer,
    outline: OutlineRenderer,
    /// What the outline was last worked out for (REQ-EDITOR-240, criterion 6).
    outlined: Option<OutlineKey>,
    /// How much of each marker the scene hides (REQ-EDITOR-157).
    marker_depth: MarkerDepth,
    size: [u32; 2],
    textures: Textures,
    texture_id: egui::TextureId,
    /// The GPU and the backend, for the statistics (REQ-EDITOR-146).
    adapter: String,
    /// The texture of the newest frame of a game in the Viewport, as egui shows it.
    game: Option<GameFrame>,
    /// A frame of the interface may still contain shapes naming these textures.
    retired_game: Vec<GameFrame>,
    /// The GPU, as the channel to a game names it, for frames that the game shares with it.
    frame_gpu: FrameGpu,
}

/// The newest frame of a game in the Viewport, registered with egui (REQ-EDITOR-250).
struct GameFrame {
    texture: wgpu::Texture,
    id: egui::TextureId,
}

/// What an outline was worked out for: the entities, the size of the picture, the pixels to
/// a point, and the draw calls and triangles of the picture, which change when a model has
/// been loaded.
#[derive(PartialEq)]
struct OutlineKey {
    entities: Vec<uuid::Uuid>,
    size: [u32; 2],
    scale: u32,
    counts: (u64, u64),
}

/// The textures of one size.
struct Textures {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    /// The colour texture as egui reads it.
    shown: wgpu::TextureView,
    /// The depth of the scene, which the markers are measured in too.
    depth: wgpu::TextureView,
    /// The depth of the selected meshes alone: the shape of the selection.
    shape: wgpu::TextureView,
}

impl ViewportTarget {
    /// Creates the targets and the renderers, and registers the colour texture with egui.
    ///
    /// The device is one that [`RenderContext::request_device`] gave: the engine's renderer
    /// needs more than the default limits.
    ///
    /// # Errors
    ///
    /// When the engine's renderer cannot be made on this GPU.
    ///
    /// [`RenderContext::request_device`]: vibe_engine::renderer::RenderContext::request_device
    pub fn new(gpu: GpuHandles, painter: &mut EguiPainter) -> Result<Self, String> {
        let (device, queue) = (gpu.2.clone(), gpu.3.clone());
        let info = gpu.1.get_info();
        let adapter = format!("{} · {}", info.name, backend_name(info.backend));
        let size = [64, 64];
        let textures = Textures::new(&device, size);
        let texture_id =
            painter.register_native_texture(&device, &textures.shown, wgpu::FilterMode::Linear);
        let mut grid = GridRenderer::new(&device, COLOR_FORMAT);
        grid.set_depth(&device, &textures.depth);
        let frame_gpu = FrameGpu::of(&device);
        Ok(Self {
            scene: ScenePicture::new(gpu, COLOR_FORMAT)?,
            grid,
            outline: OutlineRenderer::new(&device, COLOR_FORMAT),
            outlined: None,
            marker_depth: MarkerDepth::new(&device),
            device,
            queue,
            size,
            textures,
            texture_id,
            adapter,
            game: None,
            retired_game: Vec::new(),
            frame_gpu,
        })
    }

    /// Limits how much the picture can show: at most `room` materials of entities. `None`
    /// leaves the limit to the GPU. It is there for tests of what the editor says then.
    pub fn set_room(&mut self, room: Option<usize>) {
        self.scene.set_room(room);
    }

    /// Draws the active scene at the size that the viewport pane has.
    ///
    /// Returns whether the interface has to be drawn once more, because the picture has
    /// something to say that the interface did not show yet, or has not settled.
    pub fn render(&mut self, painter: &mut EguiPainter, shell: &mut EditorShell) -> bool {
        // Before Play: the game is offered frames that it shares with this GPU.
        shell.session.set_game_gpu(self.frame_gpu);
        if shell.session.game_in_viewport() {
            self.show_game(painter, shell);
            return false;
        }
        // The interface may already have laid out the game's last picture before Stop.
        // Keep its texture and binding until those shapes have been submitted to the GPU.
        if let Some(game) = self.game.take() {
            self.retired_game.push(game);
            shell.viewport.game_texture = None;
        }
        self.follow_size(painter, shell.viewport.size_px);
        let first = shell.viewport.texture.replace(self.texture_id).is_none();

        let markers = self
            .marker_depth
            .collect(&self.device, &mut shell.viewport.markers);
        let target = &self.textures.color_view;
        let news = match self.scene.draw(&shell.session, target, self.size) {
            Ok(report) => {
                // Before the overlays, which draw with the renderer too.
                let stats = &mut shell.viewport.stats;
                let counts = self.scene.renderer().frame_counts();
                (stats.draw_calls, stats.triangles) = (counts.draw_calls, counts.triangles);
                stats.adapter.clone_from(&self.adapter);
                let measuring = self.draw_over(shell);
                shell.session.report_picture(report) || measuring
            }
            Err(error) => {
                log::error!("The viewport cannot be drawn: {error}");
                return first;
            }
        };
        // Effects that go on over several pictures, such as temporal smoothing and the
        // probes of bounced light, are drawn until they are done (REQ-EDITOR-095). The
        // markers are drawn again when what hides them is known.
        first || news || markers || !self.scene.is_settled()
    }

    /// Releases the retired game pictures after submission of the interface frame that may
    /// still name their texture IDs. Submitted GPU work holds any resources it still reads.
    pub fn frame_submitted(&mut self, painter: &mut EguiPainter) {
        for game in self.retired_game.drain(..) {
            painter.free_texture(game.id);
        }
    }

    /// Shows the next frame of the game in the Viewport, when one waits: the game draws
    /// there, and the scene is not drawn.
    fn show_game(&mut self, painter: &mut EguiPainter, shell: &mut EditorShell) {
        let (device, queue) = (&self.device, &self.queue);
        let shown = shell
            .session
            .show_game_frame(|frames, slot| frames.show(device, queue, slot));
        let Some(texture) = shown else {
            return;
        };
        shell
            .viewport
            .game_stats
            .frame_presented(std::time::Instant::now());
        if self
            .game
            .as_ref()
            .is_some_and(|game| game.texture == texture)
        {
            return;
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(SHOWN_FORMAT),
            ..Default::default()
        });
        let filter = wgpu::FilterMode::Linear;
        let id = match self.game.take() {
            Some(game) => {
                painter.update_native_texture(&self.device, &view, filter, game.id);
                game.id
            }
            None => painter.register_native_texture(&self.device, &view, filter),
        };
        shell.viewport.game_texture = Some(id);
        self.game = Some(GameFrame { texture, id });
    }

    /// Takes textures of another size when the pane has another one. A pane with no area
    /// keeps the last size.
    fn follow_size(&mut self, painter: &mut EguiPainter, wanted: [u32; 2]) {
        if wanted == self.size || wanted.contains(&0) {
            return;
        }
        self.size = wanted;
        self.textures = Textures::new(&self.device, wanted);
        self.grid.set_depth(&self.device, &self.textures.depth);
        painter.update_native_texture(
            &self.device,
            &self.textures.shown,
            wgpu::FilterMode::Linear,
            self.texture_id,
        );
    }

    /// Draws the grid and the outline of the selection over the picture of the scene, and
    /// measures the markers of the pane in its depth when they or the picture changed.
    /// Returns whether a measurement started.
    ///
    /// The outline is worked out again only when what it depends on may have changed: when
    /// the camera, the scene, the size and the configuration are as they were for the last
    /// picture, and the same entities are outlined at the same pixels to a point and the
    /// picture draws as much, the last line is drawn again.
    fn draw_over(&mut self, shell: &EditorShell) -> bool {
        let session = &shell.session;
        let stats = &shell.viewport.stats;
        let counts = (stats.draw_calls, stats.triangles);
        // The outline goes around the selection and what is under it (REQ-EDITOR-221).
        let outlined = session.outlined_entities();
        let scale = pixels_per_point(shell.viewport.rect, self.size);
        let key = (!outlined.is_empty()).then(|| OutlineKey {
            entities: outlined,
            size: self.size,
            scale: scale.to_bits(),
            counts,
        });
        let unchanged = self.scene.renderer().pictures_since_change() > 1;
        let still = key.is_some() && unchanged && self.outlined == key;
        let markers = &shell.viewport.markers;
        let measure = self
            .marker_depth
            .wanted(markers, self.size, counts, !unchanged);
        if !session.show_grid && key.is_none() && !measure {
            self.outlined = None;
            return false;
        }
        // The grid is hidden by the scene, and the outline is fainter where it is.
        if session.show_grid || !still || measure {
            self.scene.renderer().draw_depth(&self.textures.depth);
        }
        if measure {
            let gpu = (&self.device, &self.queue);
            let depth = (&self.textures.depth, self.size, scale);
            let what = (markers, &session.camera, counts);
            self.marker_depth.measure(gpu, depth, what);
        }
        self.draw_grid_and_outline(session, (key, still), scale);
        measure
    }

    /// Draws the grid, when it is on, and the outline of `key`, worked out again unless it is
    /// `still`.
    fn draw_grid_and_outline(
        &mut self,
        session: &EditorSession,
        (key, still): (Option<OutlineKey>, bool),
        scale: f32,
    ) {
        let mut encoder = self.encoder();
        if session.show_grid {
            self.grid
                .update(&self.queue, &session.camera, self.size, scale);
            self.draw_grid(&mut encoder);
        }
        match key {
            Some(_) if still => self.outline.redraw(&mut encoder, &self.textures.color_view),
            Some(key) => {
                self.queue.submit([encoder.finish()]);
                encoder = self.encoder();
                self.draw_outline(&mut encoder, &key.entities, scale);
                self.outlined = Some(key);
            }
            None => self.outlined = None,
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Works the outline of `entities` out and draws it.
    fn draw_outline(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        entities: &[uuid::Uuid],
        scale: f32,
    ) {
        let shape = &self.textures.shape;
        self.scene.renderer().draw_depth_of(shape, entities);
        let targets = OutlineTargets {
            shape,
            scene: &self.textures.depth,
            color: &self.textures.color_view,
            size: self.size,
        };
        let gpu = (&self.device, &self.queue);
        self.outline.draw(gpu, encoder, &targets, scale);
    }

    fn encoder(&self) -> wgpu::CommandEncoder {
        let label = Some("Viewport Encoder");
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label })
    }

    fn draw_grid(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Grid Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.textures.color_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            // Read-only: the grid reads the depth in its shader too, and the outline and the markers
            // read it after.
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.textures.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        self.grid.render(&mut pass);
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
    pub fn read_rgba(&self) -> Vec<u8> {
        let (device, queue) = (&self.device, &self.queue);
        let [width, height] = self.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Viewport Readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.encoder();
        encoder.copy_texture_to_buffer(
            self.textures.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            self.textures.color.size(),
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

impl Textures {
    fn new(device: &wgpu::Device, [width, height]: [u32; 2]) -> Self {
        let make = |label, (format, view_formats), usage| {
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
                usage: usage
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats,
                texture_binding_view_dimension: None,
            })
        };
        let copied = wgpu::TextureUsages::COPY_SRC;
        let color = make(
            "Viewport Color",
            (COLOR_FORMAT, &[SHOWN_FORMAT][..]),
            copied,
        );
        let depth_format = (vibe_engine::renderer::OBJECT_DEPTH_FORMAT, &[][..]);
        let depth = make("Viewport Depth", depth_format, wgpu::TextureUsages::empty());
        let shape = make(
            "Selection Depth",
            depth_format,
            wgpu::TextureUsages::empty(),
        );
        Self {
            color_view: color.create_view(&wgpu::TextureViewDescriptor::default()),
            shown: color.create_view(&wgpu::TextureViewDescriptor {
                format: Some(SHOWN_FORMAT),
                usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
                ..Default::default()
            }),
            depth: depth.create_view(&wgpu::TextureViewDescriptor::default()),
            shape: shape.create_view(&wgpu::TextureViewDescriptor::default()),
            color,
        }
    }
}

/// How many pixels of the picture make a point of the pane: 1 before the pane was laid out.
fn pixels_per_point(pane: egui::Rect, [_, height]: [u32; 2]) -> f32 {
    let points = pane.height();
    if points.is_finite() && points > 0.0 {
        height as f32 / points
    } else {
        1.0
    }
}

/// The name of a backend as its makers write it.
fn backend_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Dx12 => "Direct3D 12",
        wgpu::Backend::Gl => "OpenGL",
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        _ => "no backend",
    }
}

#[cfg(test)]
mod game_tests;
