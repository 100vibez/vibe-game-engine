//! Authored connections, geometry and lighting in the Archive.

use super::{level, AssetRoot, EntityData, SceneDocument, LEVELS, PROJECT_FOLDER};
use vibe_engine::math::Vec3;

fn part<'a>(scene: &'a SceneDocument, name: &str) -> &'a EntityData {
    scene
        .find_entity_by_name(name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

#[test]
fn req_demo_014_the_powered_pieces_name_the_switch_and_keep_their_lights() {
    let scene = level(LEVELS[2]);
    let lever = part(&scene, "Lever");
    assert!(lever.has_component("Lever") && lever.has_component("Collider"));
    let expected = lever.id.to_string();
    let mut doors = 0;
    for entity in &scene.entities {
        if let Some(door) = entity.get_component("PoweredDoor") {
            doors += 1;
            assert_eq!(door.0["lever"], expected);
            assert!(entity.has_component("Door"));
        }
        if let Some(lamp) = entity.get_component("PoweredLight") {
            assert_eq!(lamp.0["lever"], expected);
            assert!(lamp.0["delay"].as_f64().expect("delay") > 0.);
            assert_ne!(
                entity.has_component("PointLight"),
                entity.has_component("SpotLight")
            );
        }
    }
    assert_eq!(doors, 1);
}

#[test]
fn req_demo_016_shelves_stone_and_probes_cover_both_rooms() {
    let scene = level(LEVELS[2]);
    let floor = part(&scene, "ArchiveFloor");
    let stone = &floor.components["Material"].0["base_color_texture"];
    assert!(stone
        .as_str()
        .expect("stone")
        .contains("/sandstone_blocks_08/"));
    let volume = part(&scene, "ArchiveProbes");
    let half = volume.components["ProbeVolume"].0["half_size"]
        .as_array()
        .expect("probe bounds");
    let radius = Vec3::from_array(std::array::from_fn(|i| {
        half[i].as_f64().expect("metres") as f32
    }));
    for (near, far) in [(-17.5, -27.), (-27., -36.)] {
        let shelves = scene.entities.iter().filter(|e| {
            let z = e.transform.position.z;
            z < near
                && z > far
                && e.get_component("Mesh").is_some_and(|mesh| {
                    mesh.0["source"]["Asset"]
                        .as_str()
                        .is_some_and(|s| s.contains("/wooden_bookshelf_worn/"))
                })
        });
        assert!(shelves.count() >= 2);
        check_coverage(floor, volume, radius, [near, far]);
    }
}

fn check_coverage(floor: &EntityData, volume: &EntityData, radius: Vec3, ends: [f32; 2]) {
    for z in ends {
        for x in [-5., 5.] {
            let corner = Vec3::new(x, 0., z);
            let d = (corner - floor.transform.position).abs();
            assert!(d.cmple(floor.transform.scale * 0.5).all());
            for y in [0., 5.] {
                let p = Vec3::new(x, y, z);
                assert!((p - volume.transform.position).abs().cmple(radius).all());
            }
        }
    }
}

fn solid(scene: &SceneDocument, name: &str, centre: Vec3, size: Vec3) {
    let entity = part(scene, name);
    assert_eq!(entity.transform.position, centre);
    assert_eq!(entity.transform.rotation, vibe_engine::math::Quat::IDENTITY);
    let shape = &entity.components["Collider"].0["shape"]["Box"]["half_extents"];
    let half = Vec3::from_array(std::array::from_fn(|i| {
        shape[i].as_f64().expect("extent") as f32
    }));
    assert_eq!(2. * half * entity.transform.scale, size);
    assert_ne!(entity.components["Collider"].0["sensor"], true);
}

/// The path of the scene that an exit names by its identity.
fn next_level(exit: &EntityData) -> String {
    let name = &exit.components["LevelExit"].0["scene"];
    let name = name.as_str().expect("a name");
    assert!(name.starts_with("asset://guid/"), "{name}");
    let path = AssetRoot::new(PROJECT_FOLDER).path_of(name);
    path.expect("the next level").as_str().to_owned()
}

#[test]
fn req_demo_016_the_exit_is_behind_the_powered_door() {
    let scene = level(LEVELS[2]);
    let start = level(LEVELS[0]);
    assert_eq!(
        next_level(part(&start, "Exit")),
        "Content/Scenes/Archive.vscene"
    );
    let exit = part(&scene, "Exit");
    assert_eq!(next_level(exit), "Content/Scenes/Tower.vscene");
    assert_eq!(exit.transform.position, Vec3::new(0., 1.5, -38.5));
    assert_eq!(exit.transform.scale, Vec3::new(3., 3., 1.5));
    assert!(part(&scene, "PowerDoor").has_component("PoweredDoor"));
    solid(
        &scene,
        "PowerDoor",
        Vec3::new(0., 2., -36.),
        Vec3::new(3., 4., 0.5),
    );
    solid(
        &scene,
        "PowerDoorLintel",
        Vec3::new(0., 4.5, -36.),
        Vec3::new(3., 1., 0.5),
    );
    enclosure(&scene);
}

fn enclosure(scene: &SceneDocument) {
    for (side, s) in [("Left", -1.), ("Right", 1.)] {
        solid(
            scene,
            &format!("PowerDoor{side}"),
            Vec3::new(3.25 * s, 2.5, -36.),
            Vec3::new(3.5, 5., 0.5),
        );
        solid(
            scene,
            &format!("Stacks{side}"),
            Vec3::new(5.25 * s, 2.5, -29.),
            Vec3::new(0.5, 5., 23.),
        );
    }
    solid(
        scene,
        "ArchiveEnd",
        Vec3::new(0., 2.5, -40.25),
        Vec3::new(10., 5., 0.5),
    );
    for (name, y) in [("ArchiveFloor", -0.25), ("ArchiveRoof", 5.25)] {
        solid(
            scene,
            name,
            Vec3::new(0., y, if y < 0. { -23. } else { -22.75 }),
            Vec3::new(11., 0.5, if y < 0. { 35. } else { 35.5 }),
        );
    }
}

#[test]
fn req_demo_016_lamps_follow_the_route_and_exceed_the_shadow_budget() {
    let scene = level(LEVELS[2]);
    let route = part(&scene, "Route");
    assert_eq!(route.parent, Some(part(&scene, "Gameplay").id));
    let points: Vec<_> = scene
        .entities
        .iter()
        .filter(|e| e.parent == Some(route.id))
        .map(|e| e.transform.position)
        .collect();
    // The route is straight along -Z. Projection gives distance from the switch.
    assert_eq!(
        points,
        [
            Vec3::new(0., 0., -20.6),
            Vec3::new(0., 0., -27.),
            Vec3::new(0., 0., -38.5)
        ]
    );
    let mut order = Vec::new();
    let mut kinds = [[0; 2]; 2];
    for e in &scene.entities {
        let Some(lamp) = e.get_component("PoweredLight") else {
            continue;
        };
        let z = e.transform.position.z;
        assert!(z < points[0].z && z > points[2].z);
        let spot = usize::from(e.has_component("SpotLight"));
        let light = &e.components[["PointLight", "SpotLight"][spot]].0;
        assert_eq!(light["cast_shadows"], true);
        kinds[usize::from(z < points[1].z)][spot] += 1;
        let delay = lamp.0["delay"].as_f64().expect("seconds") as f32;
        order.push((points[0].z - z, (delay * 60.).ceil() as u32));
    }
    for [point, spot] in kinds {
        assert!(point > 0 && spot > 0);
    }
    assert!(
        kinds
            .iter()
            .map(|[points, spots]| 6 * points + spots)
            .sum::<usize>()
            > 24
    );
    order.sort_by_key(|row| row.1);
    for pair in order.windows(2) {
        assert!(pair[0].0 <= pair[1].0 && pair[0].1 + 3 <= pair[1].1);
    }
}
