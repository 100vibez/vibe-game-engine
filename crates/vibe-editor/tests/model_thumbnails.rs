//! REQ-EDITOR-064: the tile of a model in the Assets pane shows a picture of the model, lit
//! by a studio light on a mid-grey background (REQ-EDITOR-222, in [`studio`]).
//!
//! The pictures are drawn on a real GPU or a software driver, as the window of the editor
//! does once per frame.

mod studio;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_editor::thumbnails::ThumbnailCache;

type Shell = Harness<'static, EditorShell>;

const SIZE: egui::Vec2 = egui::vec2(1280.0, 1000.0);
/// How long a test waits for a picture.
const TIMEOUT: Duration = Duration::from_secs(30);
/// How long a test watches for a picture that must not appear.
const WATCH: Duration = Duration::from_millis(600);

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Gpu {
    crate::support::gpu_driver::keep_driver_loaded();
    let instance =
        vibe_renderer::RenderContext::instance().unwrap_or_else(|error| panic!("{error}"));
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("an adapter is found");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a device is created");
    Gpu { device, queue }
}

/// A project in `dir` with an empty content folder; returns that folder.
fn project(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let content = root.join("Content");
    std::fs::create_dir_all(&content).expect("content folder");
    content
}

/// Writes a model of one red triangle as `name.gltf` and `name.bin`.
pub(crate) fn write_triangle(folder: &Path, name: &str) -> PathBuf {
    let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let mut buffer: Vec<u8> = positions
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    for index in [0u16, 1, 2] {
        buffer.extend(index.to_le_bytes());
    }
    buffer.extend([0, 0]);
    std::fs::write(folder.join(format!("{name}.bin")), &buffer).expect("buffer");
    let gltf = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0 }, "indices": 1, "material": 0
        }] }],
        "materials": [{ "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.0, 0.0, 1.0] } }],
        "buffers": [{ "uri": format!("{name}.bin"), "byteLength": buffer.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36, "target": 34962 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 6, "target": 34963 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] },
            { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
        ]
    });
    let path = folder.join(format!("{name}.gltf"));
    std::fs::write(&path, gltf.to_string()).expect("model");
    path
}

/// A shell with the project of `content` open.
fn shell(dir: &TempDir, content: &Path) -> Shell {
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    let root = content.parent().expect("project root");
    session.open_project(root).expect("project opens");
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(0.25)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// One frame as the window draws it: the GPU is lent to the shell, then the interface runs.
fn frame(harness: &mut Shell, gpu: Option<&Gpu>) {
    if let Some(gpu) = gpu {
        harness
            .state_mut()
            .render_model_thumbnails(&gpu.device, &gpu.queue);
    }
    harness.run();
}

fn has_picture(harness: &Shell, file: &str) -> bool {
    harness
        .query_by_label(&format!("Thumbnail of {file}"))
        .is_some()
}

/// Draws frames until the picture of `file` is shown, or fails after a while.
fn wait_for_picture(harness: &mut Shell, gpu: Option<&Gpu>, file: &str) {
    let start = Instant::now();
    while !has_picture(harness, file) {
        assert!(start.elapsed() < TIMEOUT, "no picture of {file}");
        std::thread::sleep(Duration::from_millis(10));
        frame(harness, gpu);
    }
}

/// Draws frames for a while and fails when the picture of `file` appears.
fn watch_for_no_picture(harness: &mut Shell, gpu: Option<&Gpu>, file: &str) {
    let start = Instant::now();
    while start.elapsed() < WATCH {
        frame(harness, gpu);
        assert!(!has_picture(harness, file), "a picture of {file}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn cache_dir(content: &Path) -> PathBuf {
    let root = content.parent().expect("project root");
    root.join(".vibe").join("Cache").join("thumbnails")
}

/// The folder in the cache folder that keeps the pictures of models.
fn model_pictures(content: &Path) -> PathBuf {
    cache_dir(content).join("models-3")
}

/// How many red pixels each row of the cached picture of `model` has, from the top. The
/// picture is read as a new start of the editor reads it.
fn red_pixels_per_row(content: &Path, model: &Path) -> Vec<usize> {
    let mut cache = ThumbnailCache::with_cache_dir(cache_dir(content));
    cache.request_mesh_thumbnail(model);
    let entry = cache.get_cached(model).expect("the picture is cached");
    let is_red = |pixel: &[u8]| pixel[3] > 0 && pixel[0] > 2 * pixel[1] && pixel[0] > 2 * pixel[2];
    entry
        .texture_data
        .chunks(4 * entry.width as usize)
        .map(|row| row.chunks(4).filter(|pixel| is_red(pixel)).count())
        .collect()
}

#[test]
fn req_editor_064_the_tile_of_a_model_shows_its_picture() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    let model = write_triangle(&content, "triangle");
    let gpu = gpu();
    let mut harness = shell(&dir, &content);
    assert!(!has_picture(&harness, "triangle.gltf"), "not at once");
    harness.get_by_label("triangle.gltf");

    wait_for_picture(&mut harness, Some(&gpu), "triangle.gltf");

    let rows = red_pixels_per_row(&content, &model);
    let red: Vec<usize> = rows.iter().copied().filter(|&count| count > 0).collect();
    assert!(
        red.len() > 20,
        "the red triangle is in the picture: {rows:?}"
    );
    // The triangle stands on its base: the model is seen upright, with Y up. From the
    // front right its widest row is in the lower half.
    let widest = (0..red.len()).max_by_key(|&row| red[row]).expect("rows");
    assert!(2 * widest > red.len(), "the base is below the tip: {red:?}");
}

#[test]
fn req_editor_064_the_picture_is_kept_for_the_next_start() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    write_triangle(&content, "triangle");
    let gpu = gpu();
    let mut first = shell(&dir, &content);
    wait_for_picture(&mut first, Some(&gpu), "triangle.gltf");
    drop(first);

    // No GPU is lent to the second shell: the picture comes from the cache folder.
    let mut second = shell(&dir, &content);
    wait_for_picture(&mut second, None, "triangle.gltf");
}

#[test]
fn req_editor_064_without_a_gpu_and_a_kept_picture_the_tile_shows_the_square() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    write_triangle(&content, "triangle");
    let mut harness = shell(&dir, &content);

    watch_for_no_picture(&mut harness, None, "triangle.gltf");

    harness.get_by_label("triangle.gltf");
    let cached = std::fs::read_dir(model_pictures(&content)).map_or(0, Iterator::count);
    assert_eq!(cached, 0, "nothing was drawn");
}

#[test]
fn req_editor_064_a_file_that_cannot_be_read_keeps_the_square() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    std::fs::write(content.join("broken.glb"), b"not a model").expect("file");
    write_triangle(&content, "triangle");
    let gpu = gpu();
    let mut harness = shell(&dir, &content);

    // The broken file does not stop the picture of the next one.
    wait_for_picture(&mut harness, Some(&gpu), "triangle.gltf");
    watch_for_no_picture(&mut harness, Some(&gpu), "broken.glb");
    harness.get_by_label("broken.glb");
}

fn cached_count(content: &Path) -> usize {
    std::fs::read_dir(model_pictures(content)).map_or(0, Iterator::count)
}

#[test]
fn req_editor_064_models_are_read_one_at_a_time() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    write_triangle(&content, "a");
    std::fs::write(content.join("b.gltf"), b"not a model yet").expect("file");
    let gpu = gpu();
    let mut harness = shell(&dir, &content);
    // The GPU is lent, and the tiles ask for both models, a first.
    frame(&mut harness, Some(&gpu));

    // While a waits to be drawn, b is not read: a model that b becomes now is what is read.
    std::thread::sleep(WATCH);
    write_triangle(&content, "b");

    wait_for_picture(&mut harness, Some(&gpu), "a.gltf");
    wait_for_picture(&mut harness, Some(&gpu), "b.gltf");
}

#[test]
fn req_editor_064_at_most_one_picture_is_drawn_in_a_frame() {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    for name in ["a", "b", "c"] {
        write_triangle(&content, name);
    }
    let gpu = gpu();
    let mut harness = shell(&dir, &content);
    frame(&mut harness, Some(&gpu));

    // Each time the next model has been read before the GPU is lent; every picture drawn is
    // written to the cache folder.
    for drawn in 1..=3 {
        std::thread::sleep(WATCH);
        harness
            .state_mut()
            .render_model_thumbnails(&gpu.device, &gpu.queue);
        assert_eq!(cached_count(&content), drawn);
    }
    for name in ["a", "b", "c"] {
        wait_for_picture(&mut harness, Some(&gpu), &format!("{name}.gltf"));
    }
}

fn chair_with_missing_image(content: &Path) -> PathBuf {
    let model = write_triangle(content, "chair");
    let mut scene: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&model).expect("model")).expect("json");
    scene["images"] = serde_json::json!([{"uri":"chair_albedo.png"}]);
    scene["textures"] = serde_json::json!([{"source":0}]);
    scene["materials"][0]["name"] = serde_json::json!("Seat");
    scene["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] =
        serde_json::json!({"index":0});
    std::fs::write(&model, scene.to_string()).expect("fixture");
    model
}

#[test]
fn req_editor_292_missing_external_picture_keeps_the_mesh_and_repair_changes_revision() {
    let dir = TempDir::new().expect("folder");
    let path = chair_with_missing_image(dir.path());
    let read = || vibe_assets::GltfLoader::inspect_file(&path).expect("readable mesh");
    let missing = read();
    assert_eq!(missing.triangles, Some(1));
    assert_eq!(missing.scene.materials[0].name.as_deref(), Some("Seat"));
    let picture = dir.path().join("chair_albedo.png");
    image::RgbaImage::new(1, 1).save(&picture).expect("repair");
    assert_ne!(missing.revision, read().revision);
    std::fs::remove_file(picture).expect("remove again");
    assert_eq!(missing.revision, read().revision);
}

#[test]
fn req_editor_292_inspecting_an_unstamped_cached_chair_keeps_the_picture_without_a_gpu() {
    crate::support::gpu_driver::keep_driver_loaded();
    let dir = TempDir::new().expect("project");
    let content = project(&dir);
    let path = chair_with_missing_image(&content);
    let Ok(context) = pollster::block_on(vibe_renderer::RenderContext::new_headless(160, 160))
    else {
        return;
    };
    let gpu = Gpu {
        device: context.device,
        queue: context.queue,
    };
    let mut first = shell(&dir, &content);
    wait_for_picture(&mut first, Some(&gpu), "chair.gltf");
    drop(first);
    // Simulate an existing project whose studio pictures predate dependency stamps.
    let stamp = std::fs::read_dir(cache_dir(&content))
        .expect("cache")
        .flatten()
        .map(|entry| entry.path())
        .find(|p| p.extension().is_some_and(|ext| ext == "model-version"))
        .expect("stamp");
    std::fs::remove_file(&stamp).expect("legacy cache");
    let mut second = shell(&dir, &content);
    second.state_mut().session.select_asset(path);
    let start = Instant::now();
    while second.query_by_label("Preview of chair.gltf").is_none() {
        assert!(start.elapsed() < TIMEOUT, "no cached preview");
        frame(&mut second, None);
        std::thread::sleep(Duration::from_millis(10));
    }
    second.get_by_label("1 triangle");
    second.get_by_label("Material 0: Seat");
    assert!(has_picture(&second, "chair.gltf"));
    assert!(stamp.exists(), "first inspection records dependencies");
    image::RgbaImage::new(1, 1)
        .save(content.join("chair_albedo.png"))
        .expect("repair");
    second.get_by_label("Refresh").click();
    second.run();
    while second.query_by_label_contains("No GPU").is_none() {
        assert!(start.elapsed() < TIMEOUT, "recheck after repair");
        frame(&mut second, None);
    }
    assert!(!has_picture(&second, "chair.gltf"));
    assert!(second.query_by_label("Preview of chair.gltf").is_none());
}
