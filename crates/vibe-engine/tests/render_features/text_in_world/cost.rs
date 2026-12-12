//! What texts in the world cost (REQ-TEXT-006). A game without one pays nothing.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::Smoothing;

const PASS: &str = "world_text";

fn counts(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts()
}

fn passes(renderer: &mut HeadlessRenderer) -> Vec<String> {
    let passes = renderer.measure_passes().expect("a frame should render");
    passes.into_iter().map(|pass| pass.name).collect()
}

fn stage() -> Option<Stage> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.0, DISTANCE), Vec3::ZERO);
    scene.sun(sun_light());
    Stage::of(scene, &smoothing(Smoothing::Temporal))
}

#[test]
fn req_text_006_a_world_without_a_text_has_no_work_for_it() {
    let mut plain = require_gpu!(stage());
    let mut hidden = require_gpu!(stage());
    // Texts that are not drawn do not count either.
    let mut invisible = white("Harbour", 1.0);
    invisible.visible = false;
    hidden.add(invisible, Transform::default());
    hidden.add(white("", 1.0), Transform::default());
    hidden.add(white("Harbour", 0.0), Transform::default());
    for frame in 0..4 {
        let (plain, hidden) = (counts(&mut plain.renderer), counts(&mut hidden.renderer));
        assert_eq!(plain, hidden, "frame {frame}");
    }
    for stage in [&mut plain, &mut hidden] {
        let passes = passes(&mut stage.renderer);
        assert!(!passes.iter().any(|name| name == PASS), "{passes:?}");
    }
}

#[test]
fn req_text_006_a_text_that_stands_still_costs_its_draw_and_no_uploads() {
    let mut stage = require_gpu!(stage());
    stage.renderer.run(3).expect("frames should render");
    let without = counts(&mut stage.renderer);
    let entity = stage.add(white("Harbour", 1.0), Transform::default());
    stage.renderer.run(3).expect("frames should render");
    let with = counts(&mut stage.renderer);
    println!("without {without:?}\nwith {with:?}");
    assert_eq!(with.draw_calls, without.draw_calls + 1);
    // Seven letters of two triangles.
    assert_eq!(with.triangles, without.triangles + 14);
    assert_eq!(with.uploaded_bytes, without.uploaded_bytes);
    assert_eq!((with.buffers, with.textures), (0, 0));
    assert_eq!((with.bind_groups, with.pipelines), (0, 0));
    assert!(passes(&mut stage.renderer).iter().any(|name| name == PASS));

    // Moving a text sends its place, and no glyphs.
    let world = stage.renderer.world_mut();
    let mut place = world.get_mut::<Transform>(entity).expect("the text");
    place.position.x += 0.1;
    let moved = counts(&mut stage.renderer);
    let sent = moved.uploaded_bytes - without.uploaded_bytes;
    assert!((1..=256).contains(&sent), "{sent} bytes for a moved text");
    assert_eq!((moved.buffers, moved.bind_groups), (0, 0));

    // A text that is hidden for some frames and shown again makes no new objects.
    for visible in [false, false, false, true] {
        let world = stage.renderer.world_mut();
        let mut text = world.get_mut::<TextInWorld>(entity).expect("the text");
        text.visible = visible;
        let counts = counts(&mut stage.renderer);
        assert_eq!((counts.buffers, counts.bind_groups), (0, 0), "{visible}");
    }

    // After the last text, only the empty pass is left.
    stage.renderer.world_mut().despawn(entity);
    stage.renderer.run(1).expect("a frame should render");
    assert_eq!(counts(&mut stage.renderer), without);
}
