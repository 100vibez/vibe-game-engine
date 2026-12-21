//! REQ-DEMO-010 c1. Bound the height of the feet, not the top of the capsule.
use super::*;
use vibe_engine::prelude::*;

fn block(e: &EntityData) -> (Vec3, Vec3) {
    let half = &e.components["Collider"].0["shape"]["Box"]["half_extents"];
    for axis in 0..3 {
        assert_eq!(half[axis], 0.5);
    }
    assert_eq!(e.transform.rotation, Quat::IDENTITY);
    (e.transform.position, e.transform.scale * 0.5)
}

fn launch(scene: &SceneDocument) -> (f32, f32) {
    let player = scene.find_entity_by_name("Player").expect("player");
    let parts = &player.components;
    for name in ["Player", "CharacterController"] {
        assert!(parts[name].0.as_object().expect("defaults").is_empty());
    }
    let capsule = &parts["Collider"].0["shape"]["Capsule"];
    let radius = capsule["radius"].as_f64().expect("radius") as f32;
    let foot = capsule["half_height"].as_f64().expect("height") as f32 + radius;
    let controller = CharacterController::default();
    let centre = foot + controller.skin + controller.jump_height + controller.max_step_height;
    let demo = vibe_demo::Player::default();
    // Allow a whole second at full speed on a jump to equal or higher ground.
    assert!(2. * (2. * controller.jump_height / 9.81).sqrt() + 1. / 60. < 1.);
    (
        centre - foot,
        demo.walk_speed + demo.reach + 2. * (radius + controller.skin),
    )
}

#[test]
fn req_demo_010_one_box_cannot_reach_the_step_or_the_lift() {
    let scene = level(LEVELS[3]);
    let named = |name| scene.find_entity_by_name(name).expect("Tower piece");
    let (floor, size) = block(named("LowerCourt"));
    let top = floor.y + size.y;
    let (rise, reach) = launch(&scene);
    let mut tallest = 0_f32;
    let mut boxes = 0;
    for e in &scene.entities {
        if !e.components.contains_key("Collider") || e.name == "Player" {
            continue;
        }
        let parent = scene
            .entities
            .iter()
            .find(|p| Some(p.id) == e.parent)
            .expect("group");
        assert!(parent.parent.is_none());
        assert_eq!(parent.transform.to_matrix(), Mat4::IDENTITY);
        let (p, half) = block(e);
        if e.components.contains_key("Pickup") {
            boxes += 1;
            assert!((p.y - half.y - top).abs() < 0.02);
            tallest = tallest.max(2. * half.max_element());
        }
    }
    assert_eq!(boxes, 5);
    let ceiling = top + tallest + rise;
    for e in scene
        .entities
        .iter()
        .filter(|e| e.components.contains_key("Collider"))
    {
        if !e.components.contains_key("Pickup")
            && !matches!(e.name.as_str(), "Player" | "LowerCourt")
        {
            let (p, half) = block(e);
            assert!(p.y + half.y > ceiling, "{} offers a foothold", e.name);
        }
    }
    check_route(&scene, ceiling, floor.z - size.z - reach);
}

// Both inequalities are affine along each straight leg, so their extrema
// over every launch position (including the return trip) occur at stops.
fn check_route(scene: &SceneDocument, ceiling: f32, limit: f32) {
    let route = scene.find_entity_by_name("Route").expect("route");
    assert_eq!(route.transform.to_matrix(), Mat4::IDENTITY);
    let lift = scene.find_entity_by_name("Lift").expect("lift");
    let (_, half) = block(lift);
    let stops = scene.entities.iter().filter(|e| e.parent == Some(route.id));
    for stop in stops {
        let p = stop.transform.position;
        assert!(
            p.y + half.y > ceiling && p.z + half.z < limit,
            "{}",
            stop.name
        );
    }
}

#[test]
fn req_demo_009_the_lift_has_a_walkable_deck_and_an_ordered_route() {
    let scene = level(LEVELS[3]);
    let platforms: Vec<_> = scene
        .entities
        .iter()
        .filter(|e| e.components.contains_key("MovingPlatform"))
        .collect();
    assert_eq!(platforms.len(), 1);
    let lift = platforms[0];
    assert_eq!(lift.name, "Lift");
    assert_eq!(lift.components["RigidBody"].0, "KinematicPositionBased");
    assert_ne!(lift.components["Collider"].0["sensor"], true);
    let (initial, half) = block(lift);
    assert_eq!(half, Vec3::new(1.5, 0.12, 1.5));
    let data = &lift.components["MovingPlatform"].0;
    let speed = data["speed"].as_f64().expect("speed");
    assert!(speed > 0. && speed <= 1.);
    assert!(data["wait"].as_f64().expect("wait") >= 0.);
    let route = scene
        .entities
        .iter()
        .find(|e| data["stops"] == e.id.to_string())
        .expect("route");
    assert_eq!(route.name, "Route");
    assert_eq!(route.parent, lift.parent);
    let stops: Vec<_> = scene
        .entities
        .iter()
        .filter(|e| e.parent == Some(route.id))
        .collect();
    assert_eq!(
        stops.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["Board", "Crown", "Landing"]
    );
    assert_eq!(initial, stops[0].transform.position);
    for pair in stops.windows(2) {
        assert!(
            pair[0]
                .transform
                .position
                .distance(pair[1].transform.position)
                > 0.
        );
    }
}
