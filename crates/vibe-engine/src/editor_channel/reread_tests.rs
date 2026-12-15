//! The game in the editor's Viewport reads a file again when the editor says that it changed
//! (REQ-CORE-026).

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use vibe_assets::{AssetNames, AssetRoot, Assets, EncodedImage};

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
