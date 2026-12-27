//! Long thin lamps that run away from the camera, beside the picture: a tube or a strip along a
//! ceiling. Their far end is behind bodies that their near end is before.

use super::*;

/// A lamp straight ahead with one side much longer than the others.
#[derive(Clone, Copy)]
struct Strip {
    /// How far its middle is from the camera, and its width, height and length, in metres.
    away: f32,
    size: Vec3,
    /// How far it is turned from the line of sight, as a slope: up by so much for each metre away.
    slope: f32,
}

impl Strip {
    /// A place `along` it from -0.5 at the near end to 0.5 at the far one.
    fn place(self, along: f32) -> Vec3 {
        let way = Vec3::new(0.0, self.slope, -1.0).normalize() * self.size.z;
        Vec3::NEG_Z * self.away + way * along
    }

    /// The glow of the strip in a turn of the camera from 12 pixels past the edge, with dark small
    /// bodies of 4 pixels at `places`.
    fn glow_with(self, way: Way, places: &[Vec3]) -> Option<f32> {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
        scene
            .doc
            .spawn("Strip")
            .position_vec(self.place(0.0))
            .rotation(Quat::from_rotation_x(self.slope.atan()))
            .scale(self.size.x, self.size.y, self.size.z)
            .mesh_cube()
            .material(glowing(Vec3::ONE, LIGHT))
            .build();
        for place in places {
            let size = 4.0 * place.length() / way.focal();
            scene.sphere(*place, size, glowing(Vec3::ONE, 0.01));
        }
        let mut view = way.renderer_of(&scene, only_glow())?;
        Some(glow(way, &mut view, &[12.0])[0])
    }

    /// A place `away` metres from the camera and `beside` pixels farther out than the strip.
    fn beside(self, way: Way, away: f32, beside: f32) -> Vec3 {
        Vec3::new(beside * away / way.focal(), 0.0, -away)
    }
}

// REQ-RND-106, criterion 4: what hides the far half of a tube does so with and without another small
// body near the tube, which hides nothing.
#[test]
fn req_rnd_106_a_tube_that_runs_away_is_hidden_by_what_is_before_its_far_half() {
    let way = WAY.in_each_frame();
    let pixel = DISTANCE / way.focal();
    let tube = Strip {
        away: DISTANCE,
        size: Vec3::new(2.0 * pixel, 2.0 * pixel, 4.4),
        slope: 40.0 * pixel / 4.0,
    };
    let far_half = tube.place(0.25);
    let before = far_half * (19.5 / far_half.length());
    // Nearer than the ball around the tube, which is larger than its box.
    let third = tube.beside(way, 13.0, 9.0);
    let alone = require_gpu!(tube.glow_with(way, &[]));
    let [hidden, both, only_third] = [&[before][..], &[before, third], &[third]]
        .map(|places| tube.glow_with(way, places).expect("a GPU") / alone);
    println!("behind a body {hidden:.4}, with another one beside it {both:.4}, only that {only_third:.4}");
    assert!(hidden < 0.95, "nothing hides its far half: {hidden}");
    assert!((both - hidden).abs() < 0.005, "{hidden}, then {both}");
    assert!((only_third - 1.0).abs() < 0.005, "{only_third}");
}

// REQ-RND-106, criterion 4: a strip along a ceiling or a floor does not hide itself.
#[test]
fn req_rnd_106_a_strip_that_runs_away_does_not_hide_itself() {
    let mut lost = Vec::new();
    for (lines, away, wide, height) in [
        (540, 20.0, 0.05, 1.0),
        (540, 30.0, 0.05, 1.0),
        (1080, 30.0, 0.05, 1.0),
        (1080, 40.0, 0.05, 1.0),
        (1080, 60.0, 0.3, 1.0),
        (1080, 40.0, 0.05, -1.7),
    ] {
        let way = Way { lines, ..WAY }.in_each_frame();
        let strip = Strip {
            away,
            size: Vec3::new(wide, 0.02, 10.0),
            slope: -height / away,
        };
        // Nearer than the ball around the strip.
        let other = strip.beside(way, away - 14.0, 10.0 + wide / 2.0 * way.focal() / away);
        let alone = require_gpu!(strip.glow_with(way, &[]));
        let part = strip.glow_with(way, &[other]).expect("a GPU") / alone;
        println!("{lines} lines, {wide} m wide, {height} m up, {away} m away: {part:.4}");
        if (part - 1.0).abs() > 0.005 {
            lost.push((lines, away, wide, height, part));
        }
    }
    assert!(lost.is_empty(), "not the whole glow: {lost:?}");
}
