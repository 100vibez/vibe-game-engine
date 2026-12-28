use super::*;
use crate::light_uniform::DirectionalLightUniform;

const ENOUGH: f32 = 64.0;

/// The light of a frame: lamps by their place and strength, and a sun turned by an angle.
fn lit(lamps: &[[f32; 2]], sun: f32) -> Lighting {
    let mut light = Lighting::new();
    light.add_directional_light(DirectionalLightUniform {
        direction: [sun.sin(), -sun.cos(), 0.0, 0.0],
        color: [1.0, 1.0, 1.0, 0.0],
    });
    for [x, strength] in lamps {
        light.add_lamp(LampUniform {
            position: [*x, 0.0, 0.0, 9.0],
            direction: [0.0; 4],
            color: [*strength, *strength, *strength, 0.0],
            cone: [-1.0, -2.0, 1.0, 0.0],
        });
    }
    light
}

/// The lights at rest and in all layers together are the lights as they are.
fn check(layers: &Layers, light: &Lighting) {
    let mut all = Vec::new();
    for light in layers.lists().into_iter().take(1 + LAYERS).flatten() {
        add(&mut all, light);
    }
    let mut now = Vec::new();
    for light in of_frame(light) {
        add(&mut now, light);
    }
    assert_eq!(all.len(), now.len(), "frame {}", layers.frame);
    let is_there = |light: &LampUniform| all.iter().any(|other| alike(other, light));
    assert!(now.iter().all(is_there), "frame {}", layers.frame);
}

/// Goes on by a frame in which a tenth of the probes is measured.
fn go_on(layers: &mut Layers, light: &Lighting) -> Folded {
    assert!(layers.next_frame(light, ENOUGH));
    check(layers, light);
    let folded = layers.fold(true, ENOUGH);
    layers.measured(0.1);
    check(layers, light);
    assert!(layers.steps.len() <= MOST_STEPS);
    folded
}

#[test]
fn rest_and_layers_together_are_the_lights_as_they_are() {
    let mut layers = Layers::default();
    for frame in 0..900_u32 {
        // One lamp is carried, three blink, and the sun goes on for a while and then jumps.
        let x = frame.clamp(100, 400) as f32 * 0.025;
        let blinks =
            |n: u32| f32::from(u8::from(frame < 450 || !(frame / 30 + n).is_multiple_of(4)));
        let sun = if frame < 500 {
            frame.max(200) as f32 * 0.004
        } else {
            0.4
        };
        let lamps = [
            [x, 5.0],
            [1.0, blinks(0)],
            [2.0, blinks(1)],
            [3.0, blinks(2)],
        ];
        go_on(&mut layers, &lit(&lamps, sun));
    }
    let end = lit(&[[10.0, 5.0], [1.0, 1.0], [2.0, 1.0], [3.0, 1.0]], 0.4);
    let folded: Vec<_> = (0..3000).map(|_| go_on(&mut layers, &end)).collect();
    assert!(!layers.active());
    let all = folded.iter().filter(|folded| **folded != Folded::No);
    assert_eq!(all.count(), 1);
}

#[test]
fn a_lamp_that_goes_off_is_a_change_that_takes_light_away() {
    let (on, off) = (lit(&[[1.0, 5.0]], 0.0), lit(&[[1.0, 0.0]], 0.0));
    let mut layers = Layers::default();
    go_on(&mut layers, &on);
    assert!(!layers.active());
    go_on(&mut layers, &off);
    assert_eq!(layers.rest.len(), 2);
    let changed: Vec<_> = layers.layers.iter().flat_map(|l| &l.lights).collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].color, [-5.0, -5.0, -5.0, 0.0]);
    let folded = (0..3000).map(|_| go_on(&mut layers, &off));
    let last = folded.filter(|folded| *folded != Folded::No).last();
    assert_eq!(last, Some(Folded::All { lost: true }));
    assert_eq!(layers.rest.len(), 1);
}

// Two lamps at one place, of which one takes the light of the other away, would be noise.
#[test]
fn a_lamp_that_changes_its_strength_is_one_lamp_with_the_difference() {
    let mut layers = Layers::default();
    go_on(&mut layers, &lit(&[[1.0, 5.0]], 0.0));
    for (frame, strength) in [4.0, 4.5, 3.0, 5.5, 2.0].into_iter().enumerate() {
        go_on(&mut layers, &lit(&[[1.0, strength]], 0.0));
        let changed: Vec<_> = layers.layers.iter().flat_map(|l| &l.lights).collect();
        assert!(changed.len() <= 2, "frame {frame}: {}", changed.len());
        let sum: f32 = changed.iter().map(|light| light.color[0]).sum();
        assert_eq!(sum, strength - 5.0, "frame {frame}");
        assert!(changed.iter().all(|light| light.color[0].abs() <= 3.0));
    }
    // Then it is carried away.
    for place in 2..20_u8 {
        go_on(&mut layers, &lit(&[[f32::from(place), 2.0]], 0.0));
    }
}

#[test]
fn another_exposure_is_no_change() {
    let light = lit(&[[1.0, 5.0], [2.0, 0.3]], 0.7);
    let mut layers = Layers::default();
    go_on(&mut layers, &light);
    assert!(layers.new_lights().is_some());
    for exposure in [0.3, 0.007, 11.0] {
        let mut other = light.clone();
        other.expose(exposure);
        go_on(&mut layers, &other);
        assert!(!layers.active());
        assert!(layers.new_lights().is_none());
    }
}

#[test]
fn a_lamp_that_is_gone_shifts_the_others_without_a_change_of_theirs() {
    let mut layers = Layers::default();
    go_on(
        &mut layers,
        &lit(&[[1.0, 5.0], [2.0, 5.0], [3.0, 5.0]], 0.0),
    );
    go_on(&mut layers, &lit(&[[2.0, 5.0], [3.0, 5.0]], 0.0));
    let changed: usize = layers.layers.iter().map(|l| l.lights.len()).sum();
    assert_eq!(changed, 1);
}

#[test]
fn a_sun_that_takes_the_place_of_a_moving_lamp_is_counted_once() {
    let mut layers = Layers::default();
    for frame in 0..20_u8 {
        go_on(&mut layers, &lit(&[[f32::from(frame), 5.0]], 0.0));
    }
    let mut suns = lit(&[], 0.0);
    suns.add_directional_light(DirectionalLightUniform {
        direction: [1.0, 0.0, 0.0, 0.0],
        color: [2.0, 2.0, 2.0, 0.0],
    });
    for _ in 0..30 {
        go_on(&mut layers, &suns);
    }
}

#[test]
fn with_very_many_changes_all_light_is_measured_anew() {
    let many = |strength| lit(&[[1.0, strength]; MOST_CHANGES + 1], 0.0);
    let mut layers = Layers::default();
    go_on(&mut layers, &many(5.0));
    assert!(!layers.next_frame(&many(4.0), ENOUGH));
    assert!(!layers.active());
    check(&layers, &many(4.0));
}

#[test]
fn giving_up_loses_no_light() {
    let mut layers = Layers::default();
    go_on(&mut layers, &lit(&[[1.0, 5.0], [2.0, 1.0]], 0.0));
    let now = lit(&[[3.0, 5.0], [2.0, 0.0]], 0.4);
    go_on(&mut layers, &now);
    assert!(layers.active());
    layers.give_up();
    assert!(!layers.active());
    check(&layers, &now);
}
