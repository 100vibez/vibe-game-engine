//! The parts of reading shaders from the sources that need no GPU (REQ-RND-074).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::live::{Folder, LOOK_INTERVAL};
use super::report::{diagnose, locate};
use super::shader_file;

/// An empty folder of its own for a test.
fn folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("vibe-shader-files-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("surface")).expect("a folder");
    folder
}

#[test]
fn req_rnd_074_without_the_variable_the_copies_in_the_program_are_used() {
    assert!(
        std::env::var_os(super::SHADER_SOURCES).is_none(),
        "not set for the tests"
    );
    let fog = shader_file!("fog.wgsl");
    assert!(
        matches!(fog, std::borrow::Cow::Borrowed(_)),
        "the copy in the program"
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/fog.wgsl");
    assert_eq!(fog, std::fs::read_to_string(path).expect("the file"));
}

#[test]
fn req_rnd_074_a_file_whose_text_changed_is_read_again() {
    let path = folder("changed");
    std::fs::write(path.join("surface/sky.wgsl"), "const A: f32 = 1.0;").expect("written");
    let files = Folder::new(path.clone());

    let (text, change) = files.file("surface/sky.wgsl");
    assert_eq!(text.as_deref(), Some("const A: f32 = 1.0;"));
    assert_eq!((change, files.changes()), (0, 0));
    assert!(files.look().is_empty(), "nothing changed");

    std::fs::write(path.join("surface/sky.wgsl"), "const A: f32 = 0.25;").expect("written");
    assert_eq!(files.look(), ["surface/sky.wgsl"]);
    let (text, change) = files.file("surface/sky.wgsl");
    assert_eq!(text.as_deref(), Some("const A: f32 = 0.25;"));
    assert_eq!((change, files.changes()), (1, 1));
    assert!(files.saved().is_some(), "when it was saved");

    // The same text again, saved later, is no change.
    std::thread::sleep(LOOK_INTERVAL / 10);
    std::fs::write(path.join("surface/sky.wgsl"), "const A: f32 = 0.25;").expect("written");
    assert!(files.look().is_empty(), "the same text");
    assert_eq!(files.changes(), 1);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn req_rnd_074_a_file_that_cannot_be_read_keeps_its_text() {
    let path = folder("gone");
    std::fs::write(path.join("sea.wgsl"), "const B: f32 = 1.0;").expect("written");
    let files = Folder::new(path.clone());
    assert!(files.file("sea.wgsl").0.is_some());

    // An editor that saves by replacing the file may leave it away for a moment.
    std::fs::remove_file(path.join("sea.wgsl")).expect("removed");
    assert!(files.look().is_empty(), "not a change");
    assert_eq!(
        files.file("sea.wgsl").0.as_deref(),
        Some("const B: f32 = 1.0;")
    );

    std::fs::write(path.join("sea.wgsl"), "const B: f32 = 2.0;").expect("written");
    assert_eq!(files.look(), ["sea.wgsl"]);

    // A file that is not there at first is the copy in the program.
    assert_eq!(files.file("missing.wgsl").0, None);
    let _ = std::fs::remove_dir_all(path);
}

/// Two files put one after the other, as the renderer puts shaders together.
fn two_files() -> (String, BTreeMap<&'static str, (u64, Arc<str>)>) {
    let first: Arc<str> = Arc::from("fn half(x: f32) -> f32 {\n    return x * 0.5;\n}\n");
    let second: Arc<str> =
        Arc::from("@fragment\nfn fs_main() -> @location(0) vec4<f32> {\n    let a = half(1.0) +;\n    return vec4(a);\n}\n");
    let source = [&*first, &*second].concat();
    let read = BTreeMap::from([
        ("common.wgsl", (0, first)),
        ("surface/main.wgsl", (3, second)),
    ]);
    (source, read)
}

#[test]
fn req_rnd_074_an_error_is_found_in_its_file_with_its_line() {
    let (source, read) = two_files();
    let diagnostic = diagnose(&source).expect("an error");
    assert!(
        diagnostic.message.contains("expected expression"),
        "{diagnostic:?}"
    );
    let offset = diagnostic.offset.expect("a place");
    let place = locate(&source, offset, &read).expect("in a file");
    assert_eq!(place.path, "surface/main.wgsl");
    assert_eq!((place.line, place.column), (3, 24), "at the semicolon");
    assert_eq!(place.code, "    let a = half(1.0) +;");
}

#[test]
fn req_rnd_074_an_error_of_the_meaning_is_found_too() {
    let source = "fn f() -> f32 {\n    return 1u;\n}\n";
    let diagnostic = diagnose(source).expect("an error");
    let offset = diagnostic.offset.expect("a place");
    let read = BTreeMap::from([("f.wgsl", (0, Arc::from(source)))]);
    let place = locate(source, offset, &read).expect("in the file");
    assert_eq!((place.path, place.line), ("f.wgsl", 2), "{diagnostic:?}");
    assert!(diagnose("fn f() -> f32 {\n    return 1.0;\n}\n").is_none());
}
