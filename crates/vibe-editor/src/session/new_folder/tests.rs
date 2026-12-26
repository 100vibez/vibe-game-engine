//! REQ-EDITOR-300: a new folder in a session without a window.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::project::ProjectState;
use crate::session::{EditorSession, PlayState};

/// A session with a project whose content has a folder and a picture.
fn desk() -> (TempDir, PathBuf, EditorSession) {
    let folder = TempDir::new().expect("a folder");
    let root = folder.path().join("Shop");
    fs::create_dir_all(&root).expect("a folder");
    ProjectState::create(&root, "Shop").expect("a project");
    fs::create_dir_all(root.join("Content/Art")).expect("a folder");
    fs::write(root.join("Content/hero.png"), "the hero").expect("a picture");
    let preferences = folder.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_project(&root).expect("the project opens");
    (folder, root, session)
}

/// Every file and folder of the project, with the bytes of a file.
fn everything(root: &Path) -> BTreeSet<(PathBuf, Option<Vec<u8>>)> {
    let mut all = BTreeSet::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).expect("a folder").flatten() {
            let path = entry.path();
            folders.extend(path.is_dir().then(|| path.clone()));
            all.insert((path.clone(), fs::read(path).ok()));
        }
    }
    all
}

/// Criteria 2 and 3: one folder and nothing else, and the next name that is free.
#[test]
fn req_editor_300_one_empty_folder_is_made() {
    let (_dir, root, mut session) = desk();
    let art = root.join("Content/Art");
    let mut expected = everything(&root);
    for name in ["New Folder", "New Folder 2", "New Folder 3"] {
        assert_eq!(session.free_folder_name(&art), name);
        let made = session.make_folder(&art, name);
        assert_eq!(made, Ok(art.join(name)));
        expected.insert((art.join(name), None));
        assert_eq!(everything(&root), expected);
    }
    fs::remove_dir(art.join("New Folder")).expect("removed");
    fs::write(art.join("new folder"), "a file").expect("a file");
    fs::remove_dir(art.join("New Folder 2")).expect("removed");
    assert_eq!(
        session.free_folder_name(&art),
        "New Folder 2",
        "a file in small letters has the first"
    );

    // Files can be made in it, and a game that plays is no reason to refuse.
    session.play_state = PlayState::Playing;
    let inner = session.make_folder(&art.join("New Folder 3"), "Walls");
    assert!(inner.expect("made").is_dir());
}

/// Criteria 4 to 6: each refusal says why and changes nothing.
#[test]
fn req_editor_300_a_folder_that_is_refused_changes_nothing() {
    let (dir, root, mut session) = desk();
    fs::create_dir_all(root.join("Content/.hidden")).expect("a folder");
    fs::create_dir_all(dir.path().join("Elsewhere")).expect("a folder");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("Elsewhere"), root.join("Content/Link"))
        .expect("a link");
    let before = everything(dir.path());
    let mut cases = vec![
        ("Content", "", "Give a name"),
        ("Content", "a/b", "the character /"),
        ("Content", "..", "begin with a dot"),
        ("Content", ".git", "begin with a dot"),
        ("Content", "walls ", "end with a dot or a space"),
        ("Content", "CON", "for a device"),
        // The pane would not show it.
        ("Content", "walls.vmeta", "for import settings"),
        ("Content", "Art", "Art exists already"),
        ("Content", "ART", "Art exists already"),
        ("Content", "Hero.png", "hero.png exists already"),
        ("Content/Nowhere", "Walls", "There is no folder"),
        ("Content/.hidden", "Walls", "is hidden"),
        ("", "Walls", "outside of the content"),
        ("../Elsewhere", "Walls", "outside of the content"),
    ];
    if cfg!(unix) {
        cases.push(("Content/Link", "Walls", "outside of the content"));
    }
    for (parent, name, why) in cases {
        let parent = root.join(parent);
        let checked = session.check_new_folder(&parent, name).expect_err(name);
        assert!(checked.contains(why), "{name}: {checked}");
        assert_eq!(session.make_folder(&parent, name), Err(checked));
    }
    assert_eq!(everything(dir.path()), before);
}

/// Criterion 4: the name is free when it is typed and taken when the folder is made.
#[test]
fn req_editor_300_a_name_that_was_taken_meanwhile_is_refused() {
    let (_dir, root, mut session) = desk();
    let content = root.join("Content");
    assert_eq!(session.check_new_folder(&content, "Walls"), Ok(()));
    fs::write(content.join("walls"), "somebody else").expect("a file");
    let refused = session.make_folder(&content, "Walls");
    assert_eq!(refused, Err("walls exists already".to_owned()));
    let kept = fs::read(content.join("walls")).expect("the file");
    assert_eq!(kept, b"somebody else");
}

/// Criterion 6: the system refuses, and its reason is given.
#[cfg(unix)]
#[test]
fn req_editor_300_a_refusal_of_the_system_gives_its_reason() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, root, mut session) = desk();
    let art = root.join("Content/Art");
    let set = |mode| fs::set_permissions(&art, fs::Permissions::from_mode(mode));
    set(0o555).expect("only for reading");
    // The administrator can write everywhere.
    let can_write = fs::write(art.join("probe"), "").is_ok();
    let refused = session.make_folder(&art, "Walls");
    set(0o755).expect("as before");
    if !can_write {
        let reason = refused.expect_err("only for reading");
        assert!(!reason.is_empty());
        assert!(!art.join("Walls").exists());
    }
}
