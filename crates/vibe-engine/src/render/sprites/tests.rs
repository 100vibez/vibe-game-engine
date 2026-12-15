//! REQ-RND-045: the order of the sprites and their draw calls.

use vibe_core::ecs::World;
use vibe_renderer::Sprite;

use super::*;

fn entities(count: usize) -> Vec<Entity> {
    let mut world = World::new();
    (0..count).map(|_| world.spawn(())).collect()
}

fn sprite(entity: Entity, place: Vec3) -> SpriteToDraw {
    let place = Mat4::from_translation(place);
    SpriteToDraw {
        entity,
        row: SpriteRow::new(&Sprite::default(), &place).expect("a valid sprite"),
        picture: None,
    }
}

// REQ-RND-045, criterion 1
#[test]
fn req_rnd_045_sprites_are_sorted_from_far_to_near_and_then_by_entity() {
    let [a, b, c, d] = entities(4)[..] else {
        panic!("four entities");
    };
    let at = |z| Vec3::new(0.0, 0.0, z);
    let sprites = [
        sprite(d, at(1.0)),
        sprite(b, at(0.0)),
        sprite(a, at(0.0)),
        sprite(c, at(-3.0)),
    ];
    // The camera looks along -Z from +Z.
    let view = Mat4::from_translation(Vec3::new(0.0, 0.0, -10.0));
    assert_eq!(order_of(&sprites, &view), [3, 2, 1, 0]);
    // From the other side, the far ones are the near ones. Equal depths stay by entity.
    let behind = Mat4::from_rotation_y(std::f32::consts::PI);
    assert_eq!(order_of(&sprites, &behind), [0, 2, 1, 3]);
}

// REQ-RND-045, criterion 3; REQ-RND-067, criterion 2
#[test]
fn req_rnd_067_neighbours_with_up_to_eight_pictures_are_one_draw_call() {
    let pictures: Vec<u32> = (0..10).collect();
    let picture = |at: usize| &pictures[at];
    // Eight pictures that alternate, then a ninth: two calls.
    let shown = [7, 0, 1, 2, 3, 4, 5, 6, 7, 0, 8, 1];
    let mut places = [99; 12];
    let calls = draw_calls(&mut places, |place| place, |at| picture(shown[at]));
    let first: Vec<&u32> = (0..8).map(picture).collect();
    assert_eq!(calls.len(), 2);
    assert_eq!((&calls[0].pictures, calls[0].rows.clone()), (&first, 0..10));
    assert_eq!(
        (&calls[1].pictures, calls[1].rows.clone()),
        (&vec![&1, &8], 10..12)
    );
    // Each row names its picture by its place in the sorted pictures of its call.
    assert_eq!(places, [7, 0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 0]);

    // One picture is one call, and no sprite is none.
    let mut places = [99; 5];
    let calls = draw_calls(&mut places, |place| place, |_| picture(3));
    assert_eq!(
        (calls.len(), calls[0].rows.clone(), places),
        (1, 0..5, [0; 5])
    );
    let calls = draw_calls(&mut [] as &mut [u16], |place| place, |_| picture(3));
    assert!(calls.is_empty());
}

// REQ-RND-045, criterion 6
#[test]
fn req_rnd_045_a_sprite_knows_its_place_of_the_frame_before_in_any_order() {
    let [a, b, c] = entities(3)[..] else {
        panic!("three entities");
    };
    let before = [sprite(a, Vec3::X), sprite(b, Vec3::Y)];
    let before = before.map(|sprite| (sprite.entity, sprite.row.place));
    // Now b is drawn first, and c is new.
    let now = [b, c, a].map(|entity| (entity, sprite(entity, Vec3::Z).row.place));
    let places = places_before(&before, now.into_iter());
    assert_eq!(places, [before[1].1, now[1].1, before[0].1]);
}
