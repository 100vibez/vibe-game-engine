//! The reader of a pack of assets (REQ-ASSET-013, criteria 4, 7 and 8), without an engine.

use std::io::{self, Cursor};
use std::path::Path;

use vibe_assets::{build_asset_pack, AssetReader, AssetRoot};

/// A pack and its index with two assets, read from memory.
fn pack() -> (Vec<u8>, Vec<u8>) {
    let files = AssetReader::new(|file: &Path| match file.to_str() {
        Some("words/hello.txt") => Ok(b"hello".to_vec()),
        Some("words/long.txt") => Ok(vec![b'a'; 100_000]),
        _ => Err(io::ErrorKind::NotFound.into()),
    });
    let names = ["words/hello.txt", "words/long.txt"];
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&AssetRoot::default(), &files, &names, &mut pack, &mut index)
        .expect("the pack is built");
    (pack.into_inner(), index)
}

/// The reader is asked for the file of an asset against the root, in any spelling, and
/// finds the asset by its name under the root.
#[test]
fn req_asset_013_an_asset_is_found_by_its_file_under_the_root() {
    let (pack, index) = pack();
    let root = AssetRoot::new("/games/chess/assets");
    let reader = AssetReader::of_pack_bytes(pack, &index, &root).expect("the pack opens");

    let hello = reader.read(root.file_of("words/hello.txt"));
    assert_eq!(hello.expect("the asset"), b"hello");
    let long = reader.read("/games/chess/assets/words/../words//long.txt");
    assert_eq!(long.expect("the asset"), vec![b'a'; 100_000]);
}

/// Criterion 4: a name that the pack does not have is an error that names the asset and
/// the pack.
#[test]
fn req_asset_013_a_missing_name_is_an_error_that_names_the_asset() {
    let (pack, index) = pack();
    let reader = AssetReader::of_pack_bytes(pack, &index, &AssetRoot::default());
    let reader = reader.expect("the pack opens");

    let error = reader.read("words/other.txt").expect_err("not in the pack");

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    let text = error.to_string();
    assert!(
        text.contains("'words/other.txt'") && text.contains("a pack in memory"),
        "{text}"
    );
}

/// Criterion 8: each byte of the last asset that is changed gives an error, never other
/// data.
#[test]
fn req_asset_013_a_changed_byte_is_an_error_and_not_other_data() {
    let (pack, index) = pack();
    let mut errors = 0;
    for back in 1..=40 {
        let mut changed = pack.clone();
        let at = changed.len() - back;
        changed[at] ^= 0x01;
        let reader = AssetReader::of_pack_bytes(changed, &index, &AssetRoot::default());
        let reader = reader.expect("the header and the index are not changed");
        match reader.read("words/long.txt") {
            Ok(data) => assert_eq!(data, vec![b'a'; 100_000], "byte {back} from the end"),
            Err(error) => {
                assert_eq!(error.kind(), io::ErrorKind::InvalidData);
                errors += 1;
            }
        }
        assert_eq!(
            reader.read("words/hello.txt").expect("not changed"),
            b"hello"
        );
    }
    assert!(errors > 0);
}

/// A pack and an index of two builds are refused when the reader is made.
#[test]
fn req_asset_013_an_index_of_another_build_is_refused() {
    let (pack, _) = pack();
    let files = AssetReader::new(|file: &Path| match file.to_str() {
        Some("a.txt") => Ok(b"other".to_vec()),
        _ => Err(io::ErrorKind::NotFound.into()),
    });
    let (mut other_pack, mut other_index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(
        &AssetRoot::default(),
        &files,
        &["a.txt"],
        &mut other_pack,
        &mut other_index,
    )
    .expect("the other pack is built");

    let opened = AssetReader::of_pack_bytes(pack, &other_index, &AssetRoot::default());

    assert!(opened.is_err());
}

/// Criterion 7, and the threads of loading: several threads read from one pack in files.
#[test]
fn req_asset_013_threads_read_from_one_pack_in_files() {
    let (pack, index) = pack();
    let folder = tempfile::tempdir().expect("a folder");
    let (pack_file, index_file) = (folder.path().join("a.vpack"), folder.path().join("a.vidx"));
    std::fs::write(&pack_file, pack).expect("the pack is written");
    std::fs::write(&index_file, index).expect("the index is written");
    let reader = AssetReader::of_pack_files(&pack_file, &index_file, &AssetRoot::default());
    let reader = reader.expect("the pack opens");

    let threads: Vec<_> = (0..8)
        .map(|_| {
            let reader = reader.clone();
            std::thread::spawn(move || {
                for _ in 0..50 {
                    assert_eq!(reader.read("words/hello.txt").expect("read"), b"hello");
                    assert_eq!(reader.read("words/long.txt").expect("read").len(), 100_000);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("the thread ends");
    }
}
