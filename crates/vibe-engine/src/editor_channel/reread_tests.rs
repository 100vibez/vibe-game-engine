//! The game in the editor's Viewport reads a file again when the editor says that it changed
//! (REQ-CORE-026).

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use vibe_assets::{
    vmeta_path_for, AssetGuid, AssetNames, AssetRoot, AssetTypeId, Assets, EncodedImage,
    IdentityName, VMeta,
};

use super::edit_tests::{playing, yard};
use super::tests::{connected, next};
use super::*;
use crate::asset_loading::{load, Named};

fn png(width: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    RgbaImage::from_pixel(width, 2, Rgba([0, 120, 0, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("a PNG in memory");
    bytes.into_inner()
}

#[test]
fn req_core_026_the_game_reads_a_changed_file_again_and_passes_over_others() {
    let (mut app, mut player) = playing(&yard());
    let folder = std::env::temp_dir().join(format!("vibe-changed-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("grass.png"), png(2)).expect("written");
    let world = app.world_mut();
    world.insert_resource(AssetRoot::new(&folder));
    let grass = world
        .resource_mut::<AssetNames>()
        .handle::<EncodedImage>("grass.png");
    load(world, &[Named::Image(grass.id())]);
    std::fs::write(folder.join("grass.png"), png(6)).expect("written");

    let changed = |path: &str| ToGame::AssetChanged {
        path: path.to_owned(),
    };
    player.apply(app.world_mut(), changed("Unused/stone.png"));
    player.apply(app.world_mut(), changed("grass.png"));
    let told = player.rereads().finish(app.world_mut());

    assert_eq!(
        told,
        ["Read the picture 'grass.png' again: its file changed"]
    );
    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.get(&grass).map(EncodedImage::width), Some(6));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn req_core_026_the_message_is_a_line_of_json_and_a_game_of_version_6_is_refused() {
    let message = ToGame::AssetChanged {
        path: "Content/Textures/wall.png".to_owned(),
    };
    let text = serde_json::to_string(&message).expect("written");
    assert_eq!(
        text,
        r#"{"AssetChanged":{"path":"Content/Textures/wall.png"}}"#
    );
    let (mut editor, game) = connected();
    editor.send(&message).expect("sent");
    assert_eq!(next(&game), message);

    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    const { assert!(CHANNEL_VERSION > 6) };
    let old = ToEditor::Hello { version: 6, key };
    let refused = listener.check_hello(&old).expect_err("refused");
    assert!(refused.contains("version 6"), "{refused}");
}

/// The files of a game that names a picture by its identity.
struct Moving {
    folder: std::path::PathBuf,
    guid: AssetGuid,
}

impl Moving {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("vibe-moved-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).expect("a folder");
        Self {
            folder,
            guid: AssetGuid::from_bytes([7; 16]),
        }
    }

    fn name(&self) -> String {
        IdentityName::new(self.guid).to_string()
    }

    fn write_metadata(&self, asset: &str) {
        let metadata = VMeta::new(self.guid, AssetTypeId::Texture2D);
        let beside = vmeta_path_for(self.folder.join(asset));
        metadata.save(beside).expect("written");
    }

    /// Moves a picture with its `.vmeta`.
    fn rename(&self, from: &str, to: &str) {
        for end in ["", ".vmeta"] {
            let file = |name: &str| self.folder.join(format!("{name}{end}"));
            std::fs::rename(file(from), file(to)).expect("moved");
        }
    }
}

impl Drop for Moving {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Criterion 5: an asset that failed since nothing had its identity comes back with its
/// `.vmeta`; one that moved keeps its handle, and a change of its file at the new place is read.
#[test]
fn req_core_026_the_game_finds_an_asset_by_its_identity_when_the_metadata_changes() {
    let files = Moving::new();
    std::fs::write(files.folder.join("grass.png"), png(2)).expect("written");
    let (mut app, mut player) = playing(&yard());
    let world = app.world_mut();
    world.insert_resource(AssetRoot::new(&files.folder));
    let mut names = crate::asset_identities::take_names(world);
    let grass = names.handle::<EncodedImage>(&files.name());
    world.insert_resource(names);
    load(world, &[Named::Image(grass.id())]);
    let state = |app: &vibe_core::App| {
        let images = app.world().resource::<Assets<EncodedImage>>();
        let width = images.get(&grass).map(EncodedImage::width);
        (images.load_state(&grass).is_failed(), width)
    };
    assert_eq!(state(&app), (true, None), "nothing has the identity");

    files.write_metadata("grass.png");
    player.apply(app.world_mut(), ToGame::IdentitiesChanged);
    player.rereads().finish(app.world_mut());
    assert_eq!(state(&app), (false, Some(2)), "it came back");

    files.rename("grass.png", "lawn.png");
    player.apply(app.world_mut(), ToGame::IdentitiesChanged);
    let told = player.rereads().finish(app.world_mut());
    assert_eq!(told, [""; 0], "a loaded asset is not read again for a move");
    std::fs::write(files.folder.join("lawn.png"), png(6)).expect("written");
    let path = "lawn.png".to_owned();
    player.apply(app.world_mut(), ToGame::AssetChanged { path });
    player.rereads().finish(app.world_mut());
    assert_eq!(state(&app), (false, Some(6)), "at its new place");
    let mut names = app.world_mut().resource_mut::<AssetNames>();
    assert_eq!(names.handle::<EncodedImage>(&files.name()), grass);
    assert_eq!(names.handle::<EncodedImage>("lawn.png"), grass);

    // Without a `.vmeta` a new name finds nothing, and what is loaded stays.
    std::fs::remove_file(files.folder.join("lawn.png.vmeta")).expect("removed");
    player.apply(app.world_mut(), ToGame::IdentitiesChanged);
    player.rereads().finish(app.world_mut());
    assert_eq!(state(&app), (false, Some(6)));
    let root = app.world().resource::<AssetRoot>();
    assert!(root.path_of(&files.name()).is_err());
}
