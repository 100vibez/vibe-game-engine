//! REQ-DEMO-010. Compare the same five bodies, released and placed, with and without a rider.
use super::*;
use crate::common::{tower, turn_right};

const NAMES: [&str; 5] = ["Crate1", "Crate2", "Crate3", "Crate4", "Crate5"];

fn start() -> Run {
    let mut scene = tower();
    for entity in &mut scene.entities {
        if let Some(i) = NAMES.iter().position(|name| *name == entity.name) {
            entity.transform.position = Vec3::new(i as f32 * 1.5 - 3., 0.41, 5.);
        }
        if entity.name == "Player" {
            entity.transform.position.x = 0.;
        }
    }
    let mut run = Run::from_scene(scene);
    run.frames(60);
    run
}

// Supply a loose crate at the side. Raise the eye in the fixture so a player on
// the floor can reach a fifth storey. Only the game's carry moves the held body.
fn release(run: &mut Run, i: usize, name: &str) {
    run.put("Camera", Vec3::Y * 0.7);
    run.put(name, Vec3::new(1.6, 0.41, 1.6));
    if i == 0 {
        run.act(look_down(36.87));
    }
    run.play(&[turn_right(90.), Act::Wait(12), Act::Tap(KeyCode::E)]);
    let id = run.entity(name);
    assert_eq!(run.player().carrying, Some(id));
    for n in 1..=i {
        run.put("Camera", Vec3::Y * (0.7 + 0.8 * n as f32));
        run.frames(16);
    }
    run.play(&[turn_left(90.), Act::Wait(32)]);
    assert_eq!(run.player().carrying, Some(id));
    run.act(Act::Tap(KeyCode::E));
    assert!(run.player().carrying.is_none());
}

type Poses = [(Vec3, Quat); 5];

fn poses(run: &Run, ids: &[Entity; 5]) -> Poses {
    ids.map(|id| {
        let t = run.app.world().get::<Transform>(id).expect("crate");
        (t.position, t.rotation)
    })
}

fn track(run: &mut Run, ids: &[Entity; 5], count: usize, settling: bool, rider: bool) {
    let initial = poses(run, ids);
    let offset = run.position("Player") - initial[4].0;
    let (mut moved, mut turned) = (0_f32, 0_f32);
    for step in 0..count {
        run.frame(&[]);
        let now = poses(run, ids);
        for ((p, q), (start, rot)) in now.into_iter().zip(initial) {
            moved = moved.max(p.distance(start));
            turned = turned.max(q.angle_between(rot).to_degrees().abs());
        }
        if !settling && rider {
            let state = run.character();
            assert!(
                state.grounded && state.ground == Some(ids[4]),
                "step {step}"
            );
            assert!(offset.distance(run.position("Player") - now[4].0) <= 0.02);
        }
    }
    eprintln!("settling={settling} max {moved} m, {turned} degrees");
    if !settling {
        assert!(moved <= 0.005 && turned <= 1.);
    }
}

fn stack(carry: bool, rider: bool) {
    let mut run = start();
    let ids = NAMES.map(|name| run.entity(name));
    for (i, name) in NAMES.into_iter().enumerate() {
        if carry {
            release(&mut run, i, name);
        } else {
            run.put(name, Vec3::Y * (0.4 + 0.8 * i as f32));
        }
        if i == 4 && rider {
            run.put("Player", Vec3::Y * (4. + STANDING));
        }
        if carry || i == 4 {
            track(&mut run, &ids, 60, true, rider);
        }
    }
    for (i, (p, _)) in poses(&run, &ids).into_iter().enumerate() {
        assert!(
            p.distance(Vec3::Y * (0.4 + i as f32 * 0.8)) < 0.08,
            "{i} at {p:?}"
        );
    }
    track(&mut run, &ids, 3600, false, rider);
}

#[test]
fn req_demo_010_five_placed_boxes_stay_put_for_a_minute() {
    stack(false, false);
    stack(false, true);
}

#[test]
fn req_demo_010_five_releases_stay_put_for_a_minute() {
    stack(true, false);
    stack(true, true);
}
