//! The table of the identities (REQ-ASSET-014).

use std::fs;
use std::path::Path;

use super::*;
use crate::{vmeta_path_for, AssetNames, AssetTypeId, VMeta};

const KING: u8 = 1;
const QUEEN: u8 = 2;

fn guid(number: u8) -> AssetGuid {
    AssetGuid::from_bytes([number; 16])
}

/// A name with the identity `number`.
fn name(number: u8) -> IdentityName {
    let hint = Some("models/old.glb".to_owned());
    let guid = guid(number);
    IdentityName { guid, hint }
}

/// Writes the `.vmeta` of an asset, without the asset.
fn write_metadata(root: &Path, asset: &str, number: u8) {
    let file = root.join(asset);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    let metadata = VMeta::new(guid(number), "somewhere/else.glb", AssetTypeId::Mesh);
    metadata.save(vmeta_path_for(&file)).expect("written");
}

fn path_of(table: &AssetIdentities, number: u8) -> String {
    let path = table.path_of(&name(number)).expect("one asset has it");
    path.as_str().to_owned()
}

#[test]
fn req_asset_014_an_identity_finds_the_asset_after_it_was_moved_and_renamed() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path();
    write_metadata(root, "models/king.glb", KING);
    write_metadata(root, "models/queen.glb", QUEEN);
    let before = AssetIdentities::scan(root).expect("the folder is read");
    assert_eq!(path_of(&before, KING), "models/king.glb");

    fs::create_dir_all(root.join("pieces/white")).expect("made");
    let (from, to) = ("models/king.glb.vmeta", "pieces/white/the king.glb.vmeta");
    fs::rename(root.join(from), root.join(to)).expect("moved");

    let after = AssetIdentities::scan(root).expect("the folder is read");
    assert_eq!(path_of(&after, KING), "pieces/white/the king.glb");
    assert_eq!(path_of(&after, QUEEN), "models/queen.glb");
    assert_eq!(after.len(), 2);
}

#[test]
fn req_asset_014_an_unknown_identity_names_the_guid_and_its_hint() {
    let error = AssetIdentities::default().path_of(&name(KING));
    let error = error.expect_err("nothing has it").to_string();
    assert!(error.contains(&guid(KING).to_string()), "{error}");
    assert!(error.contains("models/old.glb"), "{error}");
}

#[test]
fn req_asset_014_an_identity_of_two_files_names_both() {
    let folder = tempfile::tempdir().expect("a folder");
    write_metadata(folder.path(), "b/copy.glb", KING);
    write_metadata(folder.path(), "a/king.glb", KING);
    write_metadata(folder.path(), "queen.glb", QUEEN);
    let table = AssetIdentities::scan(folder.path()).expect("the folder is read");

    let error = table.path_of(&name(KING)).expect_err("two have it");
    let both = vec!["a/king.glb".to_owned(), "b/copy.glb".to_owned()];
    let names = both.clone();
    let guid = guid(KING);
    assert_eq!(error, IdentityError::Several { guid, names });
    assert!(error.to_string().contains("a/king.glb, b/copy.glb"));
    let shared: Vec<_> = table.shared().collect();
    assert_eq!(shared, [(guid, both.as_slice())]);
    assert_eq!(path_of(&table, QUEEN), "queen.glb");
}

#[test]
fn req_asset_014_a_damaged_file_and_a_hidden_folder_do_not_stop_the_scan() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path();
    write_metadata(root, "king.glb", KING);
    write_metadata(root, ".vibe/cache/king.glb", KING);
    fs::write(root.join("queen.glb.vmeta"), "{ no json").expect("written");
    let table = AssetIdentities::scan(root).expect("the folder is read");
    assert_eq!((table.len(), path_of(&table, KING)), (1, "king.glb".into()));
}

#[cfg(unix)]
#[test]
fn req_asset_014_a_link_to_a_folder_is_followed_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let shared = tempfile::tempdir().expect("a folder");
    write_metadata(shared.path(), "king.glb", KING);
    let link = |to: &Path, at: &str| std::os::unix::fs::symlink(to, folder.path().join(at));
    link(shared.path(), "fetched").expect("linked");
    // A circle does not run for ever.
    link(folder.path(), "circle").expect("linked");
    let table = AssetIdentities::scan(folder.path()).expect("the folder is read");
    assert_eq!(path_of(&table, KING), "fetched/king.glb");
}

#[test]
fn req_asset_014_the_table_of_a_pack_gives_back_the_same_names() {
    let mut table = AssetIdentities::default();
    table.add(guid(QUEEN), "models/the white queen.glb");
    table.add(guid(KING), "models/king.glb");
    let bytes = table.to_table();
    assert_eq!(AssetIdentities::from_table(&bytes).expect("read"), table);

    assert!(AssetIdentities::from_table(b"no guid here").is_err());
}

#[test]
fn req_asset_014_a_name_is_an_identity_only_with_its_beginning() {
    for path in [
        "models/king.glb",
        "",
        "asset://path/models/king.glb",
        "guid/1",
    ] {
        assert_eq!(IdentityName::parse(path), None, "{path}");
    }
    let text = format!("asset://guid/{}", guid(KING));
    let parsed = IdentityName::parse(&text)
        .expect("an identity")
        .expect("a GUID");
    assert_eq!((parsed.guid, &parsed.hint), (guid(KING), &None));
    assert_eq!(parsed.to_string(), text);
    let hint = "a#b.png";
    let parsed = IdentityName::parse(&format!("{text}#{hint}"));
    let parsed = parsed.expect("an identity").expect("a GUID");
    assert_eq!(parsed.hint.as_deref(), Some(hint));
    let wrong = IdentityName::parse("asset://guid/king").expect("an identity");
    assert!(
        matches!(wrong, Err(IdentityError::NotAGuid(_))),
        "{wrong:?}"
    );
}

#[test]
fn req_asset_014_a_path_and_an_identity_of_one_file_have_one_handle() {
    let folder = tempfile::tempdir().expect("a folder");
    write_metadata(folder.path(), "models/king.glb", KING);
    let root = AssetRoot::new(folder.path());
    let mut names = AssetNames::default();
    names.use_identities_of(&root);
    let by_identity = names.handle::<()>(&name(KING).to_string());
    assert_eq!(by_identity, names.handle::<()>("./models/king.glb"));
    assert_eq!(names.find(&name(KING).to_string()), Some(by_identity));
    let path = names.name_of(by_identity.id()).expect("it has a name");
    assert_eq!(path.as_str(), "models/king.glb");
    assert_eq!(names.problem_of(by_identity.id()), None);
    let file = root.file_of(&name(KING).to_string());
    assert_eq!(file, root.file_of("models/king.glb"));

    let unknown = names.handle::<()>(&name(QUEEN).to_string());
    let without_hint = name(QUEEN).without_hint().to_string();
    assert_eq!(unknown, names.handle::<()>(&without_hint));
    let problem = names.problem_of(unknown.id()).expect("nothing has it");
    assert!(matches!(problem, IdentityError::Unknown { .. }));
}

#[test]
fn req_asset_014_paths_read_no_metadata() {
    let root = AssetRoot::new("/no/such/folder");
    assert_eq!(root.path_of("a/../b.png"), Ok(AssetPath::new("b.png")));
    assert!(format!("{root:?}").contains("None"), "{root:?}");
}
