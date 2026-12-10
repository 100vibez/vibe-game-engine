//! The marks on entities whose assets are not all loaded (REQ-ASSET-007).
//!
//! The tests run an app without a window, with files in memory. Until loading leaves the
//! main thread (REQ-ASSET-009) the loading system never leaves an asset in the state
//! loading at the end of a frame, so a test sets that state in the store by hand, and gives
//! the data later.

mod asset_files;

use asset_files::*;
use vibe_engine::ecs::{Added, Entity, Query, RemovedComponents, ResMut, With};
use vibe_engine::prelude::*;
use vibe_engine::resource;

/// REQ-ASSET-007, criteria 1, 2, 4 and 7.
#[test]
fn req_asset_007_an_entity_waits_until_its_last_asset_is_loaded() {
    let mut app = app(&Files::good());
    let first = slow_picture(&mut app, "textures/slow.png");
    let second = slow_picture(&mut app, "textures/slower.png");
    let world = app.world_mut();
    let waits = world.spawn(textured("textures/slow.png", Some("textures/slower.png")));
    let ready = world.spawn((Mesh::asset(MODEL), textured(WOOD, None)));
    let plain = world.spawn((Mesh::cube(), Material::default()));

    settle(&mut app);
    assert!(has::<WaitingForAssets>(&app, waits));
    assert!(!has::<FailedAssets>(&app, waits));
    for entity in [ready, plain] {
        assert!(!has::<WaitingForAssets>(&app, entity));
        assert!(!has::<FailedAssets>(&app, entity));
    }
    let world = app.world_mut();
    let mut waiting = world.query_filtered::<Entity, With<WaitingForAssets>>();
    assert_eq!(waiting.iter(world).collect::<Vec<_>>(), [waits]);

    arrive(&mut app, first);
    settle(&mut app);
    assert!(has::<WaitingForAssets>(&app, waits));

    arrive(&mut app, second);
    settle(&mut app);
    assert!(!has::<WaitingForAssets>(&app, waits));
}

/// REQ-ASSET-007, criteria 3 and 6, and the note that an entity can have both marks.
#[test]
fn req_asset_007_the_marks_follow_the_assets_that_an_entity_names() {
    let mut app = app(&Files::good());
    let slow = slow_picture(&mut app, "textures/slow.png");
    let world = app.world_mut();
    let failed = world.spawn((Mesh::asset("models/none.gltf"), textured(WOOD, None)));
    let both = world.spawn(textured("textures/slow.png", Some(MISSING)));

    settle(&mut app);
    assert!(has::<FailedAssets>(&app, failed));
    assert!(!has::<WaitingForAssets>(&app, failed));
    assert!(has::<FailedAssets>(&app, both) && has::<WaitingForAssets>(&app, both));

    // The names change: the marks follow the new assets.
    *app.world_mut().get_mut::<Mesh>(failed).expect("a mesh") = Mesh::asset(MODEL);
    *app.world_mut()
        .get_mut::<Material>(both)
        .expect("a material") = textured(WOOD, None);
    settle(&mut app);
    for entity in [failed, both] {
        assert!(!has::<FailedAssets>(&app, entity));
        assert!(!has::<WaitingForAssets>(&app, entity));
    }

    // A component that goes takes the marks of its assets.
    *app.world_mut()
        .get_mut::<Material>(both)
        .expect("a material") = textured(MISSING, None);
    settle(&mut app);
    assert!(has::<FailedAssets>(&app, both));
    app.world_mut().remove::<Material>(both);
    settle(&mut app);
    assert!(!has::<FailedAssets>(&app, both));
    arrive(&mut app, slow);
}

/// REQ-ASSET-007, criterion 5: in every frame, from the one in which the entity is spawned,
/// a system in `Collect` finds a mark on an entity whose assets are not all loaded.
#[test]
fn req_asset_007_collect_never_sees_an_asset_that_is_not_loaded_without_a_mark() {
    type Marks<'a> = (Option<&'a WaitingForAssets>, Option<&'a FailedAssets>);
    fn look(mut seen: ResMut<Seen>, watched: Query<Marks<'_>, With<Watched>>) {
        for (waiting, failed) in watched.iter() {
            let marks = [waiting.map(|_| "waiting"), failed.map(|_| "failed")];
            seen.0.push(marks.into_iter().flatten().collect());
        }
    }
    let mut app = app(&Files::good());
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Update, spawn_watched);
    app.add_system_in(Phase::Collect, look);

    settle(&mut app);

    let seen = &app.world().resource::<Seen>().0;
    assert!(seen.iter().all(|marks| !marks.is_empty()), "{seen:?}");
    assert_eq!(seen[seen.len() - 1], "failed");
}

/// How often a mark was added or removed.
#[derive(Default)]
struct MarkChanges(u32);
resource!(MarkChanges);

/// REQ-ASSET-007, criterion 8.
#[test]
fn req_asset_007_no_mark_changes_when_nothing_changed() {
    fn count(
        mut changes: ResMut<MarkChanges>,
        waiting: Query<(), Added<WaitingForAssets>>,
        failed: Query<(), Added<FailedAssets>>,
        mut no_longer_waiting: RemovedComponents<WaitingForAssets>,
        mut no_longer_failed: RemovedComponents<FailedAssets>,
    ) {
        let added = waiting.iter().count() + failed.iter().count();
        let removed = no_longer_waiting.read().count() + no_longer_failed.read().count();
        changes.0 += (added + removed) as u32;
    }
    let files = Files::good();
    files.close();
    let mut app = app(&files);
    app.insert_resource(MarkChanges::default());
    app.add_system_in(Phase::Collect, count);
    slow_picture(&mut app, "textures/slow.png");
    let world = app.world_mut();
    world.spawn(textured("textures/slow.png", Some(MISSING)));
    world.spawn(textured(WOOD, None));

    // Both entities wait while the files are read. Then the first gets the failed mark and
    // goes on waiting for the slow picture, and the second waits no longer.
    app.update();
    assert_eq!(app.world().resource::<MarkChanges>().0, 2);
    files.open();
    settle(&mut app);
    app.update();
    assert_eq!(app.world().resource::<MarkChanges>().0, 4);

    for _ in 0..4 {
        app.update();
    }
    assert_eq!(app.world().resource::<MarkChanges>().0, 4);
}
