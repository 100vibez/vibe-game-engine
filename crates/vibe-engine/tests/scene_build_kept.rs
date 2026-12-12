//! The build step builds again only what changed (REQ-SCENE-030).
//!
//! The scenes of a small game are in memory and change between builds. Each build writes a
//! pack in memory, and keeps what it built in a folder on the disk.

mod kept_project;

use std::fs;
use std::io::Cursor;

use serde_json::json;
use vibe_engine::scene::{ComponentRegistry, SceneError, SceneSources, SpawnProblem};
use vibe_engine::{
    build_scene_pack, PackedSceneError, ScenePack, ScenePackError, ScenePackSettings,
};

use kept_project::{
    entity, registry, registry_with_more_health, scene, with, Built, Mana, Project, GROVE, LEVELS,
    ONE, THREE, TREE, TWO,
};

/// Criterion 1: the first build builds every scene. A second build with nothing changed
/// builds no scene, and gives the same pack and the same report but for that.
#[test]
fn req_scene_030_a_second_build_with_nothing_changed_builds_no_scene() {
    let project = Project::new("scene_030_nothing_changed");

    let first = project.build(&LEVELS, &registry());
    let second = project.build(&LEVELS, &registry());

    assert_eq!(first.built(), LEVELS);
    assert_eq!(second.built(), [""; 0]);
    second.assert_same_as(&first, "a second build");
    second.assert_same_as(
        &project.build_from_nothing(&LEVELS, &registry()),
        "from nothing",
    );
    // What is kept is in the one folder: a record and the bytes for each scene.
    assert_eq!(project.kept_files("json").len(), 3);
    assert_eq!(project.kept_files("bin").len(), 3);
    assert_eq!(fs::read_dir(&project.kept).expect("the folder").count(), 6);
}

/// Criteria 2 and 3: a scene is built again when its own text changed, and the scenes that
/// do not use it are kept.
#[test]
fn req_scene_030_a_scene_whose_text_changed_is_built_again() {
    let project = Project::new("scene_030_text_changed");
    project.build(&LEVELS, &registry());

    project.set(ONE, "Health", json!({ "current": 81 }));
    let after_one = project.build_checked(&LEVELS, &registry(), "one changed");
    project.change(THREE, |scene| scene.entities.push(entity(2, "Wall")));
    let after_three = project.build_checked(&LEVELS, &registry(), "three changed");
    let after_nothing = project.build_checked(&LEVELS, &registry(), "nothing changed");

    assert_eq!(after_one, [ONE]);
    assert_eq!(after_three, [THREE]);
    assert_eq!(after_nothing, [""; 0]);
}

/// Criteria 2 and 3: a scene is built again when a source that it uses changed, directly
/// or through another scene. A scene that no built scene uses changes nothing.
#[test]
fn req_scene_030_a_scene_whose_source_changed_is_built_again() {
    let project = Project::new("scene_030_source_changed");
    let rock = scene("Rock", vec![entity(31, "Rock")]);
    let mut scenes = project.scenes.lock().expect("the scenes");
    scenes.insert("props/rock.vscene".to_owned(), rock);
    drop(scenes);
    project.build(&LEVELS, &registry());

    project.set(TREE, "Health", json!({ "current": 6 }));
    let after_tree = project.build_checked(&LEVELS, &registry(), "the tree changed");
    project.change(GROVE, |scene| scene.entities[1].name = "Boulder".to_owned());
    let after_grove = project.build_checked(&LEVELS, &registry(), "the grove changed");
    project.change("props/rock.vscene", |scene| scene.name = "Stone".to_owned());
    let after_rock = project.build_checked(&LEVELS, &registry(), "the rock changed");

    assert_eq!(after_tree, [ONE, TWO]);
    assert_eq!(after_grove, [TWO]);
    assert_eq!(after_rock, [""; 0]);
}

/// Criterion 2: a scene is built again when a component type that it uses has other
/// fields. A scene that does not use the type is kept.
#[test]
fn req_scene_030_a_scene_whose_component_type_changed_is_built_again() {
    let project = Project::new("scene_030_type_changed");
    project.build(&LEVELS, &registry());

    let more = registry_with_more_health();
    let after_change = project.build_checked(&LEVELS, &more, "a type changed");
    let after_nothing = project.build_checked(&LEVELS, &more, "nothing changed");
    let after_back = project.build_checked(&LEVELS, &registry(), "the type is as before");

    // The third level has a body and no health.
    assert_eq!(after_change, [ONE, TWO]);
    assert_eq!(after_nothing, [""; 0]);
    assert_eq!(after_back, [ONE, TWO]);
}

/// Criterion 2: a name that had no type gave a warning and was left out. The scene that
/// uses it is built again when the name gets a type, and the warning of a kept scene is
/// returned by every build until then.
#[test]
fn req_scene_030_a_name_that_gets_a_type_builds_the_scene_that_uses_it() {
    let project = Project::new("scene_030_name_gets_a_type");
    project.set(THREE, "Mana", json!({ "points": 3 }));
    let warned = |built: &Built| {
        let three = &built.report.scenes[1];
        let warnings = three.warnings.iter();
        (
            three.built,
            warnings
                .map(|warning| warning.problem.clone())
                .collect::<Vec<_>>(),
        )
    };

    let first = project.build(&LEVELS, &registry());
    let second = project.build(&LEVELS, &registry());
    let mut with_mana = registry();
    with_mana.register::<Mana>("Mana");
    let third = project.build(&LEVELS, &with_mana);

    assert_eq!(warned(&first), (true, vec![SpawnProblem::UnknownComponent]));
    assert_eq!(
        warned(&second),
        (false, vec![SpawnProblem::UnknownComponent])
    );
    assert_eq!(third.built(), [THREE]);
    assert_eq!(warned(&third), (true, Vec::new()));
    third.assert_same_as(
        &project.build_from_nothing(&LEVELS, &with_mana),
        "with the type",
    );
    // A warning of a kept scene stops a build that takes warnings as errors.
    let mut strict = project.settings();
    strict.warnings_are_errors = true;
    let stopped = project.build_with(&LEVELS, &registry(), strict);
    assert!(matches!(stopped, Err(ScenePackError::Warnings(_))));
}

/// Criterion 2: what a build step of another version kept is not used. The test writes
/// another version into every record of the folder.
#[test]
fn req_scene_030_a_scene_of_another_version_of_the_build_step_is_built_again() {
    let project = Project::new("scene_030_build_version");
    project.build(&LEVELS, &registry());
    let records = project.kept_files("json");
    assert_eq!(records.len(), 3);
    for record in &records[..2] {
        let text = fs::read_to_string(record).expect("the record is read");
        let version = format!(
            "\"build_version\": {}",
            vibe_engine::scene::SCENE_BUILD_VERSION
        );
        assert!(text.contains(&version), "{text}");
        let older = text.replace(&version, "\"build_version\": 0");
        fs::write(record, older).expect("the record is written");
    }

    let built = project.build_checked(&LEVELS, &registry(), "an older build step");
    let again = project.build_checked(&LEVELS, &registry(), "nothing changed");

    assert_eq!(built.len(), 2, "{built:?}");
    assert_eq!(again, [""; 0]);
}

/// Criterion 4: a change is a change of content. A scene file that is written again with
/// the same bytes, and so has a new time, is kept. So is one that is written in another
/// layout and is the same scene.
#[test]
fn req_scene_030_a_file_with_a_new_time_and_the_same_content_is_kept() {
    let project = Project::new("scene_030_same_content");
    let folder = project.kept.with_extension("scenes");
    fs::create_dir_all(&folder).expect("the folder of the scenes is made");
    let file = folder.join("one.vscene");
    let name = file.to_str().expect("text");
    let one = scene(
        "One",
        vec![with(entity(1, "Hero"), "Health", json!({ "current": 80 }))],
    );
    let text = one.to_json().expect("the scene is written");
    let build = || {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let (files, settings) = (SceneSources::files(), project.settings());
        let built = build_scene_pack(
            &[name],
            &files,
            &registry(),
            settings,
            &mut pack,
            &mut index,
        );
        (
            built.expect("the pack is built").scenes[0].built,
            pack.into_inner(),
        )
    };

    fs::write(&file, &text).expect("the scene file is written");
    let first = build();
    fs::write(&file, &text).expect("the scene file is written again");
    let same_bytes = build();
    fs::write(&file, one.to_json_compact().expect("written")).expect("another layout");
    let same_scene = build();
    fs::write(&file, text.replace("80", "79")).expect("another scene");
    let changed = build();
    fs::remove_dir_all(&folder).expect("the folder of the scenes is removed");

    assert!(first.0 && !same_bytes.0 && !same_scene.0 && changed.0);
    assert!(first.1 == same_bytes.1 && first.1 == same_scene.1 && first.1 != changed.1);
}

/// Criteria 5 and 6: after each change of a list of changes, the pack of a build with the
/// folder has the bytes of a build from nothing. A scene that is no longer named is no
/// longer in the pack.
#[test]
fn req_scene_030_after_any_changes_the_pack_is_the_one_of_a_build_build_from_nothing() {
    let project = Project::new("scene_030_sequence");
    let (game, more) = (registry(), registry_with_more_health());
    let mut built = Vec::new();
    let mut build = |names: &[&str], registry: &ComponentRegistry, when: &str| {
        built.push(project.build_checked(names, registry, when));
    };

    build(&LEVELS, &game, "the first build");
    project.set(ONE, "Health", json!({ "current": 1 }));
    build(&LEVELS, &game, "one changed");
    build(&[ONE, THREE], &game, "two is no longer named");
    project.set(TREE, "Health", json!({ "current": 2 }));
    build(
        &[ONE, THREE],
        &game,
        "the tree changed while two was not named",
    );
    build(&LEVELS, &game, "two is named again");
    // The grove no longer uses the tree, so the tree is no longer a source of two.
    project.change(GROVE, |scene| drop(scene.entities.remove(0)));
    build(&LEVELS, &game, "the grove lost the tree");
    project.set(TREE, "Health", json!({ "current": 3 }));
    build(&LEVELS, &more, "the tree and a type changed");
    project.set(ONE, "Health", json!({ "current": 80 }));
    build(&LEVELS, &game, "one and the type are as at first");

    let expected: [&[&str]; 8] = [&LEVELS, &[ONE], &[], &[ONE], &[TWO], &[TWO], &[ONE], &[ONE]];
    assert_eq!(built, expected);
}

/// Criterion 6: a scene that is no longer in the list of names is no longer in the pack,
/// though the folder still has it.
#[test]
fn req_scene_030_a_scene_that_is_no_longer_named_is_not_in_the_pack() {
    let project = Project::new("scene_030_no_longer_named");
    project.build(&LEVELS, &registry());

    let built = project.build(&[ONE, THREE], &registry());

    assert_eq!(built.built(), [""; 0]);
    let names: Vec<&str> = built
        .report
        .scenes
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, [ONE, THREE]);
    let pack = ScenePack::open_bytes(built.pack, &built.index, &registry()).expect("opens");
    assert!(pack.scene(ONE).is_ok());
    let gone = pack.scene(TWO);
    assert!(
        matches!(gone, Err(PackedSceneError::Read { .. })),
        "{gone:?}"
    );
}

/// Criterion 7: a setting builds every scene, also the ones that the folder has. The pack
/// is the same, and the folder is good for the next build.
#[test]
fn req_scene_030_a_setting_builds_every_scene() {
    let project = Project::new("scene_030_every_scene");
    let first = project.build(&LEVELS, &registry());
    let mut every_scene = project.settings();
    every_scene.build_every_scene = true;

    let all = project.build_with(&LEVELS, &registry(), every_scene);
    let all = all.expect("the pack is built");
    let after = project.build(&LEVELS, &registry());

    assert_eq!(all.built(), LEVELS);
    all.assert_same_as(&first, "every scene built again");
    assert_eq!(after.built(), [""; 0]);
}

/// Criterion 8: deleting the folder costs time and changes no result. Neither does a file
/// of the folder that is cut short, is of another scene, is not a record, or is missing.
#[test]
fn req_scene_030_a_folder_that_is_deleted_or_damaged_changes_no_result() {
    let project = Project::new("scene_030_folder");
    let first = project.build(&LEVELS, &registry());
    let mut built = Vec::new();
    let mut build = |when: &str| {
        let next = project.build(&LEVELS, &registry());
        next.assert_same_as(&first, when);
        built.push(next.built().len());
    };

    fs::remove_dir_all(&project.kept).expect("the folder is deleted");
    build("the folder was deleted");
    for bytes in project.kept_files("bin") {
        let whole = fs::read(&bytes).expect("the bytes are read");
        fs::write(&bytes, &whole[..whole.len() / 2]).expect("the bytes are cut short");
    }
    build("the bytes were cut short");
    // Bytes that are a runtime scene, and not the one of the record.
    let bytes = project.kept_files("bin");
    let (one, other) = (fs::read(&bytes[0]), fs::read(&bytes[1]));
    fs::write(&bytes[0], other.expect("read")).expect("the bytes of another scene");
    fs::write(&bytes[1], one.expect("read")).expect("the bytes of another scene");
    build("the bytes of two scenes were changed for each other");
    let records = project.kept_files("json");
    fs::write(&records[0], "this is no record").expect("the record is damaged");
    fs::remove_file(&records[1]).expect("the record is removed");
    build("a record was damaged and one was removed");
    build("nothing changed");

    assert_eq!(built, [3, 3, 2, 2, 0]);
}

/// A build that keeps too much shows an old world. A source that is gone is an error of
/// the scenes that use it, also when the folder has them, and nothing is written.
#[test]
fn req_scene_030_a_source_that_is_gone_is_an_error_though_the_scene_was_kept() {
    let project = Project::new("scene_030_source_gone");
    project.build(&LEVELS, &registry());
    let tree = project.scenes.lock().expect("the scenes").remove(TREE);

    let failed = project.build_with(&LEVELS, &registry(), project.settings());
    let Err(ScenePackError::Scene { scene, error }) = failed else {
        panic!("the pack was built without the tree");
    };
    assert_eq!(scene, ONE);
    assert!(matches!(error, SceneError::Instance { .. }), "{error:?}");

    let mut scenes = project.scenes.lock().expect("the scenes");
    scenes.insert(TREE.to_owned(), tree.expect("the tree was there"));
    drop(scenes);
    assert_eq!(
        project.build_checked(&LEVELS, &registry(), "the tree is back"),
        [""; 0]
    );
}

/// The middle of the times of some runs, in milliseconds.
fn middle_ms(runs: usize, mut run: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let start = std::time::Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[runs / 2]
}

/// How long a build takes that keeps its scene, against one that builds it. It sets no
/// limit. Run it with
/// `cargo test --release -p vibe-engine --test scene_build_kept -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn req_scene_030_time_of_a_build_that_keeps_its_scene() {
    let project = Project::new("scene_030_time");
    let folder = project.kept.with_extension("scenes");
    fs::create_dir_all(&folder).expect("the folder of the scenes is made");
    let file = folder.join("large.vscene");
    let name = file.to_str().expect("text");
    let entities = (1..=2000).map(|number| {
        let body = with(entity(number, "Crate"), "RigidBody", json!("Dynamic"));
        with(body, "Health", json!({ "current": number }))
    });
    let large = scene("Large", entities.collect());
    fs::write(&file, large.to_json().expect("written")).expect("the scene file is written");
    let build = |settings: ScenePackSettings| {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let files = SceneSources::files();
        let built = build_scene_pack(
            &[name],
            &files,
            &registry(),
            settings,
            &mut pack,
            &mut index,
        );
        built.expect("the pack is built").scenes[0].built
    };
    let mut every_scene = project.settings();
    every_scene.build_every_scene = true;

    let from_nothing = middle_ms(5, || assert!(build(ScenePackSettings::default())));
    let built = middle_ms(5, || assert!(build(every_scene.clone())));
    let kept = middle_ms(5, || assert!(!build(project.settings())));
    fs::remove_dir_all(&folder).expect("the folder of the scenes is removed");

    println!(
        "one scene file of 2000 entities, read, built and written into a pack: without a \
         folder {from_nothing:.2} ms, built and kept {built:.2} ms, kept {kept:.2} ms"
    );
}
