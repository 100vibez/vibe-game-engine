//! The table of the identities (REQ-ASSET-014).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use super::*;
use crate::{vmeta_path_for, AssetId, AssetNames, AssetTypeId, VMeta};

const KING: u8 = 1;
const QUEEN: u8 = 2;

fn guid(number: u8) -> AssetGuid {
    AssetGuid::from_bytes([number; 16])
}

/// A name with the identity `number`.
fn name(number: u8) -> IdentityName {
    IdentityName::new(guid(number)).with_hint("models/old.glb")
}

/// Writes the `.vmeta` of an asset, without the asset.
fn write_metadata(root: &Path, asset: &str, number: u8) {
    let file = root.join(asset);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    let metadata = VMeta::new(guid(number), AssetTypeId::Mesh);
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

/// A folder that is also reached through a link has one name, the first in order, on every
/// computer.
#[cfg(unix)]
#[test]
fn req_asset_014_the_folders_are_read_in_the_order_of_their_names() {
    let folder = tempfile::tempdir().expect("a folder");
    let elsewhere = tempfile::tempdir().expect("a folder");
    write_metadata(elsewhere.path(), "king.glb", KING);
    for name in ["c", "a", "d", "b"] {
        let at = folder.path().join(name);
        std::os::unix::fs::symlink(elsewhere.path(), at).expect("linked");
    }
    let table = AssetIdentities::scan(folder.path()).expect("the folder is read");
    assert_eq!(path_of(&table, KING), "a/king.glb");
}

/// A GUID can be written in more than one way. All give one name.
#[test]
fn req_asset_014_each_way_to_write_a_guid_is_one_name() {
    let guid = "550e8400-e29b-41d4-a716-446655440000";
    let ways = [guid.to_uppercase(), guid.replace('-', "")];
    for way in ways {
        let name = AssetPath::new(format!("asset://guid/{way}"));
        assert_eq!(name.as_str(), format!("asset://guid/{guid}"), "{way}");
    }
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

#[test]
fn req_asset_014_a_hint_holds_every_name_that_a_file_can_have() {
    let written = [
        ("models/king.glb", "models/king.glb"),
        ("a#b.png", "a%23b.png"),
        ("what?.png", "what%3F.png"),
        ("100%25&more.png", "100%2525%26more.png"),
        ("the white king.glb", "the%20white%20king.glb"),
        ("Bäume/älter/王.png", "Bäume/älter/王.png"),
        (" ends with a tab\t", "%20ends%20with%20a%20tab%09"),
        ("", ""),
    ];
    for (path, form) in written {
        let guid = guid(KING);
        let text = IdentityName::new(guid).with_hint(path).to_string();
        assert_eq!(text, format!("asset://guid/{guid}?path={form}"));
        let parsed = IdentityName::parse(&text).expect("an identity");
        assert_eq!(parsed.expect("a GUID").hint.as_deref(), Some(path));
    }
}

#[test]
fn req_asset_014_an_asset_whose_file_name_has_signs_is_found() {
    let folder = tempfile::tempdir().expect("a folder");
    // Windows has no file with a question mark in its name.
    let sign = if cfg!(windows) { "" } else { "?" };
    let file = format!("Bäume #1/the {sign}王 & 100%.glb");
    write_metadata(folder.path(), &file, KING);
    let root = AssetRoot::new(folder.path());
    let path = root.path_of(&name(KING).to_string());
    assert_eq!(path.expect("one asset has it").as_str(), file);
}

// A part of an asset is not built. The place for it is kept: it is not read as something else.
#[test]
fn req_asset_014_a_name_with_a_part_is_an_error() {
    let guid = guid(KING);
    for more in [
        "#node=Crown",
        "?path=king.glb#node=Crown",
        "?part=1",
        "?path=a&b=1",
    ] {
        let parsed = IdentityName::parse(&format!("asset://guid/{guid}{more}"));
        let error = parsed.expect("an identity").expect_err("a part");
        assert!(matches!(&error, IdentityError::NotKnown(..)), "{error}");
    }
}

#[test]
fn req_asset_014_an_old_hint_does_not_count_and_is_told_once_for_each_asset() {
    let folder = tempfile::tempdir().expect("a folder");
    write_metadata(folder.path(), "king.glb", KING);
    write_metadata(folder.path(), "queen.glb", QUEEN);
    // Another asset has the old path now.
    write_metadata(folder.path(), "models/old.glb", 3);
    let root = AssetRoot::new(folder.path());
    for _ in 0..3 {
        for (number, path) in [
            (KING, "king.glb"),
            (QUEEN, "queen.glb"),
            (3, "models/old.glb"),
        ] {
            let found = root.path_of(&name(number).to_string());
            assert_eq!(found.expect("one asset has it").as_str(), path);
        }
    }
    assert_eq!(root.identities().warnings(), 2);
}

#[test]
fn req_asset_014_a_name_waits_for_the_table_that_a_thread_reads() {
    let folder = tempfile::tempdir().expect("a folder");
    write_metadata(folder.path(), "king.glb", KING);
    let root = AssetRoot::new(folder.path());
    root.read_identities();
    let path = root.path_of(&name(KING).to_string());
    assert_eq!(path.expect("one asset has it").as_str(), "king.glb");
}

#[test]
fn req_asset_014_a_folder_that_is_a_cache_is_left_out() {
    let folder = tempfile::tempdir().expect("a folder");
    write_metadata(folder.path(), "king.glb", KING);
    write_metadata(folder.path(), "target/king.glb", KING);
    let tag = folder.path().join("target/CACHEDIR.TAG");
    std::fs::write(tag, "Signature: 8a477f597d28d172789f06886806bc55").expect("written");
    let root = AssetRoot::new(folder.path());
    let path = root.path_of(&name(KING).to_string());
    assert_eq!(path.expect("one asset has it").as_str(), "king.glb");
}

/// The table of a root with these files, each with its identity.
fn table(files: &[(u8, &str)]) -> AssetIdentities {
    let mut table = AssetIdentities::default();
    for (number, path) in files {
        table.add(guid(*number), path);
    }
    table
}

#[test]
fn req_asset_014_handles_follow_their_assets_when_the_identities_are_renewed() {
    let root = AssetRoot::new("").with_identities(table(&[(KING, "king.glb")]));
    let copy = root.clone();
    let mut names = AssetNames::default();
    names.use_identities_of(&root);
    let king = names.handle::<()>(&name(KING).to_string());
    let queen = names.handle::<()>(&name(QUEEN).to_string());
    let rook = names.handle::<()>("rook.glb");
    assert!(names.problem_of(queen.id()).is_some());

    // The king moved, and the queen has the place that the king had.
    copy.renew_identities(table(&[(KING, "white/king.glb"), (QUEEN, "king.glb")]));
    let set = |ids: Vec<AssetId>| ids.into_iter().collect::<HashSet<_>>();
    let moved = names.follow_identities();
    assert_eq!(set(moved), set(vec![king.id(), queen.id()]));
    let path = |names: &AssetNames, id| names.name_of(id).map(|path| path.as_str().to_owned());
    assert_eq!(path(&names, king.id()).as_deref(), Some("white/king.glb"));
    assert_eq!(path(&names, queen.id()).as_deref(), Some("king.glb"));
    assert!(names.problem_of(queen.id()).is_none());
    assert_eq!(names.handle::<()>("king.glb"), queen);
    assert_eq!(names.handle::<()>(&name(KING).to_string()), king);
    assert_eq!(names.follow_identities(), [], "nothing moved since");

    // The queen comes to a path that has a handle; both are of that file from now on.
    root.renew_identities(table(&[(QUEEN, "rook.glb")]));
    assert_eq!(names.follow_identities(), [queen.id()]);
    assert_eq!(names.handle::<()>(&name(QUEEN).to_string()), rook);
    let all = names.all_of("rook.glb");
    assert_eq!(set(all), set(vec![queen.id(), rook.id()]));
    // Nothing has the identity of the king any more. Its handle stays.
    assert_eq!(path(&names, king.id()).as_deref(), Some("white/king.glb"));
}

#[test]
fn req_asset_014_a_root_reads_its_files_again_only_when_it_is_told_to() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = AssetRoot::new(folder.path());
    let king = name(KING).to_string();
    assert!(root.path_of(&king).is_err());
    write_metadata(folder.path(), "king.glb", KING);
    assert!(root.path_of(&king).is_err(), "a frame reads no .vmeta");
    let found = root.scan_identities().expect("the folder is read");
    assert!(root.path_of(&king).is_err(), "a scan changes nothing");
    root.renew_identities(found.expect("it has files"));
    assert_eq!(root.path_of(&king).expect("the asset").as_str(), "king.glb");
    let of_pack = root.with_identities(AssetIdentities::default());
    assert_eq!(of_pack.scan_identities().expect("no folder"), None);
}
