//! The blink when the car is put back on the road or at the start: the picture is dark in the frame
//! in which the car is elsewhere, stays dark for a moment and comes back, and the sound of the
//! car goes and comes with it. The car itself is put back when it always was.
//!
//! It darkens the exposure of the cameras. What is written on the screen stays lit.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::ecs::{Query, Res, ResMut, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::CameraExposure;

use super::Flow;
use crate::game::Keys;

/// How long the picture stays dark after the one that is the first to show the car elsewhere,
/// and how long it takes to come back, in seconds.
const DARK: f32 = 0.05;
const BACK: f32 = 0.2;
/// How bright the last picture before the dark is to the eye, as a part of the whole.
const FIRST: f32 = 0.5;
/// The stops by which the picture is darker in the dark: nothing of it is left.
const BLACK: f32 = 20.0;
/// The light that looks a part as bright is that part to this power.
const EYE: f32 = 2.2;

/// Where the blink is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    /// There is none.
    #[default]
    Over,
    /// The car is asked back: the next picture shows it elsewhere.
    Asked,
    /// The car is put elsewhere in this frame, and nobody said so before.
    Put,
    /// So many seconds of the dark and of the way back have passed.
    Since(f32),
}

/// The blink of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dip {
    /// Where it is.
    stage: Stage,
    /// The exposure of the cameras without it, and the one that it gave them.
    exposure: Option<(f32, f32)>,
}
resource!(Dip);

impl Dip {
    /// Says that the car is put elsewhere in this very frame, whoever asked for it. For the
    /// system that puts it, which runs before the blink.
    pub fn put(&mut self) {
        self.stage = Stage::Put;
    }

    /// The next frame, `passed` seconds long. `asked` says that the car is put back in the
    /// frame after this one.
    pub(crate) fn step(&mut self, asked: bool, passed: f32) {
        self.stage = match self.stage {
            // However long a frame is, the one that shows the car elsewhere is dark.
            Stage::Put => Stage::Since(0.0),
            _ if asked => Stage::Asked,
            Stage::Asked => Stage::Since(0.0),
            Stage::Since(since) if since + passed < DARK + BACK => Stage::Since(since + passed),
            Stage::Since(_) | Stage::Over => Stage::Over,
        };
    }

    /// How bright the picture is to the eye and the car to the ear, from 0 to 1.
    #[must_use]
    pub fn light(&self) -> f32 {
        match self.stage {
            Stage::Over => 1.0,
            Stage::Asked => FIRST,
            Stage::Put => 0.0,
            Stage::Since(since) => ((since - DARK) / BACK).clamp(0.0, 1.0),
        }
    }

    /// The stops by which the picture is darker.
    #[must_use]
    pub fn stops(&self) -> f32 {
        // Not -0.0, which is 0 by another name.
        (-self.light().log2() * EYE).clamp(0.0, BLACK) + 0.0
    }

    /// The exposure of a camera that has `now`. Where it is not the one that the blink gave,
    /// somebody else has set it, and the blink goes on from there.
    fn exposed(&mut self, now: f32) -> f32 {
        let own = self.exposure.filter(|(_, given)| *given == now);
        let without = own.map_or(now, |(without, _)| without);
        let given = without + self.stops();
        self.exposure = Some((without, given));
        given
    }
}

/// One frame of the blink. It runs after the keys are read and the flow has had its say, and
/// after the look has exposed the cameras for the view.
pub(crate) fn step(
    (time, keys, flow): (Res<Time>, Res<Keys>, Res<Flow>),
    mut dip: ResMut<Dip>,
    mut cameras: Query<&mut CameraExposure>,
) {
    let before = dip.stage;
    if flow.is_paused {
        // No time passes in a pause, and nobody waits in the dark.
        dip.stage = Stage::Over;
    } else {
        dip.step(keys.back_on_road || keys.back_to_start, time.delta_secs());
    }
    if (before, dip.stage) == (Stage::Over, Stage::Over) {
        return;
    }
    let was = dip.exposure;
    for mut camera in &mut cameras {
        dip.exposure = was;
        camera.ev100 = dip.exposed(camera.ev100);
    }
    if dip.stage == Stage::Over {
        dip.exposure = None;
    }
}

/// Darkens every camera by so many stops: for a film of a drive.
pub fn darken(world: &mut World, stops: f32) {
    let mut cameras = world.query::<&mut CameraExposure>();
    for mut camera in cameras.iter_mut(world) {
        camera.ev100 += stops;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyed::Keyed;

    /// The light of the pictures from the one of the key on, at so many pictures a second.
    fn pictures(rate: f32) -> Vec<f32> {
        let mut dip = Dip::default();
        let mut lights = Vec::new();
        dip.step(true, 1.0 / rate);
        while dip.stage != Stage::Over {
            lights.push(dip.light());
            dip.step(false, 1.0 / rate);
        }
        lights
    }

    #[test]
    fn the_picture_that_shows_the_car_elsewhere_is_dark_and_never_alone() {
        for rate in [30.0, 60.0, 144.0] {
            let lights = pictures(rate);
            assert_eq!(lights[0], FIRST);
            let dark = lights[1..].iter().take_while(|light| **light == 0.0);
            assert!(dark.count() >= 2, "at {rate}: {lights:?}");
            let back = &lights[1..];
            assert!(back.windows(2).all(|two| two[0] <= two[1]), "{lights:?}");
            let seconds = back.len() as f32 / rate;
            assert!((seconds - DARK - BACK).abs() <= 1.01 / rate, "{seconds}");
        }
        // A frame that is longer than the whole blink hides the place all the same.
        assert_eq!(pictures(2.0), [FIRST, 0.0]);
    }

    #[test]
    fn the_exposure_is_that_of_before_when_the_blink_is_over() {
        let mut dip = Dip::default();
        let mut camera = 11.2_f32;
        dip.step(true, 0.02);
        for frame in 0..40 {
            if frame == 5 {
                // The view goes to the seat meanwhile, and the look exposes it by itself.
                camera = 10.3;
            }
            camera = dip.exposed(camera);
            assert!(camera >= if frame < 5 { 11.2 } else { 10.3 });
            dip.step(false, 0.02);
        }
        assert_eq!((dip.stage, camera), (Stage::Over, 10.3));
    }

    /// The game on the road, with a camera, 60 m from its start and in its run.
    fn driving() -> Keyed {
        let mut game = Keyed::at_the_title().expect("the game");
        game.app.world_mut().spawn(CameraExposure::new(11.2));
        game.press(KeyCode::Enter, true);
        for _ in 0..200 {
            game.frame();
        }
        game.put_at(60.0);
        for _ in 0..60 {
            game.frame();
        }
        game
    }

    fn exposure(game: &mut Keyed) -> f32 {
        let world = game.app.world_mut();
        let mut cameras = world.query::<&CameraExposure>();
        cameras.iter(world).next().expect("a camera").ev100
    }

    /// Plays 40 frames. Returns in which of them the car was elsewhere, and the exposure then.
    fn moved(game: &mut Keyed) -> Option<(u32, f32)> {
        let mut dark = None;
        let mut before = game.body().0.position;
        for frame in 0..40 {
            game.frame();
            let place = game.body().0.position;
            if place.distance(before) > 3.0 {
                dark = Some((frame, exposure(game)));
            }
            before = place;
        }
        dark
    }

    #[test]
    fn the_game_is_dark_in_the_frame_that_puts_the_car_elsewhere_and_then_as_before() {
        for key in [KeyCode::R, KeyCode::Backspace] {
            let mut game = driving();
            game.press(key, true);
            // In the frame after the key, as without a blink.
            assert_eq!(moved(&mut game), Some((1, 11.2 + BLACK)), "{key:?}");
            assert_eq!(exposure(&mut game), 11.2);
        }
    }

    #[test]
    fn a_car_that_is_put_without_a_word_before_is_dark_in_that_frame_and_as_long() {
        let lights = |mut dip: Dip| {
            let mut lights = Vec::new();
            for _ in 0..20 {
                dip.step(false, 1.0 / 60.0);
                lights.push(dip.light());
            }
            lights
        };
        let (mut put, mut asked) = (Dip::default(), Dip::default());
        put.put();
        asked.step(true, 1.0 / 60.0);
        let lights = [lights(put), lights(asked)];
        assert_eq!(lights[0], lights[1]);
        assert!(lights[0][0] == 0.0 && lights[0][19] == 1.0);
        // The driver asks in the frame in which the car is put anyway.
        put.put();
        put.step(true, 1.0 / 60.0);
        assert_eq!(put.light(), 0.0);
    }

    #[test]
    fn nobody_waits_in_the_dark_in_a_pause() {
        let mut game = driving();
        game.press(KeyCode::R, true);
        game.frame();
        game.press(KeyCode::Escape, true);
        for _ in 0..3 {
            game.frame();
        }
        assert!(game.flow().is_paused);
        assert_eq!(exposure(&mut game), 11.2);
    }

    #[test]
    fn a_car_that_has_left_the_ground_is_put_back_in_the_dark_and_an_eye_of_the_design_is_lit() {
        let mut game = driving();
        let car = game.car;
        let world = game.app.world_mut();
        world.get_mut::<Transform>(car).expect("a car").position += Vec3::new(0.0, 400.0, 0.0);
        let dark = moved(&mut game).expect("it is put back");
        assert_eq!(dark.1, 11.2 + BLACK);
        assert_eq!(exposure(&mut game), 11.2);
        game.app.world_mut().resource_mut::<Keys>().check = Some(1);
        let lit = moved(&mut game).expect("it is put at the eye");
        assert_eq!(lit.1, 11.2);
    }
}
