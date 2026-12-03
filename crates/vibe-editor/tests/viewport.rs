//! REQ-EDITOR-003: the viewport pane shows the active scene, drawn with no window.
//!
//! The scene is rendered into the viewport's texture on a real GPU or a software driver, and
//! the picture is read back.

use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;
use vibe_editor::window::ViewportTarget;

const SIZE: [u32; 2] = [640, 360];

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    egui_renderer: egui_wgpu::Renderer,
}

fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("an adapter is found");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a device is created");
    let egui_renderer = egui_wgpu::Renderer::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        egui_wgpu::RendererOptions::default(),
    );
    Gpu {
        device,
        queue,
        egui_renderer,
    }
}

fn shell(dir: &TempDir) -> EditorShell {
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut shell = EditorShell::new(session);
    shell.viewport.size_px = SIZE;
    shell
}

/// Renders the shell's scene and returns the picture as RGBA pixels.
fn render(gpu: &mut Gpu, target: &mut ViewportTarget, shell: &mut EditorShell) -> Vec<[u8; 4]> {
    target.render(&gpu.device, &gpu.queue, &mut gpu.egui_renderer, shell);
    target
        .read_rgba(&gpu.device, &gpu.queue)
        .as_chunks::<4>()
        .0
        .to_vec()
}

fn differing(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

fn save(name: &str, pixels: &[[u8; 4]]) {
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    image::RgbaImage::from_raw(SIZE[0], SIZE[1], pixels.concat())
        .expect("pixel buffer matches the size")
        .save(&out)
        .expect("picture is written");
    println!("wrote {}", out.display());
}

#[test]
fn req_editor_003_viewport_draws_grid_entities_and_follows_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.egui_renderer);
    let mut shell = shell(&dir);

    // No scene: the grid alone, at the size the pane asked for.
    let grid_only = render(&mut gpu, &mut target, &mut shell);
    assert_eq!(target.size(), SIZE);
    assert!(shell.viewport.texture.is_some());
    let background = grid_only[0];
    let grid_pixels = grid_only.iter().filter(|p| **p != background).count();
    assert!(grid_pixels > 500, "the grid drew {grid_pixels} pixels");

    // An empty scene looks the same as no scene.
    shell.session.new_scene();
    let empty_scene = render(&mut gpu, &mut target, &mut shell);
    assert_eq!(differing(&grid_only, &empty_scene), 0);

    // An entity changes the picture.
    shell.session.create_entity("Cube");
    let with_entity = render(&mut gpu, &mut target, &mut shell);
    let entity_pixels = differing(&empty_scene, &with_entity);
    assert!(
        entity_pixels > 500,
        "the entity drew {entity_pixels} pixels"
    );
    save("viewport_entity.png", &with_entity);

    // Moving the camera changes the picture.
    shell.session.camera.orbit(60.0, 20.0, 0.01);
    let orbited = render(&mut gpu, &mut target, &mut shell);
    assert!(differing(&with_entity, &orbited) > 500);

    // Undoing the creation brings back the picture of the empty scene.
    shell.session.camera = Default::default();
    shell.session.undo();
    let undone = render(&mut gpu, &mut target, &mut shell);
    assert_eq!(differing(&empty_scene, &undone), 0);
}

#[test]
fn req_editor_003_viewport_target_follows_the_pane_size() {
    let dir = TempDir::new().expect("temp dir");
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.egui_renderer);
    let mut shell = shell(&dir);

    target.render(&gpu.device, &gpu.queue, &mut gpu.egui_renderer, &mut shell);
    assert_eq!(target.size(), SIZE);

    shell.viewport.size_px = [320, 200];
    target.render(&gpu.device, &gpu.queue, &mut gpu.egui_renderer, &mut shell);
    assert_eq!(target.size(), [320, 200]);

    // A pane with no area keeps the last size.
    shell.viewport.size_px = [0, 200];
    target.render(&gpu.device, &gpu.queue, &mut gpu.egui_renderer, &mut shell);
    assert_eq!(target.size(), [320, 200]);
}
