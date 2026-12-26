//! A file that changed is read again into the same handle, and one that cannot be read
//! keeps the asset as it was (REQ-ASSET-029).

use std::io::Cursor;
use std::path::PathBuf;

use image::{ImageFormat, Rgba, RgbaImage};
use vibe_assets::{AssetNames, AssetRoot, Assets, EncodedImage, Handle};
use vibe_core::ecs::World;

use super::*;
use crate::asset_loading::load;

const PICTURE: &str = "wall.png";

/// A world whose files are in a folder of its own, which it removes.
struct Files {
    world: World,
    folder: PathBuf,
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Files {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("vibe-reread-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let mut world = World::new();
        world.insert_resource(AssetRoot::new(&folder));
        world.insert_resource(AssetNames::default());
        Self { world, folder }
    }

    fn write(&self, bytes: &[u8]) {
        std::fs::write(self.folder.join(PICTURE), bytes).expect("written");
    }

    fn handle(&mut self) -> Handle<EncodedImage> {
        self.world.resource_mut::<AssetNames>().handle(PICTURE)
    }

    fn load(&mut self) {
        let id = self.handle().id();
        load(&mut self.world, &[Named::Image(id)]);
    }

    fn reread(&mut self) -> Vec<String> {
        let work = rereading(&self.world, PICTURE).expect("the game has the picture");
        put_reread(&mut self.world, reread(work))
    }

    /// The width of the picture in the store, if it is loaded.
    fn width(&mut self) -> Option<u32> {
        let handle = self.handle();
        let images = self.world.resource::<Assets<EncodedImage>>();
        images.get(&handle).map(EncodedImage::width)
    }

    fn reloads(&self) -> u64 {
        self.world
            .get_resource::<AssetReloads>()
            .map_or(0, AssetReloads::count)
    }
}

fn png(width: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    RgbaImage::from_pixel(width, 4, Rgba([90, 90, 90, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("a PNG in memory");
    bytes.into_inner()
}

#[test]
fn req_asset_029_a_changed_file_is_read_into_the_same_handle() {
    let mut files = Files::new();
    files.write(&png(4));
    files.load();
    let before = files.handle();
    files.write(&png(16));

    let told = files.reread();

    assert_eq!(files.handle(), before);
    assert_eq!(files.width(), Some(16));
    assert_eq!(
        told,
        ["Read the picture 'wall.png' again: its file changed"]
    );
    let reloads = files.world.resource::<AssetReloads>();
    assert_eq!(reloads.since(0), [before.id()], "for the renderer");
}

#[test]
fn req_asset_029_a_file_that_cannot_be_read_keeps_the_asset_and_warns() {
    let mut files = Files::new();
    files.write(&png(4));
    files.load();
    files.write(b"not a picture");

    let told = files.reread();

    assert_eq!(files.width(), Some(4), "the picture of before");
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("cannot be read"), "{}", told[0]);
    assert!(
        told[0].contains("keeps the picture as it was"),
        "{}",
        told[0]
    );
    assert_eq!(files.reloads(), 0, "the renderer keeps its copies");
}

#[test]
fn req_asset_029_a_picture_that_failed_is_loaded_when_its_file_is_mended() {
    let mut files = Files::new();
    files.write(b"not yet");
    files.load();
    assert_eq!(files.width(), None, "failed");
    files.write(&png(8));

    files.reread();

    assert_eq!(files.width(), Some(8));
}

#[test]
fn req_asset_029_a_file_that_the_game_has_no_asset_of_is_passed_over() {
    let mut files = Files::new();
    files.write(&png(4));
    assert!(rereading(&files.world, PICTURE).is_none(), "never named");
    let _ = files.handle();
    assert!(
        rereading(&files.world, PICTURE).is_none(),
        "named, never loaded"
    );
}

// REQ-AUDIO-011, criterion 7
#[test]
fn req_audio_011_a_vsound_file_that_changed_is_read_again() {
    const JUMP: &str = "jump.vsound";
    let mut files = Files::new();
    let write = |text: &str| std::fs::write(files.folder.join(JUMP), text).expect("written");
    write("pitch = 220.0\n");
    let handle: Handle<SoundDescription> = files.world.resource_mut::<AssetNames>().handle(JUMP);
    load(&mut files.world, &[Named::Computed(handle.id())]);
    write("pitch = 330.0\n");

    let work = rereading(&files.world, JUMP).expect("the game has the description");
    let told = put_reread(&mut files.world, reread(work));

    let descriptions = files.world.resource::<Assets<SoundDescription>>();
    let pitch = descriptions
        .get(&handle)
        .map(|description| description.pitch);
    assert_eq!(pitch, Some(330.0));
    assert_eq!(
        told,
        ["Read the sound description 'jump.vsound' again: its file changed"]
    );
}

/// Writes a model file with a floor of 4 x 4 m at a height, with its numbers in a file of
/// their own beside it.
fn write_floor(folder: &std::path::Path, height: f32) {
    let corners = [[-2.0, -2.0], [-2.0, 2.0], [2.0, 2.0], [2.0, -2.0]];
    let points = corners.iter().flat_map(|[x, z]| [*x, height, *z]);
    let mut bytes: Vec<u8> = points.flat_map(f32::to_le_bytes).collect();
    bytes.extend([0_u32, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(folder.join("floor.bin"), bytes).expect("written");
    let file = serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": 72, "uri": "floor.bin"}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 48},
            {"buffer": 0, "byteOffset": 48, "byteLength": 24},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
                "min": [-2.0, height, -2.0], "max": [2.0, height, 2.0]},
            {"bufferView": 1, "componentType": 5125, "count": 6, "type": "SCALAR"},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "nodes": [{"mesh": 0}],
        "scenes": [{"nodes": [0]}],
        "scene": 0,
    });
    std::fs::write(folder.join("floor.gltf"), file.to_string()).expect("written");
}

/// REQ-PHYS-027, criterion 7: the engine puts what it read again into the store as a game
/// does.
#[test]
fn req_phys_027_a_collider_follows_a_model_file_that_is_read_again() {
    use glam::Vec3;
    use vibe_core::Transform;
    use vibe_physics::{Collider, PhysicsWorld, RigidBodyType};

    let files = Files::new();
    write_floor(&files.folder, 0.0);
    let step = vibe_core::FixedTime::default().step();
    let mut app = crate::Game::new()
        .resource(AssetRoot::new(&files.folder))
        .resource(vibe_core::Clock::with_frames_of(step))
        .into_app();
    let mesh = vibe_renderer::Mesh::asset("floor.gltf");
    let floor = (Transform::default(), mesh, RigidBodyType::Static);
    app.world_mut().spawn((floor, Collider::model_trimesh()));
    let wait_for = |app: &mut vibe_core::App, height: f32, before: Option<f32>| {
        for _ in 0..5000 {
            app.update();
            let physics = app.world().resource::<PhysicsWorld>();
            let hit = physics.ray_cast(Vec3::new(0.3, 9.0, 0.2), Vec3::NEG_Y, 20.0, true);
            let found = hit.map(|hit| hit.point.y);
            if found == Some(height) {
                return;
            }
            assert_eq!(found, before);
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no floor at {height}");
    };
    wait_for(&mut app, 0.0, None);

    write_floor(&files.folder, 1.0);
    let work = rereading(app.world(), "floor.gltf").expect("the game has the model");
    assert_eq!(put_reread(app.world_mut(), reread(work)).len(), 1);
    wait_for(&mut app, 1.0, Some(0.0));
}
