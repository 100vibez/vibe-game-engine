//! A player that presses the keys: for the tests, and for the captures.

use vibe_engine::core::WindowReport;
use vibe_engine::prelude::*;

use crate::play::Play;

pub enum Do {
    /// Turns to a point on the ground and walks there.
    Walk(f32, f32),
    /// Turns to look at a point.
    Look(Vec3),
    Press(KeyCode),
    /// Holds a key for some seconds.
    Hold(KeyCode, f32),
    /// Holds a key until the wheel is at this angle.
    Turn(KeyCode, f32),
    Wait(f32),
}

/// How fast the bot turns its view, in radians per second.
const TURN: f32 = 1.8;
const FRAME: f32 = 1.0 / 60.0;

pub struct Bot {
    todo: std::vec::IntoIter<Do>,
    now: Option<Do>,
    down: Option<KeyCode>,
    time: f32,
}

impl Bot {
    pub fn new(todo: Vec<Do>) -> Self {
        let mut todo = todo.into_iter();
        let now = todo.next();
        Self {
            todo,
            now,
            down: None,
            time: 0.0,
        }
    }

    /// Presses what the next frame needs. False when all is done.
    pub fn act(&mut self, world: &mut World) -> bool {
        let Some(now) = &self.now else {
            return false;
        };
        self.time += FRAME;
        let time = self.time;
        let (key, done) = match *now {
            Do::Walk(x, z) => {
                let to = Vec3::new(x, 0.0, z);
                let play = world.resource::<Play>();
                let away = (to - play.feet(world)).with_y(0.0);
                let (yaw, pitch) = ((-away.x).atan2(-away.z), -0.3);
                let off = steer(world, yaw, pitch);
                let done = away.length() < 0.12 || time > 12.0;
                ((off < 0.3 && !done).then_some(KeyCode::W), done)
            }
            Do::Look(at) => {
                let (eye, _) = world.resource::<Play>().view(world);
                let to = (at - eye).normalize_or_zero();
                (
                    None,
                    steer(world, (-to.x).atan2(-to.z), to.y.asin()) < 0.002,
                )
            }
            Do::Press(key) => ((time < 0.05).then_some(key), time > 0.1),
            Do::Hold(key, seconds) => ((time < seconds).then_some(key), time >= seconds),
            Do::Turn(key, angle) => {
                let done = (world.resource::<Play>().angle - angle).abs() < 0.02 || time > 12.0;
                ((!done).then_some(key), done)
            }
            Do::Wait(seconds) => (None, time >= seconds),
        };
        self.press(world, key);
        if done {
            self.now = self.todo.next();
            self.time = 0.0;
        }
        true
    }

    fn press(&mut self, world: &mut World, key: Option<KeyCode>) {
        if self.down == key {
            return;
        }
        if let Some(key) = self.down {
            world.send_event(WindowReport::Key {
                key,
                pressed: false,
            });
        }
        if let Some(key) = key {
            world.send_event(WindowReport::Key { key, pressed: true });
        }
        self.down = key;
    }
}

/// Moves the mouse toward a direction, and returns how far the view was from it.
fn steer(world: &mut World, yaw: f32, pitch: f32) -> f32 {
    let play = world.resource::<Play>();
    let turn = (yaw - play.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    let tilt = pitch - play.pitch;
    let most = TURN * FRAME;
    let (x, y) = (turn.clamp(-most, most), tilt.clamp(-most, most));
    world.send_event(WindowReport::RawMotion {
        x: -x / 0.002,
        y: -y / 0.002,
    });
    turn.abs().max(tilt.abs())
}

/// Room (a): too short from the pedestal; farther back it is a bridge, kept by the lid.
pub fn near_and_far() -> Vec<Do> {
    vec![
        Do::Wait(1.0),
        Do::Walk(1.2, 2.2),
        Do::Look(Vec3::new(0.0, 0.0, -3.0)),
        Do::Wait(1.5),
        Do::Press(KeyCode::E),
        Do::Walk(-0.3, 4.6),
        Do::Look(Vec3::new(-0.3, 0.6, -3.0)),
        Do::Hold(KeyCode::X, 0.8),
        Do::Hold(KeyCode::Z, 0.8),
        Do::Wait(1.5),
        Do::Press(KeyCode::F),
        Do::Wait(1.0),
        Do::Walk(1.0, 2.6),
        Do::Walk(1.0, 0.8),
        Do::Walk(0.0, -0.6),
        Do::Walk(0.0, -6.8),
        Do::Walk(0.0, -9.0),
        Do::Wait(1.5),
    ]
}

/// Room (b): the light goes from the left pedestal to the right one, so the path goes left.
pub fn two_pedestals() -> Vec<Do> {
    vec![
        Do::Wait(1.0),
        Do::Walk(59.4, 4.6),
        Do::Look(Vec3::new(62.0, 0.0, -4.0)),
        Do::Wait(1.0),
        Do::Press(KeyCode::E),
        Do::Walk(60.8, 4.6),
        Do::Press(KeyCode::E),
        Do::Look(Vec3::new(58.0, 0.0, -4.0)),
        Do::Wait(1.5),
        Do::Walk(59.0, 1.6),
        Do::Walk(58.9, 0.6),
        Do::Walk(59.46, -0.6),
        Do::Walk(56.96, -5.7),
        Do::Walk(56.4, -8.6),
        Do::Wait(1.5),
    ]
}

/// Room (c): the wheel turns until its shadow reaches the ledge of the exit.
pub fn wheel() -> Vec<Do> {
    vec![
        Do::Wait(1.0),
        Do::Walk(121.6, 1.6),
        Do::Look(Vec3::new(119.0, 0.0, -3.0)),
        Do::Wait(1.0),
        Do::Turn(KeyCode::Q, 0.6),
        Do::Wait(1.5),
        Do::Walk(121.2, 0.5),
        Do::Walk(120.5, -0.4),
        Do::Walk(117.5, -4.8),
        Do::Walk(117.0, -7.2),
        Do::Wait(1.5),
    ]
}

pub fn route(room: usize) -> Vec<Do> {
    match room {
        0 => near_and_far(),
        1 => two_pedestals(),
        _ => wheel(),
    }
}
