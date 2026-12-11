//! A scene that is inside itself is not spawned (REQ-SCENE-021).

use super::*;

/// A scene with one instance of each of the given paths.
fn with_instances_of(name: &str, paths: &[&str]) -> SceneDocument {
    let instances = paths.iter().enumerate().map(|(index, path)| {
        let number = 100 + u128::try_from(index).expect("a small number");
        entity(number, &format!("{name} {index}")).with_instance(*path)
    });
    let mut entities = vec![entity(99, name)];
    entities.extend(instances);
    scene(name, entities)
}

/// Spawns the scene of `path` and returns the chain of the refusal.
fn refused_chain<P: AsRef<str> + Clone>(
    scenes: Vec<(P, SceneDocument)>,
    path: &str,
) -> Vec<String> {
    let start = sources(scenes.clone()).read(path).expect("the scene");
    let mut world = world(scenes);
    let error = SceneSpawner::spawn(&mut world, &start).expect_err("the scene is refused");
    assert_eq!(count(&mut world), 0, "nothing is spawned");
    assert!(world
        .get_resource::<EntityIdMap>()
        .is_none_or(EntityIdMap::is_empty));
    match error {
        SceneError::SceneInItself { chain } => chain,
        other => panic!("expected a scene in itself, got {other}"),
    }
}

/// Criteria 1 and 3: a scene with an instance of itself.
#[test]
fn req_scene_021_a_scene_in_itself_is_not_spawned() {
    let scenes = vec![("a.scene.json", with_instances_of("A", &["a.scene.json"]))];
    let chain = refused_chain(scenes, "a.scene.json");
    assert_eq!(chain, ["a.scene.json", "a.scene.json"]);
}

/// Criteria 2 and 3: a chain of two and a chain of three. The error names the scenes in
/// order, and its text has them.
#[test]
fn req_scene_021_a_scene_in_itself_through_others_is_not_spawned() {
    let two = vec![
        ("a.scene.json", with_instances_of("A", &["b.scene.json"])),
        ("b.scene.json", with_instances_of("B", &["a.scene.json"])),
    ];
    let chain = refused_chain(two, "a.scene.json");
    assert_eq!(chain, ["b.scene.json", "a.scene.json", "b.scene.json"]);

    let three = vec![
        ("a.scene.json", with_instances_of("A", &["b.scene.json"])),
        ("b.scene.json", with_instances_of("B", &["c.scene.json"])),
        ("c.scene.json", with_instances_of("C", &["a.scene.json"])),
    ];
    let chain = refused_chain(three, "a.scene.json");
    let expected = [
        "b.scene.json",
        "c.scene.json",
        "a.scene.json",
        "b.scene.json",
    ];
    assert_eq!(chain, expected);
    let text = SceneError::SceneInItself { chain }.to_string();
    assert!(text.contains(&expected.join(" -> ")), "{text}");
}

/// The note of the requirement: two ways to write the path of one file are one scene.
#[test]
fn req_scene_021_a_path_written_in_another_way_is_the_same_scene() {
    let scenes = vec![(
        "levels/a.scene.json",
        with_instances_of("A", &["levels/../levels/./a.scene.json"]),
    )];
    let chain = refused_chain(scenes, "levels/a.scene.json");
    assert_eq!(chain, ["levels/a.scene.json", "levels/a.scene.json"]);
}

/// Criterion 4: a scene with two instances of one source, and a scene whose two sources
/// both have an instance of a third, are spawned.
#[test]
fn req_scene_021_using_a_scene_twice_is_not_a_cycle() {
    let twice = with_instances_of("Twice", &[TREE, TREE]);
    let mut first = world(vec![(TREE, tree())]);
    SceneSpawner::spawn(&mut first, &twice).expect("two instances of one source spawn");
    assert_eq!(count(&mut first), 3 + 2 * 2);

    let top = with_instances_of("Top", &["left.scene.json", "right.scene.json"]);
    let mut second = world(vec![
        (TREE, tree()),
        ("left.scene.json", with_instances_of("Left", &[TREE])),
        ("right.scene.json", with_instances_of("Right", &[TREE])),
    ]);
    SceneSpawner::spawn(&mut second, &top).expect("a source that two sources use spawns");
    assert_eq!(count(&mut second), 3 + 2 * (2 + 2));
}

/// Criterion 5: the check ends without a limit of depth. A chain of 200 scenes that ends
/// is spawned, and the same chain closed into a ring is refused.
#[test]
fn req_scene_021_the_check_does_not_depend_on_a_limit_of_depth() {
    let path = |index: usize| format!("{index}.scene.json");
    let chain_of = |last: Option<String>| -> Vec<(String, SceneDocument)> {
        let scene_at = |index: usize| {
            let next = if index < 199 {
                Some(path(index + 1))
            } else {
                last.clone()
            };
            let next: Vec<&str> = next.iter().map(String::as_str).collect();
            (path(index), with_instances_of("Link", &next))
        };
        (0..200).map(scene_at).collect()
    };
    let open = chain_of(None);
    let mut world = world(open.clone());
    SceneSpawner::spawn(&mut world, &open[0].1).expect("a long chain that ends spawns");
    assert_eq!(count(&mut world), 199 * 2 + 1);

    let ring = chain_of(Some(path(0)));
    let chain = refused_chain(ring, "0.scene.json");
    assert_eq!(chain.len(), 201);
}
