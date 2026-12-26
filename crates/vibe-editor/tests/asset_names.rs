//! The program of the editor names the assets of a project by identity, without a window
//! (REQ-EDITOR-299, criterion 6), and repairs names whose `.vmeta` was lost (REQ-EDITOR-303).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use vibe_assets::{vmeta_path_for, AssetRoot, AssetTypeId, IdentityName, VMeta};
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
    run_with("--name-assets-by-identity", project)
}

fn run_with(option: &str, project: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vibe-editor"))
        .arg(option)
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

/// A project whose `.vmeta` files were lost: each name finds the file at its old path. A name
/// that a file still has the identity of is not touched, though another file is at its old path.
#[test]
fn req_editor_303_the_program_finds_assets_by_their_old_paths() {
    let folder = tempfile::tempdir().expect("a folder");
    let project = ProjectState::create(folder.path(), "Shop").expect("a project");
    let content = project.paths.content_dirs[0].clone();
    let relative = content.strip_prefix(folder.path()).expect("inside");
    let path = |file: &str| format!("{}/{file}", relative.display());
    let named = |guid: &str, file: &str| {
        let guid = guid.parse().expect("a GUID");
        IdentityName::new(guid).with_hint(path(file)).to_string()
    };
    let lost = "11111111-2222-4333-8444-555555555555";
    let moved = VMeta::generate(AssetTypeId::Texture2D);
    let beside = vmeta_path_for(content.join("moved.png"));
    moved.save(beside).expect("the .vmeta");
    for picture in ["a b.png", "moved.png", "old place.png"] {
        fs::write(content.join(picture), picture).expect("a picture");
    }
    let twice = VMeta::generate(AssetTypeId::Texture2D);
    for picture in ["one.png", "two.png"] {
        fs::write(content.join(picture), picture).expect("a picture");
        let beside = vmeta_path_for(content.join(picture));
        twice.save(beside).expect("the .vmeta");
    }
    let old_name = named(&moved.guid.to_string(), "old place.png");
    let scenes = [
        ("lost", named(lost, "a b.png")),
        ("moved", old_name),
        ("gone", named(lost, "gone.png")),
        ("bare", format!("asset://guid/{lost}")),
        ("twice", named(&twice.guid.to_string(), "old place.png")),
    ];
    for (name, picture) in &scenes {
        let file = content.join(format!("{name}.vscene"));
        fs::write(file, scene(name, picture)).expect("a scene");
    }

    // The other option leaves a lost name as it is.
    let said = run(folder.path());
    assert_eq!(said.status.code(), Some(1));
    let after = files(&content);
    assert_eq!(after["lost.vscene"], scene("lost", &scenes[0].1).as_bytes());

    let first = run_with("--name-assets-by-old-path", folder.path());
    let said = String::from_utf8_lossy(&first.stdout).into_owned();
    assert_eq!(first.status.code(), Some(1), "{said}");
    let found = format!("'{}' of 'a.png' names '{}' again", scenes[0].1, path("a b.png"));
    assert!(said.contains(&found), "{said}");
    let gone = format!("no file has its identity, and at '{}' there is no such file", path("gone.png"));
    assert!(said.contains(&gone), "{said}");
    assert!(said.contains(&format!("no asset has the GUID {lost}")), "{said}");
    assert!(said.contains("is that of several assets"), "{said}");
    let metadata = VMeta::load(vmeta_path_for(content.join("a b.png"))).expect("the .vmeta");
    let new = named(&metadata.guid.to_string(), "a b.png");
    let after = files(&content);
    // The text of the other field is no name of an asset, and stays.
    let expected = scene("lost", &scenes[0].1).replacen(&scenes[0].1, &new, 1);
    assert_eq!(String::from_utf8_lossy(&after["lost.vscene"]), expected);
    let text = String::from_utf8_lossy(&after["moved.vscene"]).into_owned();
    assert!(text.contains(&named(&moved.guid.to_string(), "moved.png")), "{text}");
    for kept in [2, 3, 4] {
        let (name, picture) = &scenes[kept];
        let file = format!("{name}.vscene");
        assert_eq!(after[&file], scene(name, picture).as_bytes());
        fs::remove_file(content.join(file)).expect("removed");
    }

    let before = files(&content);
    let second = run_with("--name-assets-by-old-path", folder.path());
    assert_eq!(second.status.code(), Some(0), "every name has an identity");
    assert_eq!(files(&content), before, "a second run");
}

/// Criterion 6: the scenes that a link leads to are scenes of the project too, and the link stays.
#[cfg(unix)]
#[test]
fn req_editor_299_the_program_converts_the_scenes_behind_a_link() {
    use std::os::unix::fs::symlink;

    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path().join("Shop");
    let project = ProjectState::create(&root, "Shop").expect("a project");
    let content = project.paths.content_dirs[0].clone();
    let shared = folder.path().join("shared");
    fs::create_dir(&shared).expect("a folder");
    fs::write(content.join("a.png"), "a picture").expect("the picture");
    let relative = content.strip_prefix(&root).expect("inside");
    let picture = format!("{}/a.png", relative.display());
    for name in ["in_folder.vscene", "alone.vscene"] {
        let at = if name == "alone.vscene" { folder.path() } else { &shared };
        fs::write(at.join(name), scene("Shared", &picture)).expect("a scene");
    }
    symlink(&shared, content.join("Common")).expect("a link");
    let alone = content.join("alone.vscene");
    symlink(folder.path().join("alone.vscene"), &alone).expect("a link");

    let said = run(&root);

    let text = String::from_utf8_lossy(&said.stdout).into_owned();
    assert_eq!(said.status.code(), Some(0), "{text}");
    assert!(text.contains("Common/in_folder.vscene: 1 names changed"), "{text}");
    assert!(alone.is_symlink(), "the link stays");
    for file in [shared.join("in_folder.vscene"), folder.path().join("alone.vscene")] {
        let scene = fs::read_to_string(file).expect("the scene");
        assert!(scene.contains("asset://guid/"), "{scene}");
    }
}
