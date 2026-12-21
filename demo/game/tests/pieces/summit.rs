//! REQ-DEMO-011 c2. The destination is a disposable stand-in until the end scene ships.
use super::*;
use std::path::{Path, PathBuf};
use vibe_demo::{game_at, Destination, EndRequested, PROJECT_FOLDER};
use vibe_engine::core::Clock;
use vibe_engine::ecs::EventReader;
use vibe_engine::scene::SceneDocument;

#[derive(Default)]
struct Requests(Vec<EndRequested>);
resource!(Requests);

fn count(mut events: EventReader<EndRequested>, mut seen: ResMut<Requests>) {
    seen.0.extend(events.read().cloned());
}

fn summit() -> (Run, PathBuf) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tower-end");
    let end = root.join("Content/Scenes/End.vscene");
    std::fs::create_dir_all(end.parent().expect("scenes")).expect("project");
    std::fs::copy(
        Path::new(PROJECT_FOLDER).join("Demo.vproject"),
        root.join("Demo.vproject"),
    )
    .expect("descriptor");
    SceneDocument::new("End").save(&end).expect("end fixture");
    let project = Project::open(&root).expect("project");
    let mut scene = common::tower();
    let player = scene
        .entities
        .iter_mut()
        .find(|e| e.name == "Player")
        .expect("player");
    player.transform.position = Vec3::new(0., 14.48 + STANDING, -17.);
    let level = Destination {
        name: scene.name.clone(),
        source: SceneSource::Document(scene),
        title: false,
    };
    let mut app = game_at(project, level).into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    app.insert_resource(Requests::default());
    app.add_system_in(Phase::Derive, count);
    (Run { app, loads: true }, end)
}

#[test]
fn req_demo_011_use_at_the_top_requests_end_once() {
    let (mut run, end) = summit();
    run.frames(10);
    assert!(run.app.world().resource::<Requests>().0.is_empty());
    run.act(Act::Tap(KeyCode::E));
    let seen = &run.app.world().resource::<Requests>().0;
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].file, end);
    let id = seen[0].request;
    let loaded = |r: &Run| r.app.world().resource::<Scenes>().state(id).is_loaded();
    run.act(Act::Tap(KeyCode::E));
    for _ in 0..500 {
        if loaded(&run) {
            break;
        }
        run.frame(&[]);
        std::thread::yield_now();
    }
    assert!(loaded(&run));
    run.act(Act::Tap(KeyCode::E));
    assert_eq!(run.app.world().resource::<Requests>().0.len(), 1);
}
