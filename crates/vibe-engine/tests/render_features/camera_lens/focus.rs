//! What is sharp.

use super::stage::*;
use crate::common::*;
use uuid::Uuid;
use vibe_engine::core::Name;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Smoothing, TextInWorld, TextLight};
use vibe_engine::scene::{EntityRef, SceneBuilderExt};

const SIZE: (u32, u32) = (960, 540);

/// A grid of thin shining bars, `distance` metres away.
fn bars(scene: &mut TestScene, distance: f32) {
    let pixel = pixel_at(distance, SIZE.1);
    for bar in -20..20 {
        let place = Vec3::new(bar as f32 * 12.0 * pixel, 0.0, -distance);
        let size = Vec3::new(4.0 * pixel, 200.0 * pixel, 0.001);
        scene.cube(place, size, glowing(Vec3::ONE, 1.0));
    }
}

/// How strong the edges in the middle of the picture are. The square counts one steep step more
/// than many small ones.
fn detail(light: &Light) -> f32 {
    let row = |y: usize| (300..660).map(move |x| (light.at(x + 1, y) - light.at(x, y)).powi(2));
    (230..310).flat_map(row).sum()
}

// REQ-RND-099, criterion 2
#[test]
fn req_rnd_099_things_at_the_focus_stay_sharp_and_others_do_not() {
    let mut scene = dark();
    bars(&mut scene, 4.0);
    let sharp = require_gpu!(open(&scene, &config(Smoothing::None), SIZE));
    let sharp = light_of(&mut { sharp }, 2);
    let scene = seen_through(scene, &lens(4.0, 1.4));
    let mut renderer = open(&scene, &config(Smoothing::None), SIZE).expect("a GPU");
    let light = light_of(&mut renderer, 2);
    assert!(light.apart(&sharp) < 0.01, "{}", light.apart(&sharp));
    for focus_distance in [1.0, 40.0] {
        change(&mut renderer, |lens| lens.focus_distance = focus_distance);
        let part = detail(&light_of(&mut renderer, 2)) / detail(&sharp);
        assert!(
            part < 0.4,
            "focus at {focus_distance}: {part} of the detail"
        );
    }
}

/// Bars at 1.2 and at 12 metres would hide each other, so two small ones stand side by side.
fn two_things() -> TestScene {
    let mut scene = dark();
    for (name, x, distance) in [("Near", -0.1, 1.2), ("Far", 1.0, 12.0)] {
        let size = Vec3::new(0.06, 0.4, 0.01) * distance / 2.0;
        let place = Vec3::new(x, 0.0, -distance);
        let entity = scene.doc.spawn(name).position_vec(place);
        let entity = entity.scale(size.x, size.y, size.z).mesh_cube();
        entity.material(glowing(Vec3::ONE, 1.0)).build();
    }
    seen_through(scene, &lens(1.2, 1.4))
}

fn thing(renderer: &mut HeadlessRenderer, name: &str) -> EntityRef {
    let world = renderer.world_mut();
    let mut names = world.query::<(Entity, &Name)>();
    let mut found = names
        .iter(world)
        .filter(|(_, found)| found.as_str() == name);
    let (entity, _) = found.next().expect("the thing is there");
    EntityRef::new(Uuid::nil(), entity)
}

/// The steepest edge at the near thing and at the far one.
fn edges(light: &Light) -> [f32; 2] {
    let middle = light.width / 2;
    [0..middle, middle..light.width - 1].map(|columns| {
        let steps = columns.map(|x| (light.at(x + 1, 270) - light.at(x, 270)).abs());
        steps.fold(0.0, f32::max)
    })
}

// REQ-RND-099, criterion 6
#[test]
fn req_rnd_099_the_picture_is_focused_on_an_entity_and_holds_when_it_is_gone() {
    let mut renderer = require_gpu!(open(&two_things(), &config(Smoothing::None), SIZE));
    let near = edges(&light_of(&mut renderer, 2));
    assert!(near[0] > 0.8 && near[1] < 0.4, "{near:?}");

    let far = thing(&mut renderer, "Far");
    change(&mut renderer, |lens| lens.focus_on = Some(far));
    // 0.3 seconds at 60 frames in a second.
    let on_the_way = edges(&light_of(&mut renderer, 9));
    assert!(on_the_way[1] < 0.8, "{on_the_way:?}");
    let there = edges(&light_of(&mut renderer, 9));
    assert!(there[0] < 0.4 && there[1] > 0.8, "{there:?}");

    renderer.world_mut().despawn(far.entity());
    let held = edges(&light_of(&mut renderer, 60));
    assert!(held[0] < 0.4, "the near thing stays soft: {held:?}");
}

/// The part of the edges of a text, `distance` metres away, that a lens leaves.
fn edges_of_text(distance: f32, hidden_by_objects: bool) -> Option<f32> {
    let mut scene = dark();
    let size = Vec3::new(60.0, 60.0, 0.1);
    scene.cube(Vec3::new(0.0, 0.0, -30.0), size, glowing(Vec3::ONE, 0.2));
    let mut text = TextInWorld::new("HHHH");
    text.look.size = 0.1 * distance;
    text.light = TextLight::Own(1.0);
    text.hidden_by_objects = hidden_by_objects;
    let entity = scene.doc.spawn("Text");
    let entity = entity.position_vec(Vec3::new(0.0, 0.0, -distance));
    entity.component("TextInWorld", &text).build();
    let plain = config(Smoothing::None);
    let mut sharp = open(&scene, &plain, SIZE)?;
    let sharp = detail(&light_of(&mut sharp, 2));
    let scene = seen_through(scene, &lens(1.5, 1.4));
    let mut renderer = open(&scene, &plain, SIZE)?;
    Some(detail(&light_of(&mut renderer, 2)) / sharp)
}

// REQ-RND-099, criterion 7
#[test]
fn req_rnd_099_a_text_is_as_sharp_as_a_thing_at_its_distance() {
    let at_the_focus = require_gpu!(edges_of_text(1.5, true));
    assert!(at_the_focus > 0.85, "keeps {at_the_focus} of its edges");
    let behind = edges_of_text(12.0, true).expect("a GPU");
    assert!(behind < 0.6, "keeps {behind} of its edges");
    // One in front of everything is a sign for the player, and always sharp.
    let in_front = edges_of_text(12.0, false).expect("a GPU");
    assert!(in_front > 0.85, "keeps {in_front} of its edges");
}
