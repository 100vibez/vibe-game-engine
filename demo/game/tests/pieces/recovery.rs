//! A lost body must not make the Tower impossible to finish.
use super::*;

fn start() -> Run {
    let mut run = Run::from_scene(common::tower());
    run.frames(2);
    run
}

fn check_restart(run: &mut Run, before: Entity) {
    for _ in 0..300 {
        if run.entity("Player") != before {
            break;
        }
        run.frame(&[]);
    }
    assert_ne!(run.entity("Player"), before, "the Tower did not restart");
    run.frames(5);
    assert_eq!(run.scene(), "Tower");
    assert!(
        run.position("Player")
            .distance(Vec3::new(2., STANDING, 1.6))
            < 0.02
    );
    assert!(run.character().grounded);
    assert!(run.player().carrying.is_none());
    for (i, x) in [2., 3.6, -1.45, -3., -4.5].into_iter().enumerate() {
        let at = run.position(&format!("Crate{}", i + 1));
        assert!(at.distance(Vec3::new(x, 0.4, 0.)) < 0.03, "{at:?}");
    }
    assert!(run.position("Lift").distance(Vec3::new(0., 2.36, -10.04)) < 0.001);
}

#[test]
fn req_demo_011_the_back_wall_keeps_the_player_on_the_floor() {
    let mut run = start();
    let player = run.entity("Player");
    run.act(Act::Hold(KeyCode::S, 120));
    assert_eq!(run.entity("Player"), player);
    assert!(run.position("Player").z > 5. && run.position("Player").z < 6.);
    assert!(run.character().grounded);
}

#[test]
fn req_demo_011_falling_past_any_open_edge_restarts_the_tower() {
    for (start_at, key) in [
        (Vec3::new(4., 2.48 + STANDING, -7.5), KeyCode::W),
        (Vec3::new(2., 14.48 + STANDING, -20.5), KeyCode::W),
        (Vec3::new(3., 14.48 + STANDING, -16.), KeyCode::S),
        (Vec3::new(3.2, 14.48 + STANDING, -18.5), KeyCode::D),
        (Vec3::new(-3.2, 14.48 + STANDING, -18.5), KeyCode::A),
    ] {
        let mut run = start();
        let player = run.entity("Player");
        run.put("Player", start_at);
        run.frames(3);
        assert!(run.character().grounded);
        run.act(Act::Hold(key, 35));
        assert!(!run.character().grounded);
        check_restart(&mut run, player);
    }
    let mut run = start();
    let player = run.entity("Player");
    run.put("Player", Vec3::new(0., STANDING, 7.));
    check_restart(&mut run, player);
}

#[test]
fn req_demo_011_a_thrown_crate_that_falls_restarts_the_tower() {
    let mut run = start();
    let player = run.entity("Player");
    run.put("Player", Vec3::new(4., 2.48 + STANDING, -5.8));
    run.put("Crate1", Vec3::new(4., 2.48 + 0.41, -7.4));
    run.frames(5);
    run.play(&[look_down(36.87), Act::Tap(KeyCode::E)]);
    assert_eq!(run.player().carrying, Some(run.entity("Crate1")));
    run.play(&[look_up(36.87), Act::Wait(15), Act::Tap(KeyCode::F)]);
    assert!(run.player().carrying.is_none());
    assert_eq!(run.entity("Player"), player);
    assert!(run.position("Crate1").z < -7.4);
    check_restart(&mut run, player);
}
