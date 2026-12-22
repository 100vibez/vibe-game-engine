//! The window's last game texture and painter binding live only while Play displays them.

use super::*;
use crate::window::PainterOptions;
use vibe_engine::renderer::RenderContext;

#[test]
fn req_editor_291_viewport_target_drops_game_texture_and_binding_when_play_ends() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(
            std::env::var_os("VIBE_REQUIRE_GPU").is_none(),
            "GPU required"
        );
        eprintln!("not run: no GPU for ViewportTarget");
        return;
    };
    let (device, queue) = pollster::block_on(RenderContext::request_device(&adapter)).expect("GPU");
    let mut painter = EguiPainter::new(&device, SHOWN_FORMAT, PainterOptions::default());
    let mut target = ViewportTarget::new((instance, adapter, device.clone(), queue), &mut painter)
        .expect("viewport target");
    let dir = tempfile::TempDir::new().expect("preferences folder");
    let mut shell = EditorShell::new(EditorSession::with_preferences_path(
        dir.path().join("preferences.json"),
    ));
    shell.viewport.size_px = [64, 64];
    let id = register_game_frame(&device, &mut painter, &mut target, &mut shell);
    assert!(painter.contains_texture(id));
    target.render(&mut painter, &mut shell);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    assert!(
        target.game.is_none(),
        "the window released its last game texture"
    );
    assert!(
        !painter.contains_texture(id),
        "the painter released the binding"
    );
    assert!(
        shell.viewport.game_texture.is_none(),
        "the pane no longer names the game texture"
    );
    eprintln!("ViewportTarget texture and binding lifetime exercised");
}

fn register_game_frame(
    device: &wgpu::Device,
    painter: &mut EguiPainter,
    target: &mut ViewportTarget,
    shell: &mut EditorShell,
) -> egui::TextureId {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("last game frame"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[SHOWN_FORMAT],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(SHOWN_FORMAT),
        ..Default::default()
    });
    let id = painter.register_native_texture(device, &view, wgpu::FilterMode::Linear);
    target.game = Some(GameFrame { texture, id });
    shell.viewport.game_texture = Some(id);
    drop(view);
    id
}
