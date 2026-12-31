//! The eight cylinders: four pulses for each turn of the crank, through two outlets.

use super::mixer::IDLE;
use super::parts::{Glide, Low, Noise, Ring};

/// The pulses for each turn of the crank.
const PULSES: f32 = 4.0;
/// How strong the pulses of the eight cylinders are. They differ a little, which gives the
/// growl under the note.
const CYLINDERS: [f32; 8] = [1.0, 0.82, 0.94, 0.78, 0.97, 0.88, 0.8, 0.92];
/// The seconds in which the load of the engine follows.
const LOAD_TIME: f32 = 0.045;
/// The bright edge of the sound comes in over these turns in a minute.
const EDGE: (f32, f32) = (5200.0, 7600.0);

/// What the engine gives in one sample.
#[derive(Debug, Clone, Copy, Default)]
pub struct Motor {
    /// The left and the right outlet at the tail.
    pub outlets: [f32; 2],
    /// The air that goes in behind the seats.
    pub intake: f32,
}

impl Motor {
    /// All of it, so many times as loud.
    pub fn at(self, level: f32) -> Self {
        Self {
            outlets: self.outlets.map(|outlet| outlet * level),
            intake: self.intake * level,
        }
    }
}

/// The engine.
#[derive(Debug, Clone)]
pub struct Cylinders {
    rate: f32,
    /// How far it is to the next pulse, from 0 to 1.
    phase: f32,
    fired: usize,
    load: Glide,
    cut: Glide,
    turns: Glide,
    /// The seconds since the last pulse, and its strength.
    since: f32,
    strength: f32,
    pipes: [[Ring; 3]; 2],
    shoulder: [Ring; 2],
    breath: Low,
    edge: Low,
    noise: Noise,
}

impl Cylinders {
    /// An engine at rest at the turns `rpm`.
    pub fn new(rpm: f32, rate: f32) -> Self {
        let pipes = |tune: f32| {
            [
                Ring::new(88.0 * tune, 0.075, 0.95, rate),
                Ring::new(176.0 * tune, 0.05, 0.6, rate),
                Ring::new(415.0 * tune, 0.022, 0.32, rate),
            ]
        };
        Self {
            rate,
            phase: 0.0,
            fired: 0,
            load: Glide::new(0.0, LOAD_TIME, rate),
            cut: Glide::new(1.0, 0.0015, rate),
            turns: Glide::new(rpm, 0.012, rate),
            since: 1.0,
            strength: 0.0,
            pipes: [pipes(1.0), pipes(1.045)],
            shoulder: [
                Ring::new(290.0, 0.03, 0.5, rate),
                Ring::new(610.0, 0.018, 0.35, rate),
            ],
            breath: Low::default(),
            edge: Low::default(),
            noise: Noise(0x9e37_79b9),
        }
    }

    /// The pulses that were fired since the start.
    #[cfg(test)]
    pub fn fired(&self) -> usize {
        self.fired
    }

    /// The next sample at the turns `rpm`, with `torque` from 0 to 1 at the wheels. In the
    /// `cut` of a shift the drive is 16 dB lower.
    pub fn next(&mut self, rpm: f32, torque: f32, cut: bool) -> Motor {
        let turns = self.turns.to(rpm);
        let load = self.load.to(torque);
        let cut = self.cut.to(if cut { 0.158 } else { 1.0 });
        self.phase += PULSES * turns / 60.0 / self.rate;
        let mut strike = 0.0;
        let mut outlet = self.fired % 2;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.strength = CYLINDERS[self.fired % CYLINDERS.len()];
            self.fired += 1;
            outlet = self.fired % 2;
            self.since = 0.0;
            strike = self.strength;
        }
        self.since += 1.0 / self.rate;
        // The pulse itself keeps its length, however close the next one is.
        let open = (-self.since / 0.0022).exp() * self.strength;
        let hiss = self.noise.next();
        let driven = load * cut;
        // The growl of the compression runs on under a lift. The drive is on top of it. The
        // low tones of the pipes die between slow pulses and work against fast ones, so each
        // pulse is stronger when they come faster: the engine gets louder with its turns.
        let fast = ((turns - IDLE) / 7000.0).clamp(0.0, 1.0);
        let growl = cut * 0.4;
        let push = 0.7 + 1.5 * fast;
        let blow = strike * push * (growl + 0.62 * driven);
        let bright = ((turns - EDGE.0) / (EDGE.1 - EDGE.0)).clamp(0.0, 1.0);
        let rough = self
            .edge
            .next(open * hiss, 3400.0 + 3600.0 * bright, self.rate);
        let edge = (rough * 0.9 + open * 0.3) * (0.15 + 0.85 * bright) * driven;
        let mut outlets = [0.0; 2];
        for (side, pipes) in self.pipes.iter_mut().enumerate() {
            // Each pulse leaves through both pipes, more through its own.
            let share = if side == outlet { 1.0 } else { 0.72 };
            let blown: f32 = pipes.iter_mut().map(|pipe| pipe.next(blow * share)).sum();
            outlets[side] = blown + edge * share;
        }
        let air = self
            .breath
            .next(open * (0.5 + 0.7 * hiss), 1500.0, self.rate);
        let breathing = push * driven * (0.25 + 0.75 * (turns / 7000.0).min(1.0));
        let hollow: f32 = (self.shoulder.iter_mut())
            .map(|ring| ring.next(strike * breathing))
            .sum();
        Motor {
            outlets,
            intake: hollow * 0.4 + air * breathing * 1.2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_level_turns_all_of_the_engine_and_1_leaves_it_as_it_is() {
        let mut engine = Cylinders::new(IDLE, 48_000.0);
        for _ in 0..48_000 {
            let motor = engine.next(5000.0, 1.0, false);
            let parts = |motor: Motor| [motor.outlets[0], motor.outlets[1], motor.intake];
            assert_eq!(parts(motor.at(1.0)), parts(motor));
            assert_eq!(parts(motor.at(0.5)), parts(motor).map(|part| part * 0.5));
        }
    }
}
