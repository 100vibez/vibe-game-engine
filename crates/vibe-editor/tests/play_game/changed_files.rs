//! While the game plays in the Viewport, the editor tells it which files of the project's
//! content changed (REQ-EDITOR-269).
//!
//! The game is `viewport::program_for_the_viewport`, which writes the name of each file that
//! it is told of into `changed.txt`; the game's side is REQ-CORE-026.

use std::path::Path;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::session::EditorSession;

use super::live_edits::session_with_lamp;
use super::viewport::{play_in_viewport, CHANGED, IDENTITIES};
use super::{root_of, PATIENCE};

/// The names that the game was told, in their order.
fn told(session: &EditorSession) -> Vec<String> {
    let text = std::fs::read_to_string(root_of(session).join(CHANGED)).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// Updates the session until the game was told `count` names, and gives them.
fn wait_for_told(session: &mut EditorSession, count: usize) -> Vec<String> {
    let start = Instant::now();
    loop {
        session.update_game();
        let got = told(session);
        if got.len() >= count {
            return got;
        }
        assert!(start.elapsed() < PATIENCE, "{got:?}, of {count}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn write(root: &Path, name: &str, text: &str) {
    let file = root.join(name);
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
    std::fs::write(file, text).expect("written");
}

#[test]
fn req_editor_269_a_changed_file_of_the_content_is_told_to_the_game_once_it_settled() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let root = root_of(&session);
    write(&root, "Content/Textures/wall.png", "before");
    write(&root, "Content/Textures/wall.png.vmeta", "{}");
    let mut session = play_in_viewport(session);
    // The watch looks twice a second; its first look is what later looks are compared with.
    std::thread::sleep(Duration::from_millis(1200));

    write(&root, "Content/Textures/wall.png", "after, longer");
    write(&root, "Notes.txt", "outside the content");
    write(&root, "Content/.hidden/cache.bin", "hidden");
    assert_eq!(
        wait_for_told(&mut session, 1),
        ["Content/Textures/wall.png"]
    );

    write(
        &root,
        "Content/Textures/wall.png.vmeta",
        "{ \"changed\": true }",
    );
    write(&root, "Content/Models/new.gltf", "{}");
    let got = wait_for_told(&mut session, 4);
    assert!(
        got[1..].contains(&"Content/Textures/wall.png".to_owned()),
        "{got:?}"
    );
    assert!(
        got[1..].contains(&"Content/Models/new.gltf".to_owned()),
        "{got:?}"
    );
    assert!(got[1..].contains(&IDENTITIES.to_owned()), "{got:?}");

    // One that is gone is told too, though its file has nothing to read.
    std::fs::remove_file(root.join("Content/Textures/wall.png.vmeta")).expect("removed");
    let got = wait_for_told(&mut session, 5);
    assert_eq!(got[4], IDENTITIES, "{got:?}");
    std::thread::sleep(Duration::from_millis(1200));
    session.update_game();
    assert_eq!(
        told(&session).len(),
        5,
        "nothing else: {:?}",
        told(&session)
    );
    assert!(session.stop());
}
