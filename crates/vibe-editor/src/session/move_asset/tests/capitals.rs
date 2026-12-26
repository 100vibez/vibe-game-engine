//! REQ-EDITOR-276, "Names": a change of capital and small letters alone, and names that are taken.

use std::fs;
use std::path::Path;

use vibe_assets::vmeta_path_for;

use super::{scene_of, Desk, Disk, MoveDisk, HERO};

/// The names in a folder, as the disk has them.
fn names_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("a folder").flatten();
    let mut names: Vec<_> = entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn req_editor_276_capital_and_small_letters_alone_can_change() {
    let mut desk = Desk::new();
    let content = desk.path("Content");
    let name = desk.session.name_of_asset(HERO);
    let settings = fs::read(vmeta_path_for(desk.path(HERO))).expect("the .vmeta");

    desk.move_to(HERO, "Content", "HERO.png").expect("renamed");

    let names = names_in(&content);
    for (new, old) in [
        ("HERO.png", "hero.png"),
        ("HERO.png.vmeta", "hero.png.vmeta"),
    ] {
        assert!(names.iter().any(|name| name == new), "{names:?}");
        assert!(!names.iter().any(|name| name == old), "{names:?}");
    }
    let beside = vmeta_path_for(content.join("HERO.png"));
    assert_eq!(fs::read(beside).expect("the .vmeta"), settings);
    let path = desk.session.asset_root().path_of(&name);
    assert_eq!(path.expect("the asset").as_str(), "Content/HERO.png");

    assert!(desk.session.undo_file_step(), "it can be undone");
    let names = names_in(&content);
    assert!(names.iter().any(|name| name == "hero.png"), "{names:?}");
    assert!(!names.iter().any(|name| name == "HERO.png"), "{names:?}");
}

/// The tab, the recovery copy and the start scene of the project follow.
#[test]
fn req_editor_276_a_scene_follows_a_change_of_capital_letters() {
    let mut desk = Desk::new();
    let tab = desk.with_room();
    desk.start_with("Scenes/Room.vscene");

    let moved = desk.move_to(
        "Content/Scenes/Room.vscene",
        "Content/Scenes",
        "ROOM.vscene",
    );
    moved.expect("renamed");

    let new = desk.path("Content/Scenes/ROOM.vscene");
    let scene = desk.session.scenes.active_scene().expect("open");
    assert_eq!((scene.tab_id(), scene.path()), (tab, Some(new.as_path())));
    let project = desk.session.project.as_ref().expect("a project");
    let text = fs::read_to_string(&project.file).expect("the project file");
    assert!(text.contains("Scenes/ROOM.vscene"), "{text}");
}

/// On a disk that tells the letters apart another file can have the name in other letters. It is
/// in the way, whichever of the two the disk gives first.
#[test]
fn req_editor_276_another_file_in_other_letters_is_in_the_way() {
    let desk = Desk::new();
    desk.write("Content/Hero.png", "another");
    if fs::read_to_string(desk.path(HERO)).expect("the picture") == "another" {
        eprintln!("This disk takes capital and small letters for the same: nothing to test");
        return;
    }
    for name in ["Hero.png", "HERO.png"] {
        let refused = desk.plan(HERO, "Content", name).expect_err(name);
        assert!(refused.contains("Hero.png exists already"), "{refused}");
    }
}

/// A file that another program makes after the check stays, and so does the one that moves.
#[test]
fn req_editor_276_a_rename_replaces_no_file() {
    let desk = Desk::new();
    let (from, to) = (desk.path(HERO), desk.path("Content/king.png"));
    desk.write("Content/king.png", "another");
    let refused = Disk.rename(&from, &to).expect_err("it is taken");
    assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&from).expect("the hero"), "the hero");
    assert_eq!(fs::read_to_string(&to).expect("the king"), "another");

    fs::remove_file(&to).expect("removed");
    Disk.rename(&from, &to).expect("renamed");
    assert_eq!(fs::read_to_string(&to).expect("the hero"), "the hero");
    assert!(!from.exists(), "it has one name");
}

/// The scenes that name the asset by its path are said: it finds nothing in the new letters on
/// a system that tells them apart.
#[test]
fn req_editor_276_a_change_of_capital_letters_lists_the_users_by_path() {
    let desk = Desk::new();
    let scene = scene_of("Hero", HERO).to_json().expect("the text");
    desk.write("Content/Room.vscene", &scene);
    let plan = desk.plan(HERO, "Content", "Hero.png").expect("it can");
    assert_eq!(plan.expect("another name").by_path().len(), 1);
}
