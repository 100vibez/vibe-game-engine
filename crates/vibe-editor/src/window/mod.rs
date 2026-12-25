//! The window of the editor: event loop, surface, and the frame that draws the shell.
//!
//! Everything the user can do is in [`crate::shell`] and [`crate::session`]; this module only
//! gives them a window, input and a GPU.

mod egui_painter;
mod file_picker;
mod gpu;
mod marker_depth;
mod outline;
mod scene_picture;
mod skipped_frames;
mod viewport_target;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use vibe_engine::renderer::{RenderError, SUPPORTED_BACKENDS_NOTE};

use crate::session::EditorSession;
use crate::shell::{install_theme, EditorShell};

use gpu::Gpu;

pub use egui_painter::{EguiPainter, PainterOptions, Screen};
pub use scene_picture::{viewport_config, GpuHandles};
pub use viewport_target::ViewportTarget;

/// How to run the editor window.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Where the preferences are read and saved. `None` is the user's configuration directory.
    pub preferences_path: Option<PathBuf>,
    /// Close the window after this many presented frames. `None` runs until the user exits.
    pub exit_after_frames: Option<u64>,
    /// Close the window when the run has lasted this long. `None` sets no limit.
    pub exit_after: Option<Duration>,
    /// Changes the session after the editor has started and before the window opens. A
    /// window trial uses it to make the state it needs, such as a scene with changes.
    pub prepare: Option<fn(&mut EditorSession)>,
    /// Minimises the window once it has presented this many frames and the system has said
    /// that it is visible, as the user may: then it cannot draw. `None` leaves it as it is.
    pub minimise_after_frames: Option<u64>,
}

/// How long the editor waits before it tries again after the window gave no texture to
/// draw into, for example while it is hidden.
const RETRY_AFTER_NO_FRAME: Duration = Duration::from_millis(100);

/// What a run of the editor window did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// How many frames were presented to the window.
    pub frames_presented: u64,
    /// How long before the end of the run the last frame was presented. `None` when no
    /// frame was presented.
    pub idle_at_end: Option<Duration>,
    /// How many times the window gave no texture to draw into, for example while it was
    /// hidden, minimised or covered by other windows.
    pub frames_skipped: u64,
    /// The title of the window when the run ended, as the window reports it. `None` when no
    /// window was opened. Empty where the platform cannot report it: X11 and Wayland.
    pub window_title: Option<String>,
    /// Whether the window was minimised, as [`RunOptions::minimise_after_frames`] asks. It is
    /// not when the system never said that the window can be seen, for example while the
    /// screen is locked.
    pub minimised: bool,
}

/// Why the editor window could not run.
#[derive(Debug, thiserror::Error)]
pub enum WindowError {
    /// The event loop could not be created or stopped with an error.
    #[error("event loop: {0}")]
    EventLoop(#[from] winit::error::EventLoopError),
    /// The window could not be created.
    #[error("cannot create the window: {0}")]
    CreateWindow(#[from] winit::error::OsError),
    /// No surface could be created for the window.
    #[error("cannot create the surface: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    /// No GPU adapter of an API that the engine draws with can draw to the window.
    #[error(
        "no GPU adapter for the window. {note} Reason: {0}",
        note = SUPPORTED_BACKENDS_NOTE
    )]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    /// The GPU device could not be created.
    #[error("cannot create the GPU device: {0}")]
    Device(#[from] RenderError),
    /// The engine's renderer, which draws the viewport, could not be created.
    #[error("cannot create the renderer of the viewport: {0}")]
    Renderer(String),
    /// The adapter cannot present to the window's surface.
    #[error("the GPU adapter cannot present to the window")]
    UnsupportedSurface,
}

/// Opens the editor window and runs it until the user exits or `options` ends the run.
///
/// # Errors
///
/// Returns a [`WindowError`] when the event loop, the window or the GPU cannot be set up.
pub fn run(options: RunOptions) -> Result<RunReport, WindowError> {
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let mut session = match options.preferences_path {
        Some(path) => EditorSession::with_preferences_path(path),
        None => EditorSession::load(),
    };
    // The build in the background wakes the window when it has something to show, so that
    // an idle editor draws nothing (REQ-EDITOR-257).
    let proxy = event_loop.create_proxy();
    session.set_background_build_waker(Arc::new(move || {
        // The loop is gone once the window has closed; nothing is left to wake.
        let _ = proxy.send_event(Wake);
    }));
    let mut shell = EditorShell::new(session);
    shell.set_file_picker(Box::new(file_picker::NativeFilePicker));
    shell.start();
    if let Some(prepare) = options.prepare {
        prepare(&mut shell.session);
    }

    let ctx = egui::Context::default();
    install_theme(&ctx);
    let mut app = App {
        shell,
        ctx,
        gpu: None,
        frames_presented: 0,
        frames_skipped: 0,
        minimise_after_frames: options.minimise_after_frames,
        seen_visible: false,
        minimised: false,
        last_frame: None,
        exit_after_frames: options.exit_after_frames,
        deadline: options.exit_after.map(|limit| Instant::now() + limit),
        next_redraw: Some(Instant::now()),
        window_title: None,
        welcome_size: false,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error),
        None => Ok(RunReport {
            frames_presented: app.frames_presented,
            idle_at_end: app.last_frame.map(|at| at.elapsed()),
            frames_skipped: app.frames_skipped,
            window_title: app.window_title,
            minimised: app.minimised,
        }),
    }
}

/// What another thread sends the event loop to have the window draw a frame.
#[derive(Debug, Clone, Copy)]
struct Wake;

struct App {
    shell: EditorShell,
    ctx: egui::Context,
    gpu: Option<Gpu>,
    frames_presented: u64,
    frames_skipped: u64,
    /// Taken when the window is minimised.
    minimise_after_frames: Option<u64>,
    /// Whether the system has said that the window can be seen.
    seen_visible: bool,
    /// Whether the window was minimised.
    minimised: bool,
    /// When the last frame was presented.
    last_frame: Option<Instant>,
    exit_after_frames: Option<u64>,
    /// When the run ends whatever was presented.
    deadline: Option<Instant>,
    /// When the next frame is due. `None` waits for input: nothing on the screen changes
    /// until then, so no frame is drawn.
    next_redraw: Option<Instant>,
    /// The title of the window when the run ended.
    window_title: Option<String>,
    /// Whether the window has the size of the welcome window, not the editor's own.
    welcome_size: bool,
    error: Option<WindowError>,
}

impl App {
    /// Saves the window size and the pane layout with the preferences, notes the title of
    /// the window for the report, ends a round of autosave that writes, and stops the event
    /// loop.
    fn exit(&mut self, event_loop: &ActiveEventLoop) {
        self.shell.store_layout();
        // Before the process ends, so that the round leaves no hidden file (REQ-EDITOR-285).
        self.shell.session.stop_autosave();
        if let Some(gpu) = &self.gpu {
            self.window_title = Some(gpu.window_title());
            // The size of the welcome window is not the editor's.
            if !self.welcome_size {
                let size = gpu.logical_size();
                self.shell
                    .session
                    .preferences
                    .update_window_size(size.width, size.height);
            }
        }
        if let Err(e) = self.shell.session.save_preferences() {
            log::error!("Failed to save preferences: {e}");
        }
        event_loop.exit();
    }

    /// Draws a frame and decides when the next one is due.
    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        let now = Instant::now();
        self.next_redraw = match gpu.frame(&self.ctx, &mut self.shell) {
            Some(wait) => {
                self.frames_presented += 1;
                self.last_frame = Some(now);
                let frames_done = self
                    .minimise_after_frames
                    .is_some_and(|frames| self.frames_presented >= frames);
                if frames_done && self.seen_visible {
                    self.minimise_after_frames = None;
                    self.minimised = true;
                    gpu.minimise();
                }
                // A run that counts frames draws them one after the other.
                let wait = if self.exit_after_frames.is_some() {
                    Duration::ZERO
                } else {
                    wait
                };
                now.checked_add(wait)
            }
            None => {
                // No frame runs the shell, so its work that needs no picture runs here.
                self.frames_skipped += 1;
                self.shell.run_without_frame(now);
                Some(now + RETRY_AFTER_NO_FRAME)
            }
        };
        gpu.set_title(&self.shell.window_title());
        self.follow_window_size();
        let frames_done = self
            .exit_after_frames
            .is_some_and(|limit| self.frames_presented >= limit);
        if frames_done || self.shell.exit_requested() {
            self.exit(event_loop);
        }
    }
}

impl App {
    /// The logical size that the window takes now: the welcome window's while it is shown,
    /// and else the editor's from the preferences.
    fn wanted_size(&self) -> [u32; 2] {
        if let Some(size) = self.shell.window_size_wanted() {
            // A size of a few hundred points, never negative.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return [size.x.round() as u32, size.y.round() as u32];
        }
        let preferences = &self.shell.session.preferences;
        [preferences.window_width, preferences.window_height]
    }

    /// Gives the window the size of the welcome window when it opens, and the editor's own
    /// when it closes (REQ-EDITOR-200).
    fn follow_window_size(&mut self) {
        let welcome = self.shell.window_size_wanted().is_some();
        if welcome == self.welcome_size {
            return;
        }
        self.welcome_size = welcome;
        let Some(gpu) = &self.gpu else {
            return;
        };
        if welcome {
            // The editor's size, to come back to when a project opens.
            let size = gpu.logical_size();
            let preferences = &mut self.shell.session.preferences;
            preferences.update_window_size(size.width, size.height);
        }
        gpu.resize_centred(self.wanted_size());
    }
}

/// A queued redraw can still arrive after exit was requested and before the GPU is dropped.
fn handle_redraw(exiting: bool, draw: impl FnOnce()) {
    if !exiting {
        draw();
    }
}

/// The action to take before the event loop sleeps.
#[derive(Debug, PartialEq, Eq)]
enum BeforeWait {
    Exiting,
    Exit,
    Redraw,
    Wait,
}

/// An exit already in progress takes precedence over both the deadline and a due redraw.
fn before_wait(
    exiting: bool,
    now: Instant,
    deadline: Option<Instant>,
    next_redraw: Option<Instant>,
) -> BeforeWait {
    if exiting {
        return BeforeWait::Exiting;
    }
    if deadline.is_some_and(|at| now >= at) {
        return BeforeWait::Exit;
    }
    if next_redraw.is_some_and(|at| now >= at) {
        return BeforeWait::Redraw;
    }
    BeforeWait::Wait
}

impl ApplicationHandler<Wake> for App {
    /// Another thread has something to show: the next frame is due now.
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: Wake) {
        self.next_redraw = Some(Instant::now());
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let size = self.wanted_size();
        self.welcome_size = self.shell.window_size_wanted().is_some();
        match Gpu::new(event_loop, &self.ctx, size) {
            Ok(gpu) => {
                if self.welcome_size {
                    gpu.resize_centred(size);
                }
                self.gpu = Some(gpu);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    /// Releases the window and the GPU while the event loop still exists: the surface must
    /// not outlive the connection to the display.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.gpu = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        gpu.on_window_event(&event);
        match event {
            // The shell asks about unsaved changes first; the frame exits once it may.
            WindowEvent::CloseRequested => self.shell.request_exit(),
            WindowEvent::Resized(size) => gpu.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                return handle_redraw(event_loop.exiting(), || self.redraw(event_loop));
            }
            WindowEvent::Occluded(occluded) => self.seen_visible |= !occluded,
            _ => {}
        }
        // Any other event may change what is shown.
        self.next_redraw = Some(Instant::now());
    }

    /// Hands the motion of the mouse to a game in the Viewport that has the input; the
    /// window does not report it while the pointer is held in place.
    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        let DeviceEvent::MouseMotion { delta } = event else {
            return;
        };
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        if self.shell.session.game_has_input() {
            gpu.on_mouse_motion(delta);
            self.next_redraw = Some(Instant::now());
        }
    }

    /// Asks for the frame that is due, ends a run whose time is over, and otherwise lets the
    /// event loop sleep until the next frame is due or input arrives.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match before_wait(
            event_loop.exiting(),
            Instant::now(),
            self.deadline,
            self.next_redraw,
        ) {
            BeforeWait::Exiting => return,
            BeforeWait::Exit => return self.exit(event_loop),
            BeforeWait::Redraw => {
                self.next_redraw = None;
                if let Some(gpu) = &self.gpu {
                    gpu.request_redraw();
                }
            }
            BeforeWait::Wait => {}
        }
        let wake = match (self.next_redraw, self.deadline) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

#[cfg(test)]
mod tests {
    use super::{before_wait, handle_redraw, BeforeWait, Instant};

    #[test]
    fn req_editor_005_exit_stops_redraw_requests_and_repeated_exit() {
        let now = Instant::now();
        let due = Some(now);
        let future = Some(now + std::time::Duration::from_secs(1));
        assert_eq!(before_wait(false, now, future, future), BeforeWait::Wait);
        assert_eq!(before_wait(false, now, future, due), BeforeWait::Redraw);
        assert_eq!(before_wait(false, now, None, None), BeforeWait::Wait);
        assert_eq!(before_wait(false, now, None, due), BeforeWait::Redraw);
        assert_eq!(before_wait(false, now, due, due), BeforeWait::Exit);
        assert_eq!(before_wait(true, now, None, due), BeforeWait::Exiting);
        assert_eq!(before_wait(true, now, due, due), BeforeWait::Exiting);
    }

    #[test]
    fn req_editor_005_queued_redraws_after_exit_do_not_draw() {
        let mut presented = 0;
        // Two more redraw callbacks arrive before the event loop finishes exiting.
        for _ in 0..5 {
            let exiting = presented >= 3;
            handle_redraw(exiting, || presented += 1);
        }
        assert_eq!(presented, 3);
    }
}
