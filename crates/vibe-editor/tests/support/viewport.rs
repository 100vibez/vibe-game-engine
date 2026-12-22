//! The viewport on a GPU or a software driver with no window, and its picture.

use image::RgbaImage;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;
use vibe_editor::window::{EguiPainter, GpuHandles, PainterOptions, ViewportTarget};
use vibe_engine::renderer::RenderContext;
use vibe_scene::SceneDocument;

use super::gpu_driver::keep_driver_loaded;

/// The size of the pictures.
pub const SIZE: [u32; 2] = [640, 360];

/// The device that the window of the editor asks for.
pub fn gpu() -> GpuHandles {
    keep_driver_loaded();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let options = wgpu::RequestAdapterOptions::default();
    let adapter = pollster::block_on(instance.request_adapter(&options)).expect("an adapter");
    let (device, queue) =
        pollster::block_on(RenderContext::request_device(&adapter)).expect("a device");
    (instance, adapter, device, queue)
}

/// The part of the window that draws the viewport.
pub struct Viewport {
    pub target: ViewportTarget,
    painter: EguiPainter,
}

impl Viewport {
    pub fn new() -> Self {
        let gpu = gpu();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut painter = EguiPainter::new(&gpu.2, format, PainterOptions::default());
        let target = ViewportTarget::new(gpu, &mut painter).expect("the engine's renderer");
        Self { target, painter }
    }

    /// Draws the active scene. Returns whether the interface has to be drawn again.
    pub fn draw(&mut self, shell: &mut EditorShell) -> bool {
        let news = self.target.render(&mut self.painter, shell);
        self.target.frame_submitted(&mut self.painter);
        news
    }

    /// Draws the active scene and returns the picture.
    pub fn render(&mut self, shell: &mut EditorShell) -> RgbaImage {
        self.draw(shell);
        let [width, height] = self.target.size();
        let pixels = self.target.read_rgba();
        RgbaImage::from_raw(width, height, pixels).expect("a picture of the size")
    }
}

impl Viewport {
    /// Draws the active scene until the picture has settled (REQ-EDITOR-095), and returns
    /// the picture with the number of pictures drawn.
    pub fn settle(&mut self, shell: &mut EditorShell) -> (RgbaImage, u32) {
        let mut pictures = 1;
        while self.draw(shell) {
            pictures += 1;
            assert!(pictures < 2000, "the picture does not settle");
        }
        let [width, height] = self.target.size();
        let pixels = self.target.read_rgba();
        let picture = RgbaImage::from_raw(width, height, pixels).expect("a picture of the size");
        (picture, pictures)
    }
}

/// A shell whose viewport pane has the size [`SIZE`], with `scene` open.
pub fn shell_with(mut session: EditorSession, scene: SceneDocument) -> EditorShell {
    session.new_scene();
    *session.active_document_mut().expect("a scene is open") = scene;
    // That the scene was made.
    session.take_notices();
    let mut shell = EditorShell::new(session);
    shell.viewport.size_px = SIZE;
    shell
}

/// How many pixels are not the same.
pub fn differing(a: &RgbaImage, b: &RgbaImage) -> usize {
    a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
}

/// Keeps a picture for a look at it, and prints where it is.
pub fn save(name: &str, picture: &RgbaImage) {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../viewport-pictures");
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let file = folder.join(format!("{name}.png"));
    picture.save(&file).expect("the picture is written");
    println!("wrote {}", file.display());
}
