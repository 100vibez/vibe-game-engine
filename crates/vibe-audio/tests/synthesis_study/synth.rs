//! One voice of the study of issue #930: a sound computed from a few numbers, sample by
//! sample, as the thread of the sound device would compute it.
//!
//! This is a prototype for measuring, not the engine's design: the decision record
//! (ADR-0118) describes what the engine would have.

use std::f32::consts::{PI, TAU};

/// The samples per second of everything in the study.
pub const RATE: f32 = 48_000.0;

/// The shortest attack and release, in seconds. An amplitude that jumps is a click; 1 ms
/// from 0 to full is the steepest that the study allows.
pub const SHORTEST_RAMP: f32 = 0.001;

/// The form of one period of the wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    /// High for `duty` of the period, low for the rest.
    Square,
    Triangle,
    Saw,
    Sine,
    /// A new random value at each period: noise whose colour follows the pitch.
    Noise,
}

/// How the loudness of a voice rises and falls, in seconds and a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub attack: f32,
    pub decay: f32,
    /// The level after the decay, 0 to 1.
    pub sustain: f32,
    /// How long the sustain lasts. Infinite for a note that waits for its end.
    pub hold: f32,
    pub release: f32,
}

/// The description of an effect, or of an instrument of a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub wave: Wave,
    /// The share of the period that a square wave is high, and its change per second.
    pub duty: f32,
    pub duty_slide: f32,
    /// The pitch at the start, in Hz, and its slide in octaves per second.
    pub pitch: f32,
    pub slide: f32,
    /// A factor on the pitch from `jump_time` on: 1.5 is a fifth up.
    pub jump: f32,
    pub jump_time: f32,
    /// Vibrato: its depth in semitones and its rate in Hz.
    pub vibrato_depth: f32,
    pub vibrato_rate: f32,
    pub envelope: Envelope,
    /// A low-pass filter: its cutoff in Hz (0 is none), its slide in octaves per second, and
    /// its resonance from 0 to about 0.9.
    pub cutoff: f32,
    pub cutoff_slide: f32,
    pub resonance: f32,
    /// The pitch, the jump and the duty start again every `repeat` seconds; 0 is never.
    pub repeat: f32,
    pub volume: f32,
}

impl Effect {
    /// A square wave of `pitch` with a short envelope and nothing else.
    pub fn plain(wave: Wave, pitch: f32) -> Self {
        Self {
            wave,
            duty: 0.5,
            duty_slide: 0.0,
            pitch,
            slide: 0.0,
            jump: 1.0,
            jump_time: 0.0,
            vibrato_depth: 0.0,
            vibrato_rate: 0.0,
            envelope: Envelope {
                attack: 0.005,
                decay: 0.05,
                sustain: 0.6,
                hold: 0.1,
                release: 0.05,
            },
            cutoff: 0.0,
            cutoff_slide: 0.0,
            resonance: 0.0,
            repeat: 0.0,
            volume: 0.5,
        }
    }

    /// The same effect with the changes of `vary`, drawn from `seed`. One seed gives one
    /// sound, so a replay or a test hears the same.
    pub fn varied(&self, vary: &Vary, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let mut effect = *self;
        effect.pitch *= (vary.pitch * random.signed() / 12.0).exp2();
        effect.slide *= 1.0 + vary.slide * random.signed();
        effect.envelope.hold *= 1.0 + vary.length * random.signed();
        effect.cutoff *= (vary.cutoff * random.signed()).exp2();
        effect
    }
}

/// How much each play of an effect may differ, at most, up and down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vary {
    /// In semitones.
    pub pitch: f32,
    /// A share of the slide.
    pub slide: f32,
    /// A share of the hold.
    pub length: f32,
    /// In octaves.
    pub cutoff: f32,
}

/// A small generator of random numbers (xorshift64*), the same on every machine.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        // A seed of 0 would give only zeros.
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// A number in [-1, 1).
    pub fn signed(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        bits as f32 / (1u64 << 23) as f32 - 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Hold,
    Release,
    Done,
}

/// One playing voice.
pub struct Voice {
    effect: Effect,
    stage: Stage,
    level: f32,
    /// The samples spent in the stage.
    in_stage: f32,
    /// The level at the start of the release or of an attack again.
    from: f32,
    phase: f32,
    pitch: f32,
    duty: f32,
    noise: f32,
    random: Random,
    vibrato_phase: f32,
    since_repeat: f32,
    jumped: bool,
    filter: Filter,
}

impl Voice {
    pub fn new(effect: Effect, seed: u64) -> Self {
        Self {
            effect,
            stage: Stage::Attack,
            level: 0.0,
            in_stage: 0.0,
            from: 0.0,
            phase: 0.0,
            pitch: effect.pitch,
            duty: effect.duty,
            noise: 0.0,
            random: Random::new(seed),
            vibrato_phase: 0.0,
            since_repeat: 0.0,
            jumped: false,
            filter: Filter::new(effect.cutoff, effect.resonance),
        }
    }

    /// Starts a note of `pitch` again from the level where the voice is, so a note that
    /// follows another gives no click.
    pub fn note_on(&mut self, pitch: f32) {
        self.effect.pitch = pitch;
        self.pitch = pitch;
        self.duty = self.effect.duty;
        self.from = self.level;
        self.stage = Stage::Attack;
        self.in_stage = 0.0;
        self.since_repeat = 0.0;
        self.jumped = false;
    }

    /// Ends the note: the voice falls to silence in its release.
    pub fn note_off(&mut self) {
        if matches!(self.stage, Stage::Release | Stage::Done) {
            return;
        }
        self.from = self.level;
        self.stage = Stage::Release;
        self.in_stage = 0.0;
    }

    /// The level of the envelope after the last sample.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// The next sample, or `None` once the release has ended.
    pub fn next_sample(&mut self) -> Option<f32> {
        if self.stage == Stage::Done {
            return None;
        }
        self.envelope();
        self.move_pitch();
        let wave = self.oscillator();
        let filtered = self.filter.next(wave);
        Some(filtered * self.level * self.effect.volume)
    }

    fn envelope(&mut self) {
        let env = self.effect.envelope;
        let seconds = self.in_stage / RATE;
        self.in_stage += 1.0;
        let (level, length) = match self.stage {
            Stage::Attack => {
                let attack = env.attack.max(SHORTEST_RAMP);
                (self.from + (1.0 - self.from) * seconds / attack, attack)
            }
            Stage::Decay => {
                let decay = env.decay.max(SHORTEST_RAMP);
                (1.0 - (1.0 - env.sustain) * seconds / decay, decay)
            }
            Stage::Hold => (env.sustain, env.hold),
            Stage::Release => {
                let release = env.release.max(SHORTEST_RAMP);
                (self.from * (1.0 - seconds / release), release)
            }
            Stage::Done => (0.0, f32::INFINITY),
        };
        self.level = level.clamp(0.0, 1.0);
        if seconds + 1.0 / RATE >= length {
            self.next_stage();
        }
    }

    fn next_stage(&mut self) {
        self.from = self.level;
        self.in_stage = 0.0;
        self.stage = match self.stage {
            Stage::Attack => Stage::Decay,
            Stage::Decay => Stage::Hold,
            Stage::Hold => Stage::Release,
            Stage::Release | Stage::Done => {
                self.level = 0.0;
                Stage::Done
            }
        };
    }

    fn move_pitch(&mut self) {
        let effect = &self.effect;
        self.since_repeat += 1.0 / RATE;
        if effect.repeat > 0.0 && self.since_repeat >= effect.repeat {
            self.since_repeat = 0.0;
            self.pitch = effect.pitch;
            self.duty = effect.duty;
            self.jumped = false;
        }
        if !self.jumped && effect.jump != 1.0 && self.since_repeat >= effect.jump_time {
            self.jumped = true;
            self.pitch *= effect.jump;
        }
        if effect.slide != 0.0 {
            self.pitch *= (effect.slide / RATE).exp2();
        }
        self.duty = (self.duty + effect.duty_slide / RATE).clamp(0.05, 0.95);
        self.filter.slide(effect.cutoff_slide);
    }

    fn oscillator(&mut self) -> f32 {
        let mut pitch = self.pitch.clamp(1.0, RATE * 0.45);
        if self.effect.vibrato_depth > 0.0 {
            self.vibrato_phase = (self.vibrato_phase + self.effect.vibrato_rate / RATE).fract();
            let bend = self.effect.vibrato_depth / 12.0 * (TAU * self.vibrato_phase).sin();
            pitch *= bend.exp2();
        }
        let step = pitch / RATE;
        let t = self.phase;
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.noise = self.random.signed();
        }
        match self.effect.wave {
            Wave::Square => square(t, step, self.duty),
            Wave::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
            Wave::Saw => 2.0 * t - 1.0 - blep(t, step),
            Wave::Sine => (TAU * t).sin(),
            Wave::Noise => self.noise,
        }
    }
}

/// A square wave whose two edges are smoothed over two samples (polynomial band-limited
/// steps), so that a high note does not fold back into low frequencies.
fn square(t: f32, step: f32, duty: f32) -> f32 {
    let naive = if t < duty { 1.0 } else { -1.0 };
    naive + blep(t, step) - blep((t + 1.0 - duty).fract(), step)
}

/// The correction of a step at the phase 0, for a phase `t` that moves by `step`.
fn blep(t: f32, step: f32) -> f32 {
    if t < step {
        let x = t / step;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - step {
        let x = (t - 1.0) / step;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// A resonant low-pass filter in the topology-preserving form of a state-variable filter
/// (Zavalishin, "The Art of VA Filter Design", 2012), whose cutoff can move while it runs.
struct Filter {
    on: bool,
    cutoff: f32,
    damping: f32,
    a: [f32; 3],
    state: [f32; 2],
    until_update: u32,
}

/// The samples between two updates of the coefficients of a moving filter.
const FILTER_UPDATE: u32 = 16;

impl Filter {
    fn new(cutoff: f32, resonance: f32) -> Self {
        let mut filter = Self {
            on: cutoff > 0.0,
            cutoff,
            damping: 2.0 - 2.0 * resonance.clamp(0.0, 0.95),
            a: [0.0; 3],
            state: [0.0; 2],
            until_update: 0,
        };
        filter.update();
        filter
    }

    fn update(&mut self) {
        let g = (PI * self.cutoff.clamp(20.0, RATE * 0.45) / RATE).tan();
        let a1 = 1.0 / (1.0 + g * (g + self.damping));
        self.a = [a1, g * a1, g * g * a1];
    }

    fn slide(&mut self, octaves_per_second: f32) {
        if !self.on || octaves_per_second == 0.0 {
            return;
        }
        self.cutoff *= (octaves_per_second / RATE).exp2();
        if self.until_update == 0 {
            self.update();
            self.until_update = FILTER_UPDATE;
        }
        self.until_update -= 1;
    }

    fn next(&mut self, input: f32) -> f32 {
        if !self.on {
            return input;
        }
        let [a1, a2, a3] = self.a;
        let [ic1, ic2] = self.state;
        let v3 = input - ic2;
        let v1 = a1 * ic1 + a2 * v3;
        let v2 = ic2 + a2 * ic1 + a3 * v3;
        self.state = [2.0 * v1 - ic1, 2.0 * v2 - ic2];
        v2
    }
}
