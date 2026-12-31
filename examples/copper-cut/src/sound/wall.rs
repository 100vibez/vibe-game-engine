//! The body of the car against a wall, a rail or a tree: a thud of the whole car, the tear of its
//! panels, and what rattles after it. The harder the hit, the louder and the brighter.
//!
//! The physics says when and how hard ([`ContactImpact`]): once when the body comes against
//! something, not for as long as it scrapes along.

use std::sync::atomic::Ordering;

use vibe_engine::ecs::{Entity, EventReader, Query, ResMut};
use vibe_engine::physics::{Collider, ContactImpact};
use vibe_engine::prelude::*;

use super::parts::{Glide, Low, Noise, Ring};
use super::Heard;
use crate::car::MASS;
use crate::game::Car;

/// A hit that takes less than this of the speed of the car is not heard, in m/s.
const SOFTEST: f32 = 0.25;
/// One that takes this much is as loud as a hit gets.
const HARDEST: f32 = 8.0;
/// The car has to be clear of everything for so many seconds before the next hit is heard. A body
/// that scrapes along a wall tells of a hit in every step, and all of them are one, but for one
/// that is half as hard again as the last that was heard.
const APART: f64 = 0.15;
/// Half the width of the car, in metres: a hit so far from its middle is at one side.
const BESIDE: f32 = 1.0;

/// The seconds that a hit lasts.
const LENGTH: f32 = 0.7;
/// The seconds in which the car gives way: the push that makes the tones ring.
const PUSH: f32 = 0.005;
/// The tones: the pitch in Hz, the seconds in which it dies, and its level. First the car as a
/// whole, then its panels, then what is loose in it.
const TONES: [(f32, f32, f32); 6] = [
    (58.0, 0.32, 3.4),
    (97.0, 0.24, 2.6),
    (171.0, 0.16, 1.5),
    (412.0, 0.12, 0.9),
    (905.0, 0.2, 0.42),
    (1630.0, 0.24, 0.2),
];
/// The tones from here on belong to the panels: a soft hit has less of them.
const PANELS: usize = 3;
/// The level of the hardest hit.
const LOUDEST: f32 = 1.9;
/// How loud a hit is from behind the car, against the seat: the softest, and the hardest.
/// The engine is louder there, and a soft hit needs more to stand out of it. A hard one does not,
/// and more of it would only be cut off at the top, and its side with it.
const BEHIND: (f32, f32) = (1.75, 1.0);
/// The level of the tear.
const TEAR: f32 = 2.6;

/// The body of the car, which tells of its hits. It has to ask from the start on: a body that is
/// changed later wakes, and drives a little differently.
#[must_use]
pub fn heard(body: Collider) -> Collider {
    body.with_impact_events(SOFTEST * MASS)
}

/// Tells the sound of the hardest hit of a step.
pub(super) fn meet(
    mut impacts: EventReader<ContactImpact>,
    cars: Query<(Entity, &Transform), With<Car>>,
    mut heard: ResMut<Heard>,
) {
    let Some((car, stands)) = cars.iter().next() else {
        return;
    };
    let ours = impacts
        .read()
        .filter(|hit| hit.entity_a == car || hit.entity_b == car);
    let Some(hardest) = ours.max_by(|a, b| a.impulse.total_cmp(&b.impulse)) else {
        return;
    };
    let aside = (hardest.point - stands.position).dot(stands.rotation * Vec3::X);
    heard.hit(hardest.impulse / MASS, aside / BESIDE);
}

impl Heard {
    /// Tells of a hit that took `speed` m/s from the car, at its left (-1) or its right (1).
    pub(super) fn hit(&mut self, speed: f32, side: f32) {
        if speed < SOFTEST {
            return;
        }
        let (touched, before) = self.last_hit;
        self.last_hit.0 = self.seconds;
        if self.seconds - touched < APART && speed < before * 1.5 {
            return;
        }
        self.last_hit.1 = speed;
        self.now.hit_speed.set(speed);
        self.now.hit_side.set(side.clamp(-1.0, 1.0));
        // In the order of the reader: what the hit is, and then that there is one.
        self.now.met.fetch_add(1, Ordering::Release);
    }
}

/// One hit.
#[derive(Debug, Clone)]
struct Blow {
    tones: [Ring; TONES.len()],
    noise: Noise,
    tone: [Low; 2],
    floor: Low,
    grain: Low,
    rate: f32,
    played: u64,
    loud: f32,
    hard: f32,
    side: f32,
}

impl Blow {
    fn new(speed: f32, side: f32, number: u32, rate: f32) -> Self {
        let hard = (speed / HARDEST).clamp(0.0, 1.0);
        // No two hits are the same: each has a pitch and a noise of its own.
        let tune = 0.94 + 0.04 * (number % 4) as f32;
        let mut index = 0;
        let tones = TONES.map(|(pitch, seconds, level)| {
            let is_panel = index >= PANELS;
            index += 1;
            let level = if is_panel { level * hard.sqrt() } else { level };
            Ring::new(pitch * tune, seconds, level, rate)
        });
        Self {
            tones,
            noise: Noise(0x3c6e_f372 ^ number.wrapping_mul(0x9e37_79b9).max(1)),
            tone: [Low::default(); 2],
            floor: Low::default(),
            grain: Low::default(),
            rate,
            played: 0,
            loud: hard.powf(0.7) * LOUDEST,
            hard,
            side,
        }
    }

    /// The next sample, or `None` after the end.
    fn next(&mut self) -> Option<f32> {
        let at = self.played as f32 / self.rate;
        if at >= LENGTH {
            return None;
        }
        self.played += 1;
        let push = if at < PUSH {
            (std::f32::consts::PI * at / PUSH).sin() * std::f32::consts::FRAC_PI_2
                / (PUSH * self.rate)
        } else {
            0.0
        };
        let ringing: f32 = self.tones.iter_mut().map(|tone| tone.next(push)).sum();
        // The panels tear in small jerks, longer when the hit is hard.
        let jerks = 1.0 + 9.0 * self.grain.next(self.noise.next(), 60.0, self.rate);
        let top = 700.0 + 3300.0 * self.hard;
        let mut tear = self.noise.next();
        for tone in &mut self.tone {
            tear = tone.next(tear, top, self.rate);
        }
        tear -= self.floor.next(tear, 180.0, self.rate);
        let dies = (-at / (0.03 + 0.09 * self.hard)).exp() * (at / 0.002).min(1.0);
        let end = ((LENGTH - at) / 0.05).min(1.0);
        Some((ringing + tear * jerks.clamp(0.2, 2.2) * dies * TEAR) * end * self.loud)
    }
}

/// The hits that sound, three at a time.
#[derive(Debug, Clone)]
pub(super) struct Blows {
    blows: [Option<Blow>; 3],
    seen: u32,
    rate: f32,
    /// How hard the car was hit, from 0 to 1. It dies away in a moment.
    hit: Glide,
}

impl Blows {
    /// `seen` hits were before the sound began.
    pub fn new(seen: u32, rate: f32) -> Self {
        Self {
            blows: Default::default(),
            seen,
            rate,
            hit: Glide::new(0.0, 0.09, rate),
        }
    }

    /// Takes over a hit that the game told of: the `number`th.
    pub fn read(&mut self, number: u32, speed: f32, side: f32) {
        if std::mem::replace(&mut self.seen, number) == number {
            return;
        }
        let blow = Blow::new(speed, side, number, self.rate);
        self.hit.now = blow.loud / LOUDEST;
        self.blows[number as usize % 3] = Some(blow);
    }

    /// The next frame, and how hard the hit was that the rest of the car steps back for.
    /// `inside` is 1 in the seat and 0 behind the car.
    pub fn next(&mut self, inside: f32) -> ([f32; 2], f32) {
        let mut sides = [0.0; 2];
        for slot in &mut self.blows {
            let (side, hard) = (slot.as_ref()).map_or((0.0, 0.0), |x| (x.side, x.loud / LOUDEST));
            let behind = BEHIND.0 + (BEHIND.1 - BEHIND.0) * hard;
            let level = behind + (1.0 - behind) * inside;
            match slot.as_mut().and_then(Blow::next) {
                Some(sample) => {
                    sides[0] += sample * level * (0.8 - 0.2 * side);
                    sides[1] += sample * level * (0.8 + 0.2 * side);
                }
                None => *slot = None,
            }
        }
        (sides, self.hit.to(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{listens, Mixer, Now, IDLE};
    use super::*;
    use crate::keyed::Keyed;
    use vibe_engine::physics::RigidBodyType;

    const RATE: u32 = 48_000;

    /// The frames of 0.8 s with a hit at their start, and the same without one.
    fn sounds(rpm: f32, torque: f32, speed: f32, side: f32) -> [Vec<[f32; 2]>; 2] {
        heard_from(false, (rpm, torque), speed, side)
    }

    /// The same from behind the car or from the seat.
    fn heard_from(
        inside: bool,
        (rpm, torque): (f32, f32),
        speed: f32,
        side: f32,
    ) -> [Vec<[f32; 2]>; 2] {
        [true, false].map(|is_hit| {
            let now = Now::default();
            now.inside.store(inside, Ordering::Relaxed);
            now.rpm.set(rpm);
            now.torque.set(torque);
            let mut mixer = Mixer::new(&now, RATE);
            for _ in 0..RATE {
                mixer.frame(&now);
            }
            if is_hit {
                now.hit_speed.set(speed);
                now.hit_side.set(side);
                now.met.fetch_add(1, Ordering::Release);
            }
            (0..RATE * 4 / 5).map(|_| mixer.frame(&now)).collect()
        })
    }

    /// The level of a part of a second at one side, or at both, in decibels.
    fn level(frames: &[[f32; 2]], (from, to): (f32, f32), sides: &[usize]) -> f32 {
        let part = &frames[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
        let power: f32 = (part.iter())
            .flat_map(|frame| sides.iter().map(|side| frame[*side] * frame[*side]))
            .sum();
        10.0 * (power / (part.len() * sides.len()) as f32 + 1.0e-12).log10()
    }

    #[test]
    fn a_harder_hit_is_louder_and_every_hit_is_heard_over_what_the_engine_does() {
        let first = (0.0, 0.1);
        let over = |rpm, torque, speed| {
            let [hit, without] = sounds(rpm, torque, speed, 0.0);
            let [hit, without] = [hit, without].map(|frames| level(&frames, first, &[0, 1]));
            println!("{speed} m/s at {rpm}: {hit} over {without}");
            hit - without
        };
        let [touch, knock, crash] = [0.5, 2.0, 8.0].map(|speed| over(IDLE, 0.0, speed));
        assert!(touch > 3.0 && knock > touch + 3.0 && crash > knock + 2.0);
        assert!(over(5750.0, 1.0, 2.0) > 1.0);
        assert!(over(5750.0, 1.0, 8.0) > 3.0);
    }

    #[test]
    fn a_hit_is_as_loud_from_behind_as_from_the_seat_and_stands_out_there() {
        for speed in [1.0, 1.9, 4.0, 8.0] {
            let [behind, seat] = [false, true].map(|inside| {
                heard_from(inside, (5750.0, 1.0), speed, 0.0)
                    .map(|frames| level(&frames, (0.0, 0.1), &[0, 1]))
            });
            println!("{speed} m/s with and without: behind {behind:?}, seat {seat:?}");
            assert!(behind[0] > seat[0], "{speed}");
            assert!(speed < 1.9 || behind[0] > behind[1] + 3.0, "{speed}");
        }
    }

    #[test]
    fn a_hit_is_at_its_side_and_soon_over_and_never_above_the_top() {
        for (side, near) in [(-1.0, 0), (1.0, 1)] {
            let [hit, without] = sounds(IDLE, 0.0, 6.0, side);
            let near_is = level(&hit, (0.0, 0.1), &[near]);
            let far_is = level(&hit, (0.0, 0.1), &[1 - near]);
            println!("6 m/s at one side: {near_is} there, {far_is} at the other");
            assert!(near_is > far_is + 2.0);
            let ends = (0.72, 0.8);
            assert!((level(&hit, ends, &[0, 1]) - level(&without, ends, &[0, 1])).abs() < 1.0);
        }
        let [hit, _] = sounds(7000.0, 1.0, 30.0, 0.0);
        assert!(hit.iter().flatten().all(|sample| sample.abs() <= 0.72));
    }

    #[test]
    fn a_scrape_is_not_a_row_of_hits_but_a_harder_one_is_heard_at_once() {
        let mut heard = Heard::default();
        let mut met = |seconds, speed| {
            heard.seconds = seconds;
            heard.hit(speed, 0.0);
            heard.now.met.load(Ordering::Relaxed)
        };
        assert_eq!(met(1.0, SOFTEST / 2.0), 0);
        assert_eq!(met(1.0, 2.0), 1);
        assert_eq!(met(1.05, 2.0), 1);
        assert_eq!(met(1.1, 3.5), 2);
        // It scrapes for three seconds and tells of it in each step.
        for step in 0..180 {
            assert_eq!(
                met(1.1 + f64::from(step) / 60.0, 1.0 + (step % 7) as f32 * 0.3),
                2
            );
        }
        assert_eq!(met(4.4, 1.0), 3);
    }

    /// The game itself, from Enter on with the throttle held, for four seconds after the
    /// countdown. How often the car hit something, and how hard the last time.
    fn driven(is_walled: bool) -> (u32, f32) {
        let mut game = Keyed::at_the_title().expect("the game");
        game.app.insert_resource(Heard::default());
        listens(&mut game.app);
        if is_walled {
            let (body, _) = game.body();
            let ahead = body.position + body.rotation * Vec3::NEG_Z * 14.0;
            game.app.world_mut().spawn((
                Transform::from_position(ahead).with_rotation(body.rotation),
                RigidBodyType::Static,
                Collider::cuboid(4.0, 3.0, 0.5),
            ));
        }
        for frame in 0..420 {
            match frame {
                1 => game.press(KeyCode::Enter, true),
                2 => game.press(KeyCode::Enter, false),
                3 => game.press(KeyCode::W, true),
                _ => {}
            }
            game.frame();
        }
        let now = &game.app.world().resource::<Heard>().now;
        (now.met.load(Ordering::Relaxed), now.hit_speed.get())
    }

    #[test]
    fn the_car_of_the_game_is_heard_at_a_wall_and_not_on_the_road() {
        assert_eq!(driven(false), (0, 0.0));
        let (met, speed) = driven(true);
        println!("{met} hits, the last took {speed} m/s");
        assert!((1..6).contains(&met), "{met}");
        assert!(speed > SOFTEST, "{speed}");
    }
}
