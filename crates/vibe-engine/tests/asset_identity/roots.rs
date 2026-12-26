//! Where a game has the identities from: its asset root, another one, a pack (REQ-ASSET-014).

use std::io::{Cursor, ErrorKind};
use std::time::{Duration, Instant};

use vibe_engine::assets::{build_asset_pack, AssetIdentities};

use super::*;

/// A pack from before the packs had a table of identities, with the picture [`WOOD`].
fn old_pack() -> (Vec<u8>, Vec<u8>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let (root, files) = (AssetRoot::default(), Files::good());
    // The files have no `.vmeta`, and then the build writes no table, as it did before.
    build_asset_pack(&root, &files.reader(), &[WOOD], &mut pack, &mut index).expect("built");
    (pack.into_inner(), index)
}

#[test]
fn req_asset_014_a_pack_without_a_table_works_by_path_and_not_by_identity() {
    let (pack, index) = old_pack();
    let root = AssetRoot::default();
    let reader = AssetReader::of_pack_bytes(pack.clone(), &index, &root).expect("a pack");
    let table = reader.read("asset:/identities").expect_err("no table");
    assert_eq!(table.kind(), ErrorKind::NotFound);
    // It is no damage, which the game would write to the log as an error.
    let table = AssetIdentities::of_pack(&root, &reader);
    assert_eq!(table.expect("no error"), AssetIdentities::default());

    let mut app = Game::new().asset_pack_bytes(pack, index).into_app();
    let unknown = AssetGuid::new();
    let name = identity(unknown, WOOD);
    for name in [WOOD, &name] {
        app.world_mut().spawn(textured(name, None));
    }
    settle(&mut app);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    let reason = reason_of(&app, &name);
    let parts = ["no asset has the GUID", &unknown.to_string()];
    assert!(parts.iter().all(|part| reason.contains(part)), "{reason}");
}

/// Both folders have an asset at the same path, with another identity.
#[test]
fn req_asset_014_a_root_that_is_replaced_while_a_game_plays_finds_its_own_identities() {
    let (first, second) = (Folder::new("first"), Folder::new("second"));
    let here = write(first.path(), "stone.png", &png());
    let there = write(second.path(), "wall.png", &png());
    let mut app = game(first.path());
    app.world_mut().spawn(textured(&here, None));
    settle(&mut app);
    assert_eq!(image_state(&app, &here), LoadState::Loaded);

    app.insert_resource(AssetRoot::new(second.path()));
    app.update();
    let here = write(first.path(), "late.png", &png());
    for name in [&there, &here] {
        app.world_mut().spawn(textured(name, None));
    }
    settle(&mut app);

    assert_eq!(image_state(&app, &there), LoadState::Loaded);
    let reason = reason_of(&app, &here);
    assert!(reason.contains("no asset has the GUID"), "{reason}");
}

/// Whether the identities of the game are read within `time`, though no name asks for one.
fn are_read_ahead(app: &mut App, time: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < time {
        app.update();
        let root = format!("{:?}", app.world().resource::<AssetRoot>());
        if !root.contains("SharedIdentities(None)") {
            assert!(root.contains("SharedIdentities(Some("), "{root}");
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    false
}

/// The working directory can be the root of the disk, so nothing is read there on its own.
#[test]
fn req_asset_014_only_a_game_with_an_asset_root_reads_identities_ahead() {
    let (folder, _) = content("ahead");
    let mut with_root = game(folder.path());
    assert!(are_read_ahead(&mut with_root, Duration::from_secs(20)));
    let mut without = Game::new().into_app();
    assert!(!are_read_ahead(&mut without, Duration::from_millis(300)));
}
