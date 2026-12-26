use vibe_core::ecs::World;
use vibe_core::Transform;
use vibe_renderer::PointLight;
use vibe_scene::EntityRef;

use super::*;

/// Entities by number, in the order of the numbers.
fn entities() -> [Entity; 12] {
    let mut world = World::new();
    std::array::from_fn(|_| world.spawn_empty())
}

fn ball(entity: Entity, place: Vec3, size: f32) -> Body {
    Body {
        entity,
        to_world: Mat4::from_translation(place) * Mat4::from_scale(Vec3::splat(size)),
        low: Vec3::splat(-0.5),
        high: Vec3::splat(0.5),
    }
}

fn lamp(entity: Entity, place: Vec3) -> Lamp {
    Lamp {
        entity,
        lit: true,
        family: Vec::new(),
        place,
        radius: 0.0,
    }
}

/// All judged for the first time.
fn judged(bodies: &[Body], lamps: &[Lamp], said: &[(Entity, Said)]) -> Pairs {
    let said = said.iter().copied().collect();
    bodies_of_lamps((bodies, lamps), &said, &Pairs::new(), |_| true)
}

#[test]
fn req_rnd_102_the_word_of_the_author_wins() {
    let e = entities();
    let lamps = [lamp(e[0], Vec3::ZERO), lamp(e[1], Vec3::X * 9.0)];
    let bodies = [ball(e[2], Vec3::ZERO, 0.1), ball(e[3], Vec3::ZERO, 0.1)];
    let said = [(e[2], Said::OwnLight), (e[3], Said::BodyOf(e[1]))];
    let found = judged(&bodies, &lamps, &said);
    assert_eq!(found, Pairs::from([(e[3], (e[1], Why::Author))]));
    // A lamp with a body from the author takes no other by itself.
    let found = judged(&bodies, &lamps[..1], &[(e[3], Said::BodyOf(e[0]))]);
    assert_eq!(found, Pairs::from([(e[3], (e[0], Why::Author))]));
}

/// Too large and too far for nearness.
#[test]
fn req_rnd_102_the_tree_joins_a_lamp_and_its_body() {
    let e = entities();
    let body = [ball(e[1], Vec3::ZERO, 0.7)];
    let mut light = lamp(e[0], Vec3::Y * 0.72);
    assert!(judged(&body, &[light.clone()], &[]).is_empty());
    light.family = vec![e[1]];
    let found = judged(&body, &[light], &[]);
    assert_eq!(found, Pairs::from([(e[1], (e[0], Why::Tree))]));
}

/// A room is a parent too.
#[test]
fn req_rnd_102_a_screen_across_the_room_is_no_body_of_its_lamp() {
    let e = entities();
    let mut light = lamp(e[0], Vec3::ZERO);
    light.family = vec![e[1]];
    assert!(judged(&[ball(e[1], Vec3::X * 4.0, 1.0)], &[light], &[]).is_empty());
}

#[test]
fn req_rnd_102_nearness_takes_one_small_near_body() {
    let e = entities();
    let light = [lamp(e[0], Vec3::ZERO)];
    let bodies = [
        ball(e[1], Vec3::Y * 0.3, 0.1),
        ball(e[2], Vec3::Y * 0.2, 0.1),
        ball(e[3], Vec3::ZERO, 0.7),
    ];
    let found = judged(&bodies, &light, &[]);
    assert_eq!(found, Pairs::from([(e[2], (e[0], Why::Nearness))]));
    // 0.45 m from its surface.
    assert!(judged(&[ball(e[1], Vec3::Y * 0.5, 0.1)], &light, &[]).is_empty());
}

#[test]
fn req_rnd_102_a_large_lamp_has_a_large_body() {
    let e = entities();
    let mut light = lamp(e[0], Vec3::ZERO);
    let body = [ball(e[1], Vec3::Y * 0.9, 1.0)];
    assert!(judged(&body, &[light.clone()], &[]).is_empty());
    light.radius = 0.5;
    let found = judged(&body, &[light], &[]);
    assert_eq!(found, Pairs::from([(e[1], (e[0], Why::Nearness))]));
}

/// The bodies that a lamp stands for in a frame with these lamps and bodies.
fn frame(memory: &mut LampBodies, lamps: &[Lamp], bodies: &[Body]) -> HashSet<Entity> {
    let glow = Glow {
        lamps: lamps.to_vec(),
        ..Glow::default()
    };
    let glows = bodies.iter().map(|body| body.entity).collect();
    memory.judge(&glow, &glows, || bodies.to_vec())
}

#[test]
fn req_rnd_102_a_torch_carried_past_a_button_does_not_take_its_light() {
    let e = entities();
    let button = [ball(e[1], Vec3::ZERO, 0.1)];
    let mut memory = LampBodies::default();
    let mut torch = lamp(e[0], Vec3::X * 5.0);
    assert!(frame(&mut memory, &[torch.clone()], &button).is_empty());
    torch.place = Vec3::X * 0.1;
    assert!(frame(&mut memory, &[torch.clone()], &button).is_empty());
    // Not either when something else appears meanwhile.
    let more = [button[0].clone(), ball(e[2], Vec3::Y * 9.0, 0.1)];
    assert!(frame(&mut memory, &[torch.clone()], &more).is_empty());
    // An author who puts it there means it.
    memory.set_edited(true);
    let found = frame(&mut memory, &[torch.clone()], &more);
    assert_eq!(found, HashSet::from([e[1]]));
    // And a lamp that is carried away keeps its body.
    memory.set_edited(false);
    torch.place = Vec3::X * 7.0;
    assert_eq!(frame(&mut memory, &[torch], &more), HashSet::from([e[1]]));
}

#[test]
fn req_rnd_102_a_body_lights_by_itself_while_its_lamp_is_off() {
    let e = entities();
    let bulb = [ball(e[1], Vec3::ZERO, 0.1)];
    let mut memory = LampBodies::default();
    let mut light = lamp(e[0], Vec3::ZERO);
    for lit in [true, false, true] {
        light.lit = lit;
        let found = frame(&mut memory, &[light.clone()], &bulb);
        assert_eq!(found.contains(&e[1]), lit);
        assert!(memory.all().all(|(_, lamp)| lamp.is_some()));
    }
}

#[test]
fn req_rnd_102_the_world_says_which_lamps_there_are_and_who_is_beside_them() {
    let mut world = World::new();
    let at = || Transform::default();
    let [group, above] = [(); 2].map(|()| world.spawn(at()));
    let light = || PointLight::new(Vec3::ONE, 10.0);
    let first = world.spawn((at(), light()));
    let bulb = world.spawn(at());
    let wire = world.spawn(at());
    for (child, parent) in [(group, above), (first, group), (bulb, group), (wire, first)] {
        world.set_parent(child, parent).expect("no circle");
    }
    let mark = |lamp| GlowOfLamp { lamp };
    let id = uuid::Uuid::new_v4();
    world.insert(bulb, mark(Some(EntityRef::new(id, first))));
    world.insert(wire, mark(None));

    let glow = read(&mut world);
    assert_eq!(glow.lamps.len(), 1);
    assert!(glow.lamps[0].lit);
    let family: HashSet<Entity> = glow.lamps[0].family.iter().copied().collect();
    assert_eq!(family, HashSet::from([group, above, bulb, wire]));
    assert_eq!(glow.said[&bulb], Said::BodyOf(first));
    assert_eq!(glow.said[&wire], Said::OwnLight);

    // Two lamps below one parent: nobody can say whose the bulb is.
    let mut off = light();
    off.intensity = 0.0;
    let second = world.spawn((at(), off));
    world.set_parent(second, group).expect("no circle");
    let glow = read(&mut world);
    let lamp = |entity| glow.lamps.iter().find(|lamp| lamp.entity == entity);
    assert!(!lamp(second).expect("a lamp that is off is one").lit);
    assert!(!lamp(first).expect("a lamp").family.contains(&bulb));
}
