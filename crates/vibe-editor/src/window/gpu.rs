//! The window, its surface and the egui painter, and the frame that uses them.

use std::sync::Arc;
use std::time::Duration;

use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Theme, Window, WindowAttributes};

use vibe_engine::renderer::RenderContext;

use crate::shell::EditorShell;

use super::egui_painter::{EguiPainter, PainterOptions, Screen};
use super::skipped_frames::SkippedFrames;
use super::viewport_target::ViewportTarget;
use super::WindowError;

pub(super) struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    egui_state: egui_winit::State,
    painter: EguiPainter,
    viewport: ViewportTarget,
    /// The title the window has, so that it is set only when it changes.
    title: String,
    /// Why frames are skipped, so the log says it once (#1029).
    skipped: SkippedFrames,
}

/// The title of the window until the first frame names the project and the scene.
const INITIAL_TITLE: &str = "Vibe Editor";

/// What the window library is asked for when it opens the window of the logical size
/// `size`. The title bar is dark, as the editor is, also in the light mode of the system
/// (REQ-EDITOR-245).
fn window_attributes(size: [u32; 2]) -> WindowAttributes {
    Window::default_attributes()
        .with_title(INITIAL_TITLE)
        .with_inner_size(winit::dpi::LogicalSize::new(size[0], size[1]))
        .with_theme(Some(Theme::Dark))
}

fn surface_config(
    window: &Window,
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
) -> Result<wgpu::SurfaceConfiguration, WindowError> {
    let physical = window.inner_size();
    let mut config = surface
        .get_default_config(adapter, physical.width.max(1), physical.height.max(1))
        .ok_or(WindowError::UnsupportedSurface)?;
    // egui blends in gamma space and expects a surface format that is not sRGB.
    let formats = surface.get_capabilities(adapter).formats;
    if let Some(format) = formats
        .iter()
        .copied()
        .find(|format| !format.has_srgb_suffix())
    {
        config.format = format;
    }
    Ok(config)
}

impl Gpu {
    /// Opens the window with the logical size `size` and prepares the GPU to draw into it.
    pub fn new(
        event_loop: &ActiveEventLoop,
        ctx: &egui::Context,
        size: [u32; 2],
    ) -> Result<Self, WindowError> {
        let window = Arc::new(event_loop.create_window(window_attributes(size))?);
        let instance = RenderContext::instance()?;
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                // Without a driver of a supported API no surface can be made either: the
                // missing adapter is the reason to give.
                pollster::block_on(instance.request_adapter(&Default::default()))?;
                return Err(error.into());
            }
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        log::info!("Using GPU: {}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(RenderContext::request_device(&adapter))?;

        let config = surface_config(&window, &surface, &adapter)?;
        surface.configure(&device, &config);

        let egui_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let mut painter = EguiPainter::new(&device, config.format, PainterOptions::WINDOW);
        let gpu = (
            instance.clone(),
            adapter.clone(),
            device.clone(),
            queue.clone(),
        );
        let viewport = ViewportTarget::new(gpu, &mut painter).map_err(WindowError::Renderer)?;
        Ok(Self {
            window,
            surface,
            config,
            instance,
            adapter,
            device,
            queue,
            egui_state,
            painter,
            viewport,
            title: INITIAL_TITLE.to_string(),
            skipped: SkippedFrames::default(),
        })
    }

    /// Gives the window the title `title`, if it has another one.
    pub fn set_title(&mut self, title: &str) {
        if self.title != title {
            self.window.set_title(title);
            self.title = title.to_string();
        }
    }

    /// Gives the window's content the logical size `size` and puts the window in the middle
    /// of its screen: the welcome window takes the size of its card, and the editor its own
    /// when the welcome window closes (REQ-EDITOR-200).
    pub fn resize_centred(&self, size: [u32; 2]) {
        let logical = winit::dpi::LogicalSize::new(size[0], size[1]);
        let _ = self.window.request_inner_size(logical);
        let Some(monitor) = self.window.current_monitor() else {
            return;
        };
        let scale = self.window.scale_factor();
        let screen = monitor.size().to_logical::<f64>(scale);
        let origin = monitor.position().to_logical::<f64>(scale);
        let outer = self.window.outer_size().to_logical::<f64>(scale);
        let inner = self.window.inner_size().to_logical::<f64>(scale);
        // The frame around the content (the title bar) stays as it is.
        let width = f64::from(size[0]) + (outer.width - inner.width);
        let height = f64::from(size[1]) + (outer.height - inner.height);
        let x = origin.x + ((screen.width - width) / 2.0).max(0.0);
        let y = origin.y + ((screen.height - height) / 2.0).max(0.0);
        self.window
            .set_outer_position(winit::dpi::LogicalPosition::new(x, y));
    }

    /// Minimises the window.
    pub fn minimise(&self) {
        self.window.set_minimized(true);
    }

    /// The title of the window as the window reports it. Empty where the platform cannot
    /// report it: X11 and Wayland.
    pub fn window_title(&self) -> String {
        self.window.title()
    }

    /// The size of the window's content in logical pixels.
    pub fn logical_size(&self) -> winit::dpi::LogicalSize<u32> {
        self.window
            .inner_size()
            .to_logical(self.window.scale_factor())
    }

    pub fn on_window_event(&mut self, event: &WindowEvent) {
        let _ = self.egui_state.on_window_event(&self.window, event);
    }

    /// Gives egui the motion of the mouse itself, for a game in the Viewport that holds the
    /// pointer (REQ-EDITOR-251).
    pub fn on_mouse_motion(&mut self, delta: (f64, f64)) {
        self.egui_state.on_mouse_motion(delta);
    }

    /// Does what the interface asked of the window: holds the pointer for a game in the
    /// Viewport, or lets it go. The pointer is locked in place where the system can, and kept
    /// in the window elsewhere.
    fn follow_commands(&self, commands: &[egui::ViewportCommand]) {
        use winit::window::CursorGrabMode;
        for command in commands {
            let egui::ViewportCommand::CursorGrab(grab) = command else {
                continue;
            };
            let held = match grab {
                egui::CursorGrab::None => self.window.set_cursor_grab(CursorGrabMode::None),
                _ => self
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined)),
            };
            if let Err(error) = held {
                log::warn!("The pointer cannot be held in the window: {error}");
            }
        }
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// The texture of the window to draw the next frame into, or `None` when the window
    /// gives none: it was reconfigured, or is covered. A skip is logged when it starts and
    /// when it ends, not for each frame (#1029).
    fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return None;
            }
            other => {
                if let Some(line) = self.skipped.skipped(format!("{other:?}")) {
                    log::info!("{line}");
                }
                return None;
            }
        };
        if let Some(line) = self.skipped.drawn() {
            log::info!("{line}");
        }
        Some(frame)
    }

    /// Register the game's texture together with its camera before drawing overlays.
    fn interface(&mut self, ctx: &egui::Context, shell: &mut EditorShell) -> egui::FullOutput {
        let input = self.egui_state.take_egui_input(&self.window);
        // Even when egui repeats layout, take at most one frame of the game.
        let mut game = Some((&mut self.viewport, &mut self.painter));
        let mut show = |shell: &mut EditorShell| {
            if let Some((viewport, painter)) = game.take() {
                viewport.render(painter, shell);
            }
        };
        ctx.run_ui(input, |ui| shell.ui_with_game_frame(ui, &mut show))
    }

    /// Draws one frame of the shell and presents it. Returns how long egui can wait for the
    /// next frame when no input arrives, or `None` when the window gave no texture to draw
    /// into and nothing was presented.
    pub fn frame(&mut self, ctx: &egui::Context, shell: &mut EditorShell) -> Option<Duration> {
        // The surface texture is acquired first: when there is none, nothing else runs, so
        // no egui texture update is left unapplied.
        let frame = self.acquire()?;
        shell.render_asset_thumbnails(&self.instance, &self.adapter, &self.device, &self.queue);

        let mut output = self.interface(ctx, shell);
        self.egui_state
            .handle_platform_output(&self.window, output.platform_output);
        if let Some(viewport) = output.viewport_output.get(&egui::ViewportId::ROOT) {
            self.follow_commands(&viewport.commands);
        }
        // After the interface, so that the picture has the size of the pane, the camera and
        // the changes of this frame, as the gizmo and the markers have.
        let has_news =
            !shell.session.game_in_viewport() && self.viewport.render(&mut self.painter, shell);
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in deltas {
                self.painter
                    .update_texture(&self.device, &self.queue, id, &delta);
            }
        }

        let screen = Screen {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: output.pixels_per_point,
        };
        self.draw(&frame, &jobs, &screen);
        self.queue.present(frame);
        shell
            .viewport
            .stats
            .frame_presented(std::time::Instant::now());
        for id in output.textures_delta.free.drain() {
            self.painter.free_texture(id);
        }
        self.viewport.frame_submitted(&mut self.painter);
        if has_news {
            return Some(Duration::ZERO);
        }
        let viewport = output.viewport_output.get(&egui::ViewportId::ROOT);
        Some(viewport.map_or(Duration::MAX, |viewport| viewport.repaint_delay))
    }

    /// Draws the tessellated interface into the surface texture.
    fn draw(
        &mut self,
        frame: &wgpu::SurfaceTexture,
        jobs: &[egui::ClippedPrimitive],
        screen: &Screen,
    ) {
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.painter
            .prepare(&self.device, &self.queue, jobs, screen);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.painter.paint(&mut pass, jobs, screen);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_245_the_window_asks_for_a_dark_title_bar() {
        let attributes = window_attributes([1600, 1000]);
        assert_eq!(attributes.preferred_theme, Some(Theme::Dark));
        assert_eq!(attributes.title, INITIAL_TITLE);
        let size = winit::dpi::LogicalSize::new(1600.0, 1000.0);
        assert_eq!(attributes.inner_size, Some(size.into()));
    }
}
