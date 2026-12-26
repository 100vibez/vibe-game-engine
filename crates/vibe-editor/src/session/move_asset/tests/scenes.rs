//! What the editor keeps about a scene follows it (criteria 4 and 5).

use std::fs;
use std::time::{Duration, Instant};

use super::{Desk, MoveError};
use crate::session::{autosave_path, open_scenes_file, scene_views};

const ROOM: &str = "Content/Scenes/Room.vscene";
const HALL: &str = "Content/Art/Hall.vscene";

impl Desk {
    /// Makes the scene `Room` with one entity and saves it, and gives its tab.
    pub(super) fn with_room(&mut self) -> u64 {
        self.with_scene(ROOM)
    }

    fn with_scene(&mut self, file: &str) -> u64 {
        self.session.new_scene();
        self.session.create_entity("Table");
        let room = self.path(file);
        self.session.save_active_scene_as(&room, Instant::now());
        self.session.wait_for_saves();
        self.session.scenes.active_scene().expect("open").tab_id()
    }

    /// Gives the project a start scene, with a comment that no program wrote.
    pub(super) fn start_with(&mut self, scene: &str) {
        let project = self.session.project.as_mut().expect("a project");
        project.descriptor.startup.default_scene = Some(scene.to_owned());
        project.save().expect("saved");
        let text = fs::read_to_string(&project.file).expect("the project file");
        fs::write(&project.file, format!("# by hand\n{text}")).expect("written");
    }
}

/// The tab stays with its unsaved changes and its undo, the recovery copy comes along, and the
/// project starts with the same scene.
#[test]
fn req_editor_276_an_open_scene_follows_with_its_changes() {
    let mut desk = Desk::new();
    let tab = desk.with_room();
    desk.start_with("Scenes/Room.vscene");
    let saved = fs::read(desk.path(ROOM)).expect("the scene");
    desk.session.create_entity("Chair");
    desk.session.set_autosave(true);
    let now = Instant::now();
    desk.session.autosave_if_due(now);
    let later = now + Duration::from_secs(3600);
    assert!(desk.session.autosave_if_due(later), "a copy is written");

    desk.move_to(ROOM, "Content/Art", "Hall.vscene")
        .expect("moved");

    let new = desk.path(HALL);
    assert_eq!(
        fs::read(&new).expect("the scene"),
        saved,
        "no change is saved"
    );
    assert!(!desk.path(ROOM).exists());
    assert!(autosave_path(&new).is_file() && !autosave_path(&desk.path(ROOM)).exists());
    let scene = desk.session.scenes.active_scene().expect("open");
    assert_eq!((scene.tab_id(), scene.display_name()), (tab, "Hall"));
    assert_eq!(scene.path(), Some(new.as_path()));
    assert!(scene.is_dirty());
    assert_eq!(scene.document().entities.len(), 2);
    let project = desk.session.project.as_ref().expect("a project");
    assert_eq!(project.default_scene_path(), Some(new.clone()));
    let file = fs::read_to_string(&project.file).expect("the project file");
    assert!(file.starts_with("# by hand\n"), "{file}");
    assert!(
        file.contains("default_scene = \"Art/Hall.vscene\""),
        "{file}"
    );
    let recent = desk.session.preferences.get_recent_files();
    assert!(
        recent.contains(&new) && !recent.contains(&desk.path(ROOM)),
        "{recent:?}"
    );

    desk.session.undo();
    let scene = desk.session.scenes.active_scene().expect("open");
    assert_eq!(scene.document().entities.len(), 1);
    desk.session.save_active_scene(Instant::now());
    desk.session.wait_for_saves();
    assert!(!desk.path(ROOM).exists(), "it saves at its new place");

    let session = Desk::open(desk.folder.path());
    let scene = session.scenes.active_scene().expect("it opens again");
    assert_eq!(scene.path(), Some(new.as_path()));
}

/// The kept mode and views go with the scene, open or closed, and what was kept for another
/// scene at the new place goes.
#[test]
fn req_editor_276_the_views_of_a_scene_follow_it() {
    for is_open in [true, false] {
        let mut desk = Desk::new();
        // Another scene at the new place, seen from elsewhere.
        let hall = desk.with_scene(HALL);
        desk.session.camera.yaw = 2.0;
        desk.session.keep_view();
        desk.session.close_scene(hall);
        let tab = desk.with_room();
        desk.session.set_2d(true);
        desk.session.keep_view();
        if !is_open {
            desk.session.close_scene(tab);
        }
        // It goes after the last view was kept, so its own are still there.
        fs::remove_file(desk.path(HALL)).expect("the scene");
        let views = |desk: &Desk| {
            let project = desk.session.project.as_ref().expect("a project");
            let file = project
                .paths
                .saved_dir()
                .join(scene_views::SCENE_VIEWS_FILE);
            let text = fs::read_to_string(file).expect("the views");
            serde_json::from_str::<serde_json::Value>(&text).expect("JSON")
        };
        let before = views(&desk);
        assert_eq!(before["scenes"][ROOM], "2d", "{before}");
        assert!(before["orbit"].get(HALL).is_some(), "{before}");
        assert_ne!(before["orbit"].get(HALL), before["orbit"].get(ROOM));

        desk.move_to(ROOM, "Content/Art", "Hall.vscene")
            .expect("moved");

        let after = views(&desk);
        for kind in ["scenes", "orbit", "plane"] {
            let (now, was) = (after[kind].get(HALL), before[kind].get(ROOM));
            assert_eq!(now, was, "{kind}, {is_open}");
            assert!(after[kind].get(ROOM).is_none(), "{after}");
        }
        let project = desk.session.project.as_ref().expect("a project");
        let open = fs::read_to_string(open_scenes_file(project)).unwrap_or_default();
        assert_eq!(open.contains(HALL), is_open, "{open}");
        assert!(!open.contains(ROOM), "{open}");
    }
}

/// The project file names scenes from the first content folder. A file that cannot be read is
/// a reason to refuse.
#[test]
fn req_editor_276_a_project_file_that_cannot_be_read_refuses_the_move() {
    let mut desk = Desk::new();
    desk.with_room();
    let plan = desk.plan(ROOM, "Content/Art", "Hall.vscene");
    let plan = plan.expect("free").expect("a move");
    let project = desk.session.project.as_ref().expect("a project");
    fs::write(&project.file, "[startup").expect("written");
    let refused = desk.session.move_asset(&plan);
    assert!(matches!(refused, Err(MoveError::Refused(_))), "{refused:?}");
    assert!(desk.path(ROOM).is_file());
}
