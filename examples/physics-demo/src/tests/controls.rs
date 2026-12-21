//! Criterion 5: the drop, gravity and clear keys, and the window title.

use vibe_engine::physics::PhysicsConfig;
use vibe_engine::prelude::*;

use super::{Demo, WoodFile, SECOND};
use crate::controls::{Title, GRAVITY};
use crate::scene::Walker;
use crate::weather::Weather;

/// The entities that carry `RigidBodyType`.
fn bodies(demo: &mut Demo) -> usize {
    let world = demo.app.world_mut();
    let mut query = world.query_filtered::<Entity, With<RigidBodyType>>();
    query.iter(world).count()
}

fn title(demo: &Demo) -> String {
    demo.app.world().resource::<Title>().0.clone()
}

fn gravity(demo: &Demo) -> f32 {
    demo.app.world().resource::<PhysicsConfig>().gravity.y
}

/// The entities that must survive a clear: listener, weather, character and the ground.
fn survivors(demo: &mut Demo) -> (usize, usize, usize) {
    let world = demo.app.world_mut();
    let ears = world.query::<&AudioListener>().iter(world).count();
    let weather = world.query::<&RainSound>().iter(world).count();
    let walkers = world.query::<&Walker>().iter(world).count();
    (ears, weather, walkers)
}

/// Clears with R and checks what is left and what the title says.
fn clear(demo: &mut Demo, weather: Weather, g: f32) {
    let before = bodies(demo);
    demo.tap(KeyCode::R);
    let after = bodies(demo);
    assert_eq!(
        after, 4,
        "platform, two halves of path and the character are left"
    );
    assert!(before >= after, "{before} bodies before the clear");
    assert_eq!(
        survivors(demo),
        (1, 1, 1),
        "listener, weather and character are left"
    );
    assert_eq!(
        *demo.app.world().resource::<Weather>(),
        weather,
        "weather is kept"
    );
    assert!((gravity(demo) - g).abs() < 1e-4, "gravity is kept");
    assert!(title(demo).contains("Bodies: 4 "), "{}", title(demo));
}

#[test]
fn req_audio_030_controls() {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.run(1);
    assert!(title(&demo).contains("Bodies: 9 "), "{}", title(&demo));
    change_everything(&mut demo);
    let weather = *demo.app.world().resource::<Weather>();
    clear(&mut demo, weather, GRAVITY + 1.0);
    clear(&mut demo, weather, GRAVITY + 1.0);
    walk_and_drop_again(&mut demo);
}

/// Drops a cube and a sphere, changes gravity and the weather, and checks the title.
fn change_everything(demo: &mut Demo) {
    demo.tap(KeyCode::Space);
    demo.tap(KeyCode::S);
    assert_eq!(bodies(demo), 11, "one cube and one sphere per press");
    demo.tap(KeyCode::ArrowUp);
    demo.tap(KeyCode::ArrowUp);
    demo.tap(KeyCode::ArrowDown);
    let g = gravity(demo);
    assert!((g - (GRAVITY + 1.0)).abs() < 1e-4, "gravity steps by one");
    demo.tap(KeyCode::X);
    demo.tap(KeyCode::V);
    demo.tap(KeyCode::V);
    let shown = title(demo);
    let parts = [
        "Bodies: 11 ",
        "Gravity: -8.8 m/s²",
        "Rain: 70 drops/s",
        "Wind: 10 m/s",
    ];
    for part in parts {
        assert!(shown.contains(part), "the title shows {part}: {shown}");
    }
}

/// After the clears: restores gravity, walks and drops again.
fn walk_and_drop_again(demo: &mut Demo) {
    demo.tap(KeyCode::G);
    assert!((gravity(demo) - GRAVITY).abs() < 1e-4, "G restores gravity");
    let walker = demo.walker();
    let x = |demo: &Demo| {
        let place = demo.app.world().get::<Transform>(walker).expect("a place");
        place.position.x
    };
    let start = x(demo);
    demo.key(KeyCode::ArrowRight, true);
    demo.run(SECOND);
    demo.key(KeyCode::ArrowRight, false);
    assert!(x(demo) > start + 1.0, "the character walks after a clear");
    let hits = demo.heard().hits.len();
    demo.tap(KeyCode::Space);
    demo.run_until(4 * SECOND, |demo| demo.heard().hits.len() > hits);
    assert_eq!(bodies(demo), 5, "a drop after a clear");
}
