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
    verify_retirement(&mut target, &mut painter, &mut shell, id);
}

fn verify_retirement(
    target: &mut ViewportTarget,
    painter: &mut EguiPainter,
    shell: &mut EditorShell,
    id: egui::TextureId,
) {
    assert!(painter.contains_texture(id));
    // Layout already named this ID before Play ended.
    let shapes = last_game_shapes(id);
    target.render(painter, shell);
    assert!(
        shell.viewport.game_texture.is_none(),
        "the pane no longer names the game texture"
    );
    assert!(target.game.is_none(), "no current game frame");
    assert_eq!(
        target.retired_game.len(),
        1,
        "retain the texture through submission"
    );
    assert!(
        painter.contains_texture(id),
        "the binding is live until egui submission"
    );
    submit_shapes(target, painter, &shapes);
    target.frame_submitted(painter);
    assert!(
        target.retired_game.is_empty(),
        "the window released its last game texture"
    );
    assert!(
        !painter.contains_texture(id),
        "the painter released the binding"
    );
    let pixel = target.read_rgba();
    assert_eq!(
        &pixel[..4],
        &[255, 0, 0, 255],
        "the last laid-out game shape was painted"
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
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[SHOWN_FORMAT],
        texture_binding_view_dimension: None,
    });
    let pixels = [255, 0, 0, 255].repeat(64 * 64);
    target.queue.write_texture(
        texture.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(256),
            rows_per_image: None,
        },
        texture.size(),
    );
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

fn last_game_shapes(id: egui::TextureId) -> [egui::ClippedPrimitive; 1] {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(64.0, 64.0));
    let mut mesh = egui::Mesh::with_texture(id);
    mesh.add_rect_with_uv(
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    [egui::ClippedPrimitive {
        clip_rect: rect,
        primitive: egui::epaint::Primitive::Mesh(mesh),
    }]
}

fn submit_shapes(
    target: &ViewportTarget,
    painter: &mut EguiPainter,
    shapes: &[egui::ClippedPrimitive],
) {
    let screen = crate::window::Screen {
        size_in_pixels: [64, 64],
        pixels_per_point: 1.0,
    };
    painter.prepare(&target.device, &target.queue, shapes, &screen);
    let mut encoder = target.device.create_command_encoder(&Default::default());
    let output = target
        .textures
        .color
        .create_view(&wgpu::TextureViewDescriptor {
            format: Some(SHOWN_FORMAT),
            usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
            ..Default::default()
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        painter.paint(&mut pass, shapes, &screen);
    }
    target.queue.submit([encoder.finish()]);
}
