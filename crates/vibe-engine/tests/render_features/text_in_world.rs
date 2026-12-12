//! Text in the 3D world (REQ-TEXT-006).
//!
//! Most tests read the light of the picture before tone mapping. A white text that shines on
//! black gives each pixel as much light as the part of it that the text covers.

mod cost;
mod look;
mod motion;
mod sharpness;
mod stage;

use self::stage::*;
use crate::common::*;
use crate::text_on_screen::screen::{near, Screen};
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::DisplayScale;
use vibe_engine::renderer::{RenderConfig, ScreenPlace};

fn stage() -> Option<Stage> {
    Stage::new(&RenderConfig::default())
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_position(Vec3::new(x, y, z))
}

#[test]
fn req_text_006_1_a_text_follows_its_entity() {
    let mut stage = require_gpu!(stage());
    let text = white("HHHH", 0.5);
    let middle = stage.alone(text.clone(), Transform::default()).ink();
    let (width, height) = (middle.width(), middle.height());
    // The middle of the text is at the entity, and the camera looks at it.
    assert!(
        near(middle.left + middle.right, WIDTH as i32, 2),
        "{middle:?}"
    );

    let unit = pixels_at(DISTANCE);
    let moved = stage.alone(text.clone(), at(1.0, 0.5, 0.0)).ink();
    let by = [unit, -unit * 0.5, unit, -unit * 0.5];
    for ((moved, middle), by) in moved.edges().into_iter().zip(middle.edges()).zip(by) {
        assert!(
            near(moved, middle + by.round() as i32, 1),
            "{moved} {middle} {by}"
        );
    }

    let twice_as_near = stage
        .alone(text.clone(), at(0.0, 0.0, DISTANCE / 2.0))
        .ink();
    let large = Transform::default().with_scale(Vec3::splat(2.0));
    let large = stage.alone(text.clone(), large).ink();
    for larger in [twice_as_near, large] {
        assert!(near(larger.width(), width * 2, 2), "{middle:?} {larger:?}");
        assert!(
            near(larger.height(), height * 2, 2),
            "{middle:?} {larger:?}"
        );
    }

    let upright = Transform::default().with_rotation(Quat::from_rotation_z(90f32.to_radians()));
    let upright = stage.alone(text.clone(), upright).ink();
    assert!(near(upright.height(), width, 1), "{middle:?} {upright:?}");
    assert!(near(upright.width(), height, 1), "{middle:?} {upright:?}");

    let turned = Transform::default().with_rotation(Quat::from_rotation_y(60f32.to_radians()));
    stage.add(text, turned);
    let turned = stage.light().ink();
    stage.save("turned");
    assert!(near(turned.width(), width / 2, 3), "{middle:?} {turned:?}");
}

#[test]
fn req_text_006_1_a_text_follows_the_parents_of_its_entity() {
    let mut stage = require_gpu!(stage());
    let text = white("Harbour", 0.5);
    let parent = Transform {
        position: Vec3::new(-0.5, 0.3, 0.2),
        rotation: Quat::from_rotation_z(0.5),
        scale: Vec3::splat(1.5),
    };
    let child = Transform {
        position: Vec3::new(0.4, 0.2, 0.0),
        rotation: Quat::from_rotation_y(0.7),
        scale: Vec3::splat(0.8),
    };
    let both = Transform {
        position: parent.position + parent.rotation * (parent.scale * child.position),
        rotation: parent.rotation * child.rotation,
        scale: parent.scale * child.scale,
    };
    let expected = stage.alone(text.clone(), both);
    let without = stage.alone(text.clone(), child);

    let text = (stage.add(text.clone(), child), text);
    let world = stage.renderer.world_mut();
    let parent = world.spawn(parent);
    world.set_parent(text.0, parent).expect("a parent");
    let light = stage.light();
    assert!(light.off(&expected) < 0.01 * expected.sum());
    assert!(without.off(&expected) > expected.sum());

    // The parent alone moves.
    let world = stage.renderer.world_mut();
    let mut place = world.get_mut::<Transform>(parent).expect("the parent");
    place.position.x += 0.5;
    let moved = stage.light();
    assert!(stage.renderer.world_mut().despawn(text.0));
    let mut both = both;
    both.position.x += 0.5;
    let expected = stage.alone(text.1, both);
    assert!(moved.off(&expected) < 0.01 * expected.sum());
}

#[test]
fn req_text_006_1_the_anchor_is_the_point_of_the_text_at_the_entity() {
    let mut stage = require_gpu!(stage());
    let (x, y) = (WIDTH as i32 / 2, HEIGHT as i32 / 2);
    let mut ink = |anchor| {
        let text = white("HHHH", 0.5).with_anchor(anchor);
        stage.alone(text, Transform::default()).ink()
    };
    let (above, below) = (ink(ScreenPlace::Bottom), ink(ScreenPlace::Top));
    assert!(above.bottom <= y && below.top >= y, "{above:?} {below:?}");
    let (right, left) = (ink(ScreenPlace::Left), ink(ScreenPlace::Right));
    assert!(right.left >= x && left.right <= x, "{left:?} {right:?}");
}

#[test]
fn req_text_006_2_a_text_can_face_the_camera() {
    let mut stage = require_gpu!(stage());
    let straight = stage.alone(white("HHHH", 0.5), Transform::default());
    let turned = Transform::default().with_rotation(Quat::from_rotation_y(2.0));
    let fixed = stage.alone(white("HHHH", 0.5), turned);
    assert!(fixed.off(&straight) > 0.5 * straight.sum());

    stage.add(white("HHHH", 0.5).facing_camera(), turned);
    for eye in [
        Vec3::new(0.0, 0.0, DISTANCE),
        Vec3::new(DISTANCE, 0.0, 0.0),
        Vec3::new(-2.0, 3.0, -2.0).normalize() * DISTANCE,
    ] {
        stage.look_from(eye);
        let off = stage.light().off(&straight);
        // The camera is not at exactly the same distance, so a little light differs.
        assert!(off < 0.02 * straight.sum(), "from {eye}: {off}");
    }
}

#[test]
fn req_text_006_2_a_text_can_have_the_same_size_at_every_distance() {
    let mut stage = require_gpu!(stage());
    let text = white("HHHH", 24.0).sized_on_screen();
    stage.add(text.clone(), Transform::default());
    let mut seen = |eye: f32| {
        stage.look_from(Vec3::new(0.0, 0.0, eye));
        stage.light().ink()
    };
    let (near_by, middle, far) = (seen(0.5), seen(DISTANCE), seen(300.0));
    for other in [near_by, far] {
        let edges = middle.edges().into_iter().zip(other.edges());
        for (a, b) in edges {
            assert!(near(a, b, 1), "{middle:?} {other:?}");
        }
    }
    // The size is that of a text on the screen, in the units of the window size.
    let look = TextLook::new(24.0);
    let on_screen = TextOnScreen::new("HHHH")
        .with_look(look)
        .at(ScreenPlace::Center, [0.0; 2]);
    let mut screen = Screen::new(&RenderConfig::default()).expect("there is a GPU");
    let on_screen = screen.ink(on_screen);
    assert!(
        near(middle.width(), on_screen.width(), 2),
        "{middle:?} {on_screen:?}"
    );
    assert!(
        near(middle.height(), on_screen.height(), 2),
        "{middle:?} {on_screen:?}"
    );

    stage
        .renderer
        .world_mut()
        .insert_resource(DisplayScale(2.0));
    let doubled = stage.light().ink();
    assert!(
        near(doubled.width(), middle.width() * 2, 2),
        "{middle:?} {doubled:?}"
    );
    assert!(
        near(doubled.height(), middle.height() * 2, 2),
        "{middle:?} {doubled:?}"
    );
}
