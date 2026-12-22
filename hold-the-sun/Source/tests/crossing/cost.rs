//! Paired blocks on the same player camera. Each measured frame waits for the GPU.
use super::{
    footfalls::{on_path, walkthrough_at_overlook},
    Walk,
};
use hold_the_sun::living_sun::LivingSun;
use vibe_engine::{prelude::*, render::HeadlessRenderer};

fn measure(w: &mut Walk, name: &str, mut select: impl FnMut(&mut World, bool, usize)) {
    let mut view = HeadlessRenderer::new(
        SceneDocument::new("Cost"),
        hold_the_sun::gameplay::rendering(w.app.world().resource::<LivingSun>()),
        2560,
        1440,
    )
    .expect("renderer");
    std::mem::swap(w.app.world_mut(), view.world_mut());
    view.run(24).expect("warmup");
    for block in 0..32 {
        let on = matches!(block % 4, 1 | 2);
        for i in 0..18 {
            let start = std::time::Instant::now();
            select(view.world_mut(), on, i);
            view.run(1).expect("frame");
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            if i >= 4 {
                let counts = view.frame_counts();
                println!(
                    "COST,{name},{block},{on},{i},{ms:.6},{},{}",
                    counts.draw_calls, counts.triangles
                );
            }
        }
    }
    std::mem::swap(w.app.world_mut(), view.world_mut());
}

#[test]
#[ignore = "quiet M5, paired blocks at 2560 × 1440"]
fn six_moving_rings_and_the_second_shared_lamp() {
    let mut w = on_path();
    let world = w.app.world_mut();
    let original: Vec<_> = world
        .query::<(Entity, &Name, &Transform, &Sprite)>()
        .iter(world)
        .filter(|(_, n, _, _)| n.as_str() == "Shadow footfall")
        .map(|(e, _, t, m)| (e, *t, m.clone()))
        .collect();
    let (_, t, mat) = original.first().expect("a real footstep").clone();
    for (e, _, _) in original {
        world.despawn(e);
    }
    let mut six = Vec::new();
    for j in 0..6 {
        let mut pose = t;
        pose.position.x += if j % 2 == 0 { 0.09 } else { -0.09 };
        pose.position.z += 0.18 * (j as f32 - 2.5);
        six.push(world.spawn((pose, GlobalTransform::from(pose), mat.clone())));
    }
    measure(&mut w, "rings", |world, on, i| {
        for (j, &e) in six.iter().enumerate() {
            let mut sprite = world.get_mut::<Sprite>(e).expect("footfall sprite");
            sprite.visible = on;
            if on {
                let frame = ((i + j * 7) % 54) as u32;
                sprite.rect = Some(PictureRect::new(frame % 8 * 160, frame / 8 * 160, 160, 160));
            }
        }
    });
    walkthrough_at_overlook(|w| {
        w.wait(185);
        let world = w.app.world_mut();
        let (e, light) = world
            .query::<(Entity, &Name, &PointLight)>()
            .iter(world)
            .find(|(_, n, _)| n.as_str() == "Great bowl glow")
            .map(|(e, _, l)| (e, l.clone()))
            .expect("lit bowl");
        measure(w, "lamp", |world, on, _| {
            if on && world.get::<PointLight>(e).is_none() {
                world.insert(e, light.clone());
            }
            if !on && world.get::<PointLight>(e).is_some() {
                world.remove::<PointLight>(e);
            }
        });
    });
}
