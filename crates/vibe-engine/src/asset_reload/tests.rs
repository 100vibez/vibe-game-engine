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
