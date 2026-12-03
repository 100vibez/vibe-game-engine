//! Headless test of the 3D viewport: no window, real GPU or software driver.

use vibe_editor_egui_spike::shell::EditorShell;
use vibe_editor_egui_spike::viewport_target::ViewportTarget;

#[test]
fn viewport_draws_the_scene_into_its_texture() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("an adapter is found");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a device is created");
    let mut egui_renderer = egui_wgpu::Renderer::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        egui_wgpu::RendererOptions::default(),
    );
    let mut target = ViewportTarget::new(&device, &mut egui_renderer);
    let mut shell = EditorShell::with_demo_scene();
    shell.viewport.size_px = [640, 360];

    target.render(&device, &queue, &mut egui_renderer, &mut shell);

    assert_eq!(target.size(), [640, 360]);
    assert!(shell.viewport.texture.is_some());
    let pixels = target.read_rgba(&device, &queue);
    let background = &pixels[..4];
    let drawn = pixels
        .chunks(4)
        .filter(|pixel| *pixel != background)
        .count();
    assert!(
        drawn > 2_000,
        "only {drawn} pixels differ from the background"
    );

    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("viewport.png");
    image::RgbaImage::from_raw(640, 360, pixels)
        .expect("pixel buffer matches the size")
        .save(&out)
        .expect("picture is written");
    println!("wrote {}", out.display());
}
