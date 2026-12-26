//! The pack that a game reads its assets from (REQ-ASSET-013).

use std::io;
use std::path::PathBuf;

use vibe_assets::{AssetIdentities, AssetReader, AssetRoot};
use vibe_core::App;

/// Where the pack of a game is.
pub(crate) enum AssetPack {
    /// The pack file and its index file.
    Files(PathBuf, PathBuf),
    /// The bytes of the pack and of its index.
    Bytes(Vec<u8>, Vec<u8>),
}

/// Makes the assets of the app come from the pack: the [`AssetReader`] of its world reads
/// from the pack, against the [`AssetRoot`] that the world has by now, and the root finds the
/// assets of the pack by their identities.
///
/// A pack that cannot be opened is written to the log once. Every asset then fails with
/// that reason, and no file is read in place of the pack.
pub(crate) fn read_from(app: &mut App, pack: AssetPack) {
    let root = app.world().get_resource::<AssetRoot>().cloned();
    let root = root.unwrap_or_default();
    let (opened, label) = match pack {
        AssetPack::Files(pack, index) => {
            let label = pack.display().to_string();
            (AssetReader::of_pack_files(&pack, index, &root), label)
        }
        AssetPack::Bytes(pack, index) => {
            let label = "a pack in memory".to_owned();
            (AssetReader::of_pack_bytes(pack, &index, &root), label)
        }
    };
    let reader = opened.unwrap_or_else(|error| {
        let reason = format!("the asset pack '{label}' cannot be read: {error}");
        log::error!("No asset of the game can be loaded: {reason}");
        AssetReader::new(move |_| Err(io::Error::other(reason.clone())))
    });
    let identities = AssetIdentities::of_pack(&root, &reader).unwrap_or_else(|error| {
        log::error!("No asset of the game is found by its identity: {error}");
        AssetIdentities::default()
    });
    app.insert_resource(root.with_identities(identities));
    app.insert_resource(reader);
}
