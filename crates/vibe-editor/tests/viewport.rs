//! REQ-EDITOR-003: the viewport pane shows the active scene, drawn with no window; and
//! REQ-EDITOR-070, criterion 2: disabled entities take no room from the enabled ones.
//!
//! The scene is rendered into the viewport's texture on a real GPU or a software driver, and
//! the picture is read back.

use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};
use vibe_editor::window::{EguiPainter, PainterOptions, ViewportTarget};

const SIZE: [u32; 2] = [640, 360];

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: EguiPainter,
}

fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("an adapter is found");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a device is created");
    let painter = EguiPainter::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        PainterOptions::default(),
    );
    Gpu {
        device,
        queue,
        painter,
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
    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, shell);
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
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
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
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
    let mut shell = shell(&dir);

    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, &mut shell);
    assert_eq!(target.size(), SIZE);

    shell.viewport.size_px = [320, 200];
    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, &mut shell);
    assert_eq!(target.size(), [320, 200]);

    // A pane with no area keeps the last size.
    shell.viewport.size_px = [0, 200];
    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, &mut shell);
    assert_eq!(target.size(), [320, 200]);
}

#[test]
fn req_editor_003_the_pane_asks_for_its_size_in_physical_pixels() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    // Two physical pixels per point, as on a Retina display.
    let in_pixels = |rect: egui::Rect| {
        [rect.width(), rect.height()].map(|points| (points * 2.0).round() as u32)
    };

    let pane = harness.state().viewport.rect;
    assert!(pane.width() > 100.0 && pane.height() > 100.0, "{pane:?}");
    assert_eq!(harness.state().viewport.size_px, in_pixels(pane));

    harness.set_size(egui::vec2(1000.0, 600.0));
    harness.run();
    let resized = harness.state().viewport.rect;
    assert!(resized.width() < pane.width(), "{pane:?} -> {resized:?}");
    assert_eq!(harness.state().viewport.size_px, in_pixels(resized));

    // The picture is rendered at that size.
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
    target.render(
        &gpu.device,
        &gpu.queue,
        &mut gpu.painter,
        harness.state_mut(),
    );
    assert_eq!(target.size(), in_pixels(resized));
}

#[test]
fn req_editor_003_a_pane_with_no_area_keeps_the_last_size() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
    let shell = harness.state_mut();
    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, shell);
    let size = target.size();
    assert!(size[0] > 100 && size[1] > 100, "{size:?}");

    // A window made as small as it gets, as when it is minimized: the pane has no area.
    harness.set_size(egui::vec2(0.0, 0.0));
    harness.run();
    let asked = harness.state().viewport.size_px;
    assert!(asked.contains(&0), "the pane asks for {asked:?}");
    let shell = harness.state_mut();
    target.render(&gpu.device, &gpu.queue, &mut gpu.painter, shell);
    assert_eq!(target.size(), size);
}

#[test]
fn req_editor_070_disabled_entities_take_no_room_from_the_enabled_ones() {
    let dir = TempDir::new().expect("temp dir");
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
    let mut shell = shell(&dir);
    shell.session.new_scene();
    let empty_scene = render(&mut gpu, &mut target, &mut shell);

    // More disabled entities than the viewport has room for, all at the origin, and then
    // one enabled entity there.
    let document = shell
        .session
        .active_document_mut()
        .expect("a scene is open");
    for index in 0..300 {
        let mut entity = vibe_scene::EntityData::new(format!("Disabled {index}"));
        entity.enabled = false;
        document.add_entity(entity);
    }
    let disabled_only = render(&mut gpu, &mut target, &mut shell);
    assert_eq!(differing(&empty_scene, &disabled_only), 0);

    let document = shell
        .session
        .active_document_mut()
        .expect("a scene is open");
    document.add_entity(vibe_scene::EntityData::new("Enabled"));
    let with_enabled = render(&mut gpu, &mut target, &mut shell);
    let drawn = differing(&empty_scene, &with_enabled);
    assert!(drawn > 500, "the 301st entity drew {drawn} pixels");
}

#[test]
fn req_editor_069_a_child_is_drawn_at_its_world_transform() {
    use glam::{Quat, Vec3};
    use vibe_core::Transform;
    use vibe_scene::EntityData;

    let dir = TempDir::new().expect("temp dir");
    let mut gpu = gpu();
    let mut target = ViewportTarget::new(&gpu.device, &mut gpu.painter);
    let mut shell = shell(&dir);
    shell.session.new_scene();
    let parent = Transform {
        position: Vec3::new(5.0, 0.0, 0.0),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };
    let own = Transform::from_xyz(1.0, 0.0, 0.0);
    let document = shell
        .session
        .active_document_mut()
        .expect("a scene is open");
    let parent_id = document.add_entity(EntityData::new("Parent").with_transform(parent));
    let child_id = document.add_entity(EntityData::new("Child").with_transform(own));
    let unlinked = render(&mut gpu, &mut target, &mut shell);

    let document = shell
        .session
        .active_document_mut()
        .expect("a scene is open");
    document.get_entity_mut(child_id).expect("child").parent = Some(parent_id);
    let linked = render(&mut gpu, &mut target, &mut shell);

    // The same child as a root at the place that the parent gives it.
    let document = shell
        .session
        .active_document_mut()
        .expect("a scene is open");
    let child = document.get_entity_mut(child_id).expect("child");
    child.parent = None;
    child.transform = Transform {
        position: Vec3::new(5.0, 0.0, -2.0),
        ..parent
    };
    let placed = render(&mut gpu, &mut target, &mut shell);

    assert!(
        differing(&unlinked, &linked) > 500,
        "the parent moves the child"
    );
    let off = differing(&placed, &linked);
    assert!(
        off < 50,
        "{off} pixels differ from the child placed by hand"
    );
}
