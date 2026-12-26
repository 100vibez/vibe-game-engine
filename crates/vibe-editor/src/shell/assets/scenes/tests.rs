use std::fs;
use std::time::{Duration, Instant};

use image::RgbaImage;
use tempfile::TempDir;
use vibe_assets::AssetRoot;
use vibe_renderer::{Camera, Sprite};
use vibe_scene::{EntityData, SceneDocument};

use super::{saved, Scenes, SIDE};

fn with_camera() -> SceneDocument {
    let mut scene = SceneDocument::new("Studio");
    let id = scene.create_entity("Camera");
    scene
        .set_component(id, "Camera", &Camera::default())
        .expect("camera");
    scene
}

fn drain(loader: &mut Scenes, ctx: &egui::Context) {
    let start = Instant::now();
    while loader.pending() > 0 {
        assert!(start.elapsed() < Duration::from_secs(10), "read stalled");
        loader.begin_frame(ctx);
        std::thread::yield_now();
    }
}

#[test]
fn req_editor_293_nested_camera_and_picture_determine_the_cached_view() {
    let dir = TempDir::new().expect("project");
    let root = dir.path();
    let path = root.join("stage.vscene");
    let mut scene = SceneDocument::new("Stage");
    scene.add_entity(EntityData::new("Room").with_instance("room.vscene"));
    scene.save(&path).expect("stage");
    let mut room = with_camera();
    let sprite = room.create_entity("Poster");
    room.set_component(sprite, "Sprite", &Sprite::new("poster.png"))
        .expect("sprite");
    let nested = root.join("room.vscene");
    room.save(&nested).expect("room");
    let poster = root.join("poster.png");
    let cache = root.join("cache");
    let folder = vibe_assets::AssetRoot::new(root);
    let load = || saved::lookup(&folder, &path, &cache);
    assert!(load().err().expect("missing asset").contains("poster.png"));
    let mut pixels = RgbaImage::new(SIDE, SIDE);
    pixels.save(&poster).expect("repair");
    let saved::Lookup::Miss(saved) = load().expect("valid room") else {
        panic!("no cached image yet")
    };
    saved.store(&folder, &pixels).expect("cache");
    assert!(matches!(load(), Ok(saved::Lookup::Hit(_))));
    room.entities[0].transform.position.x = 2.0;
    room.save(&nested).expect("move camera");
    assert!(matches!(load(), Ok(saved::Lookup::Miss(_))));
    room.entities[0].transform.position.x = 0.0;
    room.save(&nested).expect("restore camera");
    assert!(matches!(load(), Ok(saved::Lookup::Hit(_))));
    pixels.as_mut().fill(255);
    pixels.save(&poster).expect("change picture");
    assert!(matches!(load(), Ok(saved::Lookup::Miss(_))));
    assert!(saved.store(&folder, &pixels).is_err());
}

#[test]
fn req_editor_293_without_gpu_cached_images_survive_errors_in_other_files() {
    let dir = TempDir::new().expect("project");
    let root = dir.path();
    let cache = root.join("cache");
    let mut loader = Scenes::new(cache.clone(), AssetRoot::new(root));
    let ctx = egui::Context::default();
    let first = root.join("first.vscene");
    let broken = root.join("broken.vscene");
    let last = root.join("last.vscene");
    let missing = root.join("missing.vscene");
    fs::write(&broken, "invalid scene").expect("broken");
    with_camera().save(&missing).expect("uncached");
    for path in [&first, &last] {
        with_camera().save(path).expect("valid");
        let saved::Lookup::Miss(saved) = saved::lookup(&loader.root, path, &cache).expect("read")
        else {
            panic!("new scene")
        };
        saved
            .store(&loader.root, &RgbaImage::new(SIDE, SIDE))
            .expect("store");
    }
    for path in [&first, &broken, &missing, &last] {
        assert!(loader.picture(&ctx, path).is_none());
    }
    drain(&mut loader, &ctx);
    assert!(loader.picture(&ctx, &first).is_some());
    assert!(loader.picture(&ctx, &broken).is_none());
    assert!(loader.reason(&broken).is_some());
    assert!(loader.reason(&missing).expect("reason").contains("GPU"));
    assert!(loader.picture(&ctx, &last).is_some());
    assert_eq!(
        fs::read_to_string(&broken).expect("source"),
        "invalid scene"
    );
}

#[test]
fn req_editor_293_inactive_or_absent_cameras_have_no_fallback() {
    let dir = TempDir::new().expect("project");
    let root = dir.path();
    let path = root.join("studio.vscene");
    let mut scene = with_camera();
    let camera = Camera {
        is_active: false,
        ..Default::default()
    };
    scene
        .set_component(scene.entities[0].id, "Camera", &camera)
        .expect("inactive");
    for doc in [scene, SceneDocument::new("Empty")] {
        doc.save(&path).expect("save");
        let result = saved::lookup(&vibe_assets::AssetRoot::new(root), &path, root);
        assert!(result
            .err()
            .expect("no camera")
            .contains("no active camera"));
    }
}

#[test]
fn req_editor_293_replacing_loader_discards_a_late_result_for_the_same_path() {
    let dir = TempDir::new().expect("project");
    let root = dir.path();
    let cache = root.join("cache");
    let path = root.join("studio.vscene");
    let ctx = egui::Context::default();
    let (release, wait) = std::sync::mpsc::channel();
    let (done, finished) = std::sync::mpsc::channel();
    let mut loader = Scenes::new(cache.clone(), AssetRoot::new(root));
    let handle = std::thread::spawn(move || {
        wait.recv().expect("released");
        done.send(()).expect("signal");
        Ok(saved::Lookup::Hit(RgbaImage::new(SIDE, SIDE)))
    });
    loader.reading = Some(super::Job {
        path: path.clone(),
        handle,
    });
    assert!(loader.picture(&ctx, &path).is_none());
    SceneDocument::new("Empty").save(&path).expect("replace");
    loader = Scenes::new(cache, AssetRoot::new(root));
    assert!(loader.picture(&ctx, &path).is_none());
    release.send(()).expect("release");
    finished.recv().expect("old worker");
    drain(&mut loader, &ctx);
    assert!(loader.picture(&ctx, &path).is_none());
    assert!(loader
        .reason(&path)
        .expect("current")
        .contains("no active camera"));
}

/// Both lenses see a four-unit square at z = 0. Only a wide target can see
/// the blue marker at +3. The second camera looks at its own blue square.
fn studio(lens: Camera, alternate: bool) -> SceneDocument {
    use glam::Vec3;
    use vibe_renderer::Material;
    use vibe_scene::SceneBuilderExt;

    let mut scene = SceneDocument::new("Studio");
    let rig = scene.spawn("Rig").position(10.0, 0.0, 2.0).build();
    let main = Camera {
        is_active: !alternate,
        ..lens.clone()
    };
    let other = Camera {
        is_active: alternate,
        ..lens
    };
    scene
        .spawn("Main")
        .parent(rig)
        .component("Camera", &main)
        .build();
    scene
        .spawn("Other")
        .position(-10.0, 0.0, 2.0)
        .component("Camera", &other)
        .build();
    for (x, size, emissive) in [
        (10.0, 1.0, Vec3::X),
        (8.2, 0.2, Vec3::Y),
        (11.8, 0.2, Vec3::Y),
        (13.0, 0.2, Vec3::Z),
        (-10.0, 1.0, Vec3::Z),
    ] {
        let material = Material {
            base_color: Vec3::ZERO.extend(1.0),
            emissive,
            emissive_intensity: 1.0,
            ..Default::default()
        };
        scene
            .spawn("Marker")
            .position(x, 0.0, 0.0)
            .scale(size, size, 0.01)
            .mesh_cube()
            .material(material)
            .build();
    }
    scene
}

fn check_studio(image: &RgbaImage, alternate: bool) {
    // The background has all three channels above 100. Isolate saturated markers.
    let marker = |pixel: &image::Rgba<u8>, channel: usize| {
        let others = pixel.0[(channel + 1) % 3].max(pixel.0[(channel + 2) % 3]);
        pixel.0[channel].saturating_sub(others) > 100
    };
    let bright = |x, y, channel| marker(image.get_pixel(x, y), channel);
    if alternate {
        assert!(bright(80, 80, 2));
        return;
    }
    assert!(bright(80, 80, 0));
    assert!(bright(8, 80, 1) && bright(152, 80, 1));
    assert!(image.pixels().all(|pixel| !marker(pixel, 2)));
    let width = (0..SIDE).filter(|x| bright(*x, 80, 0)).count();
    let height = (0..SIDE).filter(|y| bright(80, *y, 0)).count();
    assert!(width.abs_diff(height) <= 1 && width.abs_diff(40) <= 1);
}

#[test]
fn req_editor_293_the_saved_view_matches_a_square_scene_camera_render() {
    use vibe_engine::render::HeadlessRenderer;
    use vibe_renderer::{RenderConfig, RenderContext};

    // The basic test job has no graphics driver.
    let Ok(context) = pollster::block_on(RenderContext::new_headless(SIDE, SIDE)) else {
        eprintln!("No GPU for the saved camera comparison");
        return;
    };
    let gpu = (
        context.instance,
        context.adapter,
        context.device,
        context.queue,
    );
    let dir = TempDir::new().expect("project");
    let root = vibe_assets::AssetRoot::new(dir.path());
    let path = dir.path().join("studio.vscene");
    for (lens, alternate) in [
        (Camera::orthographic(4.0, 0.1, 100.0), false),
        (Camera::perspective(90.0, 0.1, 100.0), false),
        (Camera::perspective(90.0, 0.1, 100.0), true),
    ] {
        let scene = studio(lens, alternate);
        scene.save(&path).expect("save");
        let saved::Lookup::Miss(saved) = saved::lookup(&root, &path, dir.path()).expect("read")
        else {
            panic!("new scene");
        };
        let image = super::draw::render(gpu.clone(), &root, &saved.scene).expect("thumbnail");
        check_studio(&image, alternate);
        let mut direct =
            HeadlessRenderer::new(scene, RenderConfig::default(), SIDE, SIDE).expect("renderer");
        let reference = direct.render(1).expect("direct camera");
        assert!(image
            .iter()
            .zip(reference.iter())
            .all(|(a, b)| a.abs_diff(*b) <= 1));
    }
}

/// The studio with a poster in front of its red square, when `picture` names one.
fn studio_with_poster(picture: Option<&str>) -> SceneDocument {
    let mut scene = studio(Camera::orthographic(4.0, 0.1, 100.0), false);
    let Some(picture) = picture else {
        return scene;
    };
    let poster = scene.create_entity("Poster");
    let entity = scene.get_entity_mut(poster).expect("made");
    entity.transform.position = glam::Vec3::new(10.0, 0.0, 1.0);
    scene
        .set_component(poster, "Sprite", &Sprite::new(picture))
        .expect("a sprite");
    scene
}

/// REQ-EDITOR-299, criterion 4: the picture of a scene is the same when it names its assets by
/// identity, also after they moved.
#[test]
fn req_editor_299_the_picture_of_a_scene_is_the_same_by_path_and_by_identity() {
    use vibe_assets::{vmeta_path_for, AssetTypeId, IdentityName, VMeta};
    use vibe_renderer::RenderContext;

    let Ok(context) = pollster::block_on(RenderContext::new_headless(SIDE, SIDE)) else {
        eprintln!("No GPU for the picture of a scene");
        return;
    };
    let gpu = (
        context.instance,
        context.adapter,
        context.device,
        context.queue,
    );
    let dir = TempDir::new().expect("project");
    let file = |name: &str| dir.path().join(name);
    let poster = RgbaImage::from_pixel(8, 8, image::Rgba([0, 255, 0, 255]));
    poster.save(file("poster.png")).expect("a picture");
    let metadata = VMeta::generate(AssetTypeId::Texture2D);
    let beside = vmeta_path_for(file("poster.png"));
    metadata.save(beside).expect("a .vmeta");
    let name = IdentityName::new(metadata.guid).with_hint("poster.png");
    let name = name.to_string();
    let draw = |picture: Option<&str>| {
        let path = file("studio.vscene");
        studio_with_poster(picture).save(&path).expect("saved");
        let root = AssetRoot::new(dir.path());
        let found = saved::lookup(&root, &path, &file("cache"));
        let saved::Lookup::Miss(saved) = found.expect("the assets are found") else {
            panic!("a new scene");
        };
        super::draw::render(gpu.clone(), &root, &saved.scene).expect("a picture")
    };

    let by_path = draw(Some("poster.png"));
    assert!(by_path != draw(None), "the poster is in the picture");
    assert!(draw(Some(&name)) == by_path);
    fs::rename(file("poster.png"), file("sign.png")).expect("moved");
    fs::rename(file("poster.png.vmeta"), file("sign.png.vmeta")).expect("moved");
    assert!(draw(Some(&name)) == by_path, "after a move");
}
