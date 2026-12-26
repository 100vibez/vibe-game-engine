//! The program of the editor names the assets of a project by identity, without a window
//! (REQ-EDITOR-299, criterion 6).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use vibe_assets::{vmeta_path_for, AssetRoot, VMeta};
use vibe_editor::project::ProjectState;

const ID: &str = "550e8400-e29b-41d4-a716-44665544000";

/// A scene in a form that no program writes: fields in an order of their own, `1.50`, tabs, and
/// a text that is the path of an asset in a field that is none.
fn scene(name: &str, picture: &str) -> String {
    format!(
        "{{ \"name\":\"{name}\",\t\"id\":\"{ID}0\",\n\"entities\":[ {{\"name\":\"a.png\", \"id\":\"{ID}1\",\n\
         \"components\":{{ \"Sprite\":{{\"picture\" : \"{picture}\"}}, \"Other\":{{\"picture\":\"{picture}\",\"x\":1.50}} }} }} ] }}\n\n"
    )
}

fn run(project: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vibe-editor"))
        .arg("--name-assets-by-identity")
        .arg(project)
        .output()
        .expect("the program runs")
}

/// Every file of the content with its bytes.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(folder).expect("the folder").flatten();
    let files = entries.filter(|entry| entry.path().is_file());
    let read = files.map(|file| {
        let name = file.file_name().to_string_lossy().into_owned();
        (name, fs::read(file.path()).expect("the file"))
    });
    read.collect()
}

#[test]
fn req_editor_299_the_program_converts_a_project_and_a_second_run_changes_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let project = ProjectState::create(folder.path(), "Shop").expect("a project");
    let content = project.paths.content_dirs[0].clone();
    let relative = content.strip_prefix(folder.path()).expect("inside");
    let picture = format!("{}/a.png", relative.display());
    fs::write(content.join("a.png"), "a picture").expect("the picture");
    let good = scene("Good", &picture);
    let missing = scene("Missing", "gone/b.png");
    fs::write(content.join("good.vscene"), &good).expect("a scene");
    fs::write(content.join("missing.vscene"), &missing).expect("a scene");
    fs::write(content.join("damaged.vscene"), "{ \"name\": ").expect("a scene");

    let first = run(folder.path());

    let said = String::from_utf8_lossy(&first.stdout).into_owned();
    assert_eq!(first.status.code(), Some(1), "{said}");
    assert!(said.contains("good.vscene: 1 names changed"), "{said}");
    assert!(said.contains("'gone/b.png' of 'a.png' stays: there is no such file"), "{said}");
    assert!(said.contains("damaged.vscene: not converted: "), "{said}");
    let metadata = VMeta::load(vmeta_path_for(content.join("a.png"))).expect("the .vmeta");
    assert_eq!(metadata.source_path, picture, "no path of this computer");
    let name = format!("asset://guid/{}?path={picture}", metadata.guid);
    let root = AssetRoot::new(folder.path());
    assert_eq!(root.path_of(&name).expect("the asset").as_str(), picture);
    let after = files(&content);
    let expected = good.replacen(&picture, &name, 1);
    assert_eq!(String::from_utf8_lossy(&after["good.vscene"]), expected);
    assert_eq!(after["missing.vscene"], missing.as_bytes());
    assert_eq!(after["damaged.vscene"], b"{ \"name\": ");

    assert_eq!(run(folder.path()).status.code(), Some(1));
    assert_eq!(files(&content), after, "a second run");

    // Without the two scenes that it cannot convert it ends well.
    for scene in ["missing", "damaged"] {
        fs::remove_file(content.join(format!("{scene}.vscene"))).expect("removed");
    }
    assert_eq!(run(folder.path()).status.code(), Some(0));
    assert_eq!(run(&folder.path().join("nowhere")).status.code(), Some(2));
}
