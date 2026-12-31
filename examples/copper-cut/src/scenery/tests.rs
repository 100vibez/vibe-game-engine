use std::path::PathBuf;

use serde_json::json;
use vibe_engine::renderer::BodyShade;

use super::*;

/// Kits that are not on a disk.
fn no_kits() -> Kits {
    Kits {
        folder: PathBuf::from("nowhere"),
        tier: "mid".to_owned(),
        route: None,
    }
}

#[test]
fn the_scenery_of_a_route_is_from_its_folder_and_the_car_from_the_kits() {
    let folder = std::env::temp_dir().join(format!("copper-route-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let manifest = json!({"parts": [{
        "id": "fern-1", "kit": "plants", "archive": "weir.zip",
        "files": {"low": "fern-low.glb", "mid": "fern.glb"},
        "translation": [1, 2, 3], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
    }]});
    std::fs::write(folder.join(MANIFEST), manifest.to_string()).expect("a manifest");
    let kits = Kits {
        route: Some(folder.clone()),
        ..no_kits()
    };
    let pieces = pieces(&kits);
    let lamp = place_lamp(&mut World::new(), &kits);
    std::fs::remove_dir_all(&folder).expect("the folder goes");
    let file = folder.join("weir/fern.glb");
    assert_eq!(
        pieces.expect("the list is whole")[0].file,
        file.to_string_lossy()
    );
    assert_eq!(lamp, Ok(()), "a route has no house with a lamp");
    assert_eq!(kits.folder(), no_kits().folder());
}

#[test]
fn an_entry_of_the_manifest_gives_the_file_of_the_tier_at_its_place() {
    let entry = json!({
        "id": "house-house", "kit": "house", "archive": "house-2-shared.zip",
        "files": {"low": "low/house.glb", "mid": "mid/house.glb"},
        "translation": [1.0, 2.0, 3.0], "rotation": [0.0, 1.0, 0.0, 0.0], "scale": [1.0, 1.0, 2.0],
    });
    let piece = piece(&no_kits(), &entry).expect("the entry is whole");
    assert_eq!(piece.file, "house-2/mid/house.glb");
    assert_eq!(piece.kit, "house");
    assert_eq!(piece.place.position, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(piece.place.scale, Vec3::new(1.0, 1.0, 2.0));
    assert!((piece.place.rotation * Vec3::Z).abs_diff_eq(Vec3::NEG_Z, 1.0e-6));
}

#[test]
fn a_colour_factor_is_put_on_the_entity_and_an_entry_without_one_is_as_before() {
    let entry = json!({
        "id": "tree-1", "kit": "trees", "archive": "weir.zip",
        "files": {"low": "tree.glb", "mid": "tree.glb"},
        "translation": [1, 2, 3], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
    });
    let with = |factor: Value| {
        let mut entry = entry.clone();
        entry["colourFactor"] = factor;
        piece(&no_kits(), &entry)
    };
    let plain = piece(&no_kits(), &entry).expect("an entry without the key");
    let tinted = with(json!([0.92, 1.0, 0.85])).expect("an entry with the key");
    assert_eq!(plain.file, tinted.file);
    assert_eq!(plain.place.position, tinted.place.position);

    let mut world = World::new();
    place(&mut world, vec![plain, tinted]);
    let mut placed = world.query::<(&Transform, Option<&Tint>)>();
    let mut colours: Vec<Option<Vec3>> = placed
        .iter(&world)
        .map(|(_, tint)| tint.map(|tint| tint.color))
        .collect();
    colours.sort_by_key(Option::is_some);
    assert_eq!(colours, [None, Some(Vec3::new(0.92, 1.0, 0.85))]);

    for wrong in [json!([1, 1]), json!([1, -0.1, 1]), json!("red")] {
        let error = with(wrong).expect_err("not a colour factor");
        assert!(error.contains("tree-1"), "{error}");
    }
}

#[test]
fn a_tree_behind_the_first_line_is_drawn_with_its_light_model() {
    let file = |right: f64| {
        let entry = json!({
            "id": "tree", "kit": "chestnut", "archive": "chestnut-3-shared.zip",
            "files": {"low": "low/tree.glb", "mid": "mid/tree.glb"}, "surveyRight": right,
            "translation": [0, 0, 0], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
        });
        piece(&no_kits(), &entry).expect("the entry is whole").file
    };
    assert_eq!(file(-7.5), "chestnut-3/mid/tree.glb");
    assert_eq!(file(10.4), "chestnut-3/low/tree.glb");
    assert_eq!(file(-15.0), "chestnut-3/low/tree.glb");
}

#[test]
fn the_tier_high_draws_the_scenery_in_mid_and_the_car_in_high() {
    let folder = std::env::temp_dir().join(format!("copper-kits-{}", std::process::id()));
    for kit in [
        "copper-shell-second/high",
        "copper-shell-second/mid",
        "cabin-4/mid",
    ] {
        std::fs::create_dir_all(folder.join(kit)).expect("a folder");
    }
    let tier = "high".to_owned();
    let kits = Kits {
        folder,
        tier,
        route: None,
    };
    assert_eq!(kits.tier_of("copper-shell-second"), "high");
    assert_eq!(kits.tier_of("cabin-4"), "mid");
    let files = json!({"low": "low/house.glb", "mid": "mid/house.glb"});
    assert_eq!(kits.file_of(&files, false), Some("mid/house.glb"));
    assert_eq!(kits.file_of(&files, true), Some("low/house.glb"));
    std::fs::remove_dir_all(&kits.folder).expect("the folder goes");
    // A tier that is asked for by name has no stand-in.
    assert_eq!(
        no_kits().file_of(&json!({"low": "low/wall.glb"}), false),
        None
    );
}

#[test]
fn an_entry_without_a_file_for_the_tier_is_named() {
    let entry = json!({"id": "wall-1", "archive": "wall.zip", "files": {"low": "low/wall.glb"}});
    let error = piece(&no_kits(), &entry).expect_err("there is no file for the tier");
    assert!(error.contains("wall-1") && error.contains("mid"), "{error}");
}

#[test]
fn an_eye_looks_at_its_aim_and_the_nose_of_its_car_is_the_last_column() {
    let value = json!({
        "eye": [0.0, 1.0, 0.0], "aim": [5.0, 1.0, 0.0], "fov": 40.0, "root": [0.0, 0.0, 0.0],
        "axes": [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
    });
    let eye = eye(&value).expect("the eye is whole");
    assert!((eye.camera.rotation * Vec3::NEG_Z).abs_diff_eq(Vec3::X, 1.0e-6));
    assert!((eye.car.rotation * Vec3::Z).abs_diff_eq(Vec3::X, 1.0e-6));
}

/// Where a point of a part goes when the car has a pose. The part rests at (0, 1, 0).
fn moved(moves: Moves, axis: Vec3, pose: CarPose, point: Vec3) -> Vec3 {
    let rest = Vec3::Y;
    let place = posed(&CarPart { moves, rest, axis }, &pose);
    place.position + place.rotation * point - Vec3::Y
}

#[test]
fn a_carrier_goes_up_and_only_the_front_ones_steer_to_the_left() {
    let pose = CarPose {
        travel: [0.05; 4],
        steer: 0.3,
        ..CarPose::default()
    };
    // The nose is along +Z and the left of the car along +X.
    let front = moved(Moves::Carrier(0), Vec3::Y, pose, Vec3::Z);
    assert!(front.x > 0.2 && (front.y - 0.05).abs() < 1.0e-6, "{front}");
    let rear = moved(Moves::Carrier(2), Vec3::Y, pose, Vec3::Z);
    assert!(rear.x.abs() < 1.0e-6, "{rear}");
}

#[test]
fn a_wheel_that_rolls_forward_takes_its_top_to_the_nose() {
    let pose = CarPose {
        rolled: [0.0, 0.2, 0.0, 0.0],
        ..CarPose::default()
    };
    let top = moved(Moves::Wheel(1), Vec3::X, pose, Vec3::Y);
    assert!(top.z > 0.1, "{top}");
}

#[test]
fn the_needle_goes_clockwise_for_the_driver_from_idle_to_the_end_of_the_dial() {
    let at = |rpm: f32| {
        let pose = CarPose {
            rpm,
            ..CarPose::default()
        };
        moved(Moves::Needle, Vec3::NEG_Z, pose, Vec3::Y)
    };
    // The driver looks along +Z, so that the left of the dial is at +X.
    assert!(at(0.0).x > 0.7 && at(DIAL_END).x < -0.7);
    assert!(at(DIAL_END / 2.0).x.abs() < 1.0e-6);
    assert_eq!(at(20_000.0), at(DIAL_END));
}

#[test]
fn a_turn_of_the_steering_wheel_to_the_left_takes_its_top_to_the_left() {
    let pose = CarPose {
        steering_wheel: 0.4,
        ..CarPose::default()
    };
    let top = moved(Moves::SteeringWheel, Vec3::NEG_Z, pose, Vec3::Y);
    assert!(top.x > 0.3, "{top}");
}

#[test]
fn the_hands_stay_on_the_wheel_and_the_elbows_are_those_of_the_maker_of_the_cabin() {
    // The numbers of the fourth cabin, and the elbows that its own script finds.
    let hub = Vec3::new(0.36, 0.725, 0.42);
    let left = Arm {
        shoulder: Vec3::new(0.55, 0.845, -0.12),
        elbow: Vec3::new(0.46825, 0.63179, 0.09699),
        wrist: Vec3::new(0.50885, 0.6854, 0.3641),
        hub,
        axis: Vec3::NEG_Z,
    };
    for (degrees, elbow, wrist) in [
        // To the right, straight on, and to the left for the driver.
        (-44.0_f32, [0.45012, 0.67255, 0.12395], [0.49458, 0.79991]),
        (0.0, [0.46825, 0.63179, 0.09699], [0.50885, 0.6854]),
        (44.0, [0.45374, 0.63271, 0.09188], [0.43957, 0.59311]),
    ] {
        let [upper, fore] = left.turned(degrees.to_radians());
        let end = upper.position + upper.rotation * (left.elbow - left.shoulder);
        assert!(
            (end - Vec3::from(elbow)).length() < 1.0e-4,
            "{degrees}: {end}"
        );
        assert!((fore.position - end).length() < 1.0e-5);
        let hand = fore.position + fore.rotation * (left.wrist - left.elbow);
        let wanted = Vec3::new(wrist[0], wrist[1], 0.3641);
        assert!((hand - wanted).length() < 1.0e-4, "{degrees}: {hand}");
    }
}

#[test]
fn only_the_parts_of_the_view_are_drawn() {
    let mut world = World::new();
    let body = world.spawn((CarView::Outside,));
    let cabin = world.spawn((CarView::Seat,));
    for (view, seen) in [(CarView::Seat, cabin), (CarView::Outside, body)] {
        show_view(&mut world, view);
        world.apply_activation();
        for part in [body, cabin] {
            assert_eq!(world.is_active(part), part == seen, "{view:?}");
        }
    }
}

#[test]
fn the_car_takes_the_light_of_the_sky_from_the_road_under_it() {
    let folder = std::env::temp_dir().join(format!("copper-shade-{}", std::process::id()));
    for kit in ["gear-1/mid", "cabin-4/mid", "copper-shell-second/mid"] {
        std::fs::create_dir_all(folder.join(kit)).expect("a folder");
        std::fs::write(folder.join(kit).join("parts.json"), "{}").expect("a list");
    }
    let kits = Kits {
        folder,
        ..no_kits()
    };
    let mut world = World::new();
    let car = place_car(&mut world, &kits);
    std::fs::remove_dir_all(&kits.folder).expect("the folder goes");
    let car = car.expect("the car is placed");
    let mut boxes = world.query::<(&Parent, &Transform, &BodyShade)>();
    let found: Vec<_> = boxes.iter(&world).collect();
    assert_eq!(found.len(), 1, "one box for the body");
    let (parent, place, shade) = found[0];
    assert_eq!(parent.0, car, "the box moves with the drawn car");
    assert_eq!(place.position, Vec3::ZERO);
    assert_eq!(place.rotation, Quat::IDENTITY);
    // From above the road up to the belt line, and inside of the skin.
    let low = shade.middle.y - shade.half_size.y;
    let high = shade.middle.y + shade.half_size.y;
    assert!(low > 0.05 && low < 0.15, "{low} m is no underside");
    assert!(high < 1.0, "{high} m is over the belt line");
}
