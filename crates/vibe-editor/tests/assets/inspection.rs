//! Selection is read-only and follows a file revision, even without an open scene.
use super::*;
use std::fs;

pub(super) fn wait(h: &mut Shell, label: &str) {
    let now = Instant::now();
    while h.query_all_by_label(label).next().is_none() {
        assert!(now.elapsed() < THUMBNAIL_TIMEOUT, "waiting for {label}");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn picture(path: &Path, w: u32) {
    image::RgbaImage::new(w, 3).save(path).expect("image");
}

#[test]
fn req_editor_292_keyboard_selection_without_a_scene_in_both_views() {
    for (list, key) in [(false, egui::Key::Space), (true, egui::Key::Enter)] {
        let dir = TempDir::new().expect("folder");
        let (s, content) = session(&dir);
        let path = content.join("wide.png");
        picture(&path, 9);
        let before = fs::read(&path).expect("source");
        let mut h = harness_for(s, 0.25);
        if list {
            h.get_by_label("List").click();
            h.run();
        }

        h.get_by_label("wide.png").focus();
        h.run();
        assert!(h.get_by_label("wide.png").is_focused());
        h.key_press(key);
        h.run();
        wait(&mut h, "9 × 3 pixels");
        h.get_by_label("Content/wide.png");
        h.get_by_label("Colour space metadata: unspecified");
        h.get_by_label("Preview of wide.png");
        assert!(h.state().session.active_document().is_none());
        assert_eq!(fs::read(&path).expect("unchanged"), before);
        h.state_mut().session.selected_asset_path = None;
        h.run();
        h.get_by_label("Nothing selected");
    }
}

#[test]
fn req_editor_292_refresh_replaces_details_and_recovers() {
    let dir = TempDir::new().expect("folder");
    let (mut s, content) = session(&dir);
    let path = content.join("image.png");
    picture(&path, 11);
    s.open_scene(&content.join("Scenes/level.vscene"));
    assert!(s.active_document().is_some() && !s.is_active_scene_dirty());
    s.select_asset(path.clone());
    let mut h = harness_for(s, 0.25);
    wait(&mut h, "11 × 3 pixels");
    let meta = vibe_assets::vmeta_path_for(&path);
    fs::write(&meta, b"broken").expect("bad metadata");
    picture(&path, 17);
    h.get_by_label("Refresh").click();
    h.run();
    wait(&mut h, "17 × 3 pixels");
    h.get_by_label_contains("image.png.vmeta");
    for (value, label) in [(true, "sRGB"), (false, "linear")] {
        let mut side = vibe_assets::VMeta::generate_from_asset_type(
            "image.png",
            vibe_assets::AssetType::Texture,
        );
        side.import.srgb = Some(value);
        side.save(&meta).expect("metadata");
        h.get_by_label("Refresh").click();
        h.run();
        wait(&mut h, &format!("Colour space metadata: {label}"));
    }
    assert!(!h.state().session.is_active_scene_dirty());
    assert!(!h.state().session.can_undo());
}

#[test]
fn req_editor_292_model_counts_instances_and_only_the_slots_in_view() {
    let dir = TempDir::new().expect("folder");
    let (mut s, content) = session(&dir);
    let model = crate::model_thumbnails::write_triangle(&content, "arch");
    let mut json: serde_json::Value =
        serde_json::from_slice(&fs::read(&model).expect("file")).expect("json");
    json["nodes"] = serde_json::json!([{"mesh":0},{"mesh":0,"scale":[2,1,1]}]);
    json["scenes"][0]["nodes"] = serde_json::json!([0, 1]);
    json["meshes"][0]["primitives"]
        .as_array_mut()
        .expect("list")
        .push(serde_json::json!({"attributes":{"POSITION":0}}));
    json["materials"][0]["name"] = serde_json::json!("Stone");
    json["materials"]
        .as_array_mut()
        .expect("list")
        .push(serde_json::json!({"name":"Unused"}));
    fs::write(&model, json.to_string()).expect("write fixture");
    s.select_asset(model);
    let mut h = harness_for(s, 0.25);
    wait(&mut h, "4 triangles");
    h.get_by_label("Material 0: Stone");
    h.get_by_label("Default material");
    h.get_by_label("Import scale: 1×");
    assert!(h.query_by_label_contains("Unused").is_none());
    h.get_by_label_contains("No GPU");
    fs::write(content.join("arch.bin"), []).expect("break external buffer");
    h.get_by_label("Refresh").click();
    h.run();
    wait(&mut h, "Could not inspect arch.gltf");
    assert!(h.query_by_label("4 triangles").is_none());
}

#[test]
fn req_editor_292_selection_switch_and_unsupported_recording_discard_old_details() {
    let dir = TempDir::new().expect("folder");
    let (mut s, content) = session(&dir);
    let first = content.join("image.png");
    let second = content.join("image_1.png");
    picture(&first, 12);
    picture(&second, 21);
    s.select_asset(first);
    let mut h = harness_for(s, 0.25);
    h.state_mut().session.select_asset(second);
    h.step();
    wait(&mut h, "21 × 3 pixels");
    assert!(h.query_by_label("12 × 3 pixels").is_none());
    let sound = content.join("cue.ogg");
    fs::write(
        &sound,
        include_bytes!("../../src/shell/recording/stereo.ogg"),
    )
    .expect("stereo");
    h.state_mut().session.select_asset(sound.clone());
    wait(&mut h, "Duration 0.26 s");
    assert!(h.query_by_label("21 × 3 pixels").is_none());
    fs::write(&sound, b"bad").expect("replace");
    h.get_by_label("Refresh").click();
    h.run();
    wait(&mut h, "Could not inspect cue.ogg");
    assert!(h.query_by_label("Duration 0.26 s").is_none());
}

#[test]
fn req_editor_293_grid_and_list_use_the_same_saved_picture_without_opening_a_tab() {
    crate::support::gpu_driver::keep_driver_loaded();
    let Ok(gpu) = pollster::block_on(vibe_renderer::RenderContext::new_headless(160, 160)) else {
        return;
    };
    let dir = TempDir::new().expect("folder");
    let (mut s, content) = session(&dir);
    let path = content.join("studio.vscene");
    let mut scene = vibe_scene::SceneDocument::new("Studio");
    let camera = scene.create_entity("Camera");
    scene
        .set_component(camera, "Camera", &vibe_renderer::Camera::default())
        .expect("camera");
    scene.save(&path).expect("save");
    let original = fs::read(&path).expect("scene");
    s.select_asset(crate::model_thumbnails::write_triangle(&content, "arch"));
    let mut h = harness_for(s, 0.25);
    let label = "Thumbnail of studio.vscene";
    let now = Instant::now();
    while h.query_by_label(label).is_none() || h.query_by_label("Preview of arch.gltf").is_none() {
        assert!(
            now.elapsed() < THUMBNAIL_TIMEOUT,
            "waiting for both pictures"
        );
        h.state_mut()
            .render_asset_thumbnails(&gpu.instance, &gpu.adapter, &gpu.device, &gpu.queue);
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    let grid = h.get_by_label(label).rect();
    assert_eq!(grid.width(), grid.height());
    h.get_by_label("List").click();
    h.run();
    let list = h.get_by_label(label).rect();
    assert_eq!(list.width(), list.height());
    assert!(list.width() < grid.width());
    h.get_by_label("studio.vscene").click();
    h.run();
    assert_eq!(h.state().session.selected_asset_path.as_ref(), Some(&path));
    assert!(h.state().session.active_document().is_none());
    assert_eq!(fs::read(path).expect("unchanged"), original);
}
