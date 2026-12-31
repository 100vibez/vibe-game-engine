//! What is heard of the car: the engine, the iron grate, the engine once more from the rock
//! at the left, and the tyres on the wet road. The game writes what the car does now, and
//! the thread of the sound device reads it.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use super::bed::{Bed, Playing};
use super::iron::Hit;
use super::motor::Cylinders;
use super::parts::{decibels, Echo, Glide, Low, Noise};
use super::rushes::{Falling, Sliding};
use super::splash::Splash;
use super::wall::Blows;
use super::whistle::Whistle;

/// The turns of the engine in a minute when nothing is asked of it.
pub const IDLE: f32 = 950.0;
/// The seconds from the moment in which an axle is on the iron to its hit. The game tells
/// of an axle up to a frame late, and the second hit must still be in time for the first.
pub const HIT_DELAY: f32 = 0.04;
/// The frames between two readings of what the game wrote.
const READ_EVERY: u32 = 64;
/// How far the tyres go down for the iron, and the seconds in which they come back.
const DUCKED: (f32, f32) = (-5.0, 0.12);

/// A number that the game writes and the sound reads.
#[derive(Debug, Default)]
pub struct Number(AtomicU32);

impl Number {
    /// Writes the number.
    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }

    /// Reads the number.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// What the car does now.
#[derive(Debug, Default)]
pub struct Now {
    /// The turns of the engine in a minute.
    pub rpm: Number,
    /// What of the drive reaches the wheels, from 0 to 1.
    pub torque: Number,
    /// The drive is cut for a shift.
    pub cut: AtomicBool,
    /// The speed over the ground, in m/s.
    pub speed: Number,
    /// How much of its weight the car puts on the wet road, 1 when it stands.
    pub wet_load: Number,
    /// How much the tyres slide on it, from 0 to 1.
    pub slide: Number,
    /// The water that falls beside the road: how loud, how many metres away, and from -1 at
    /// the left to 1 at the right.
    pub fall: Number,
    pub fall_away: Number,
    pub fall_side: Number,
    /// How much of the engine the rock at the left gives back, from 0 to 1.
    pub rock: Number,
    /// The seconds that the sound needs to the rock and back.
    pub rock_delay: Number,
    /// The ear is in the car.
    pub inside: AtomicBool,
    /// Whether the drive is paused: the car is silent then, and what stands beside the road is
    /// not.
    pub paused: AtomicBool,
    /// How far the sound of the car has gone while it is put back on the road, from 0 to 1.
    pub dark: Number,
    /// The moments in which the front and the rear axle were on the iron, in microseconds
    /// of the time of the game. 0 before the first.
    pub hits: [AtomicU64; 2],
    /// The same for the moments in which an axle came into a pool, and how strong its slap
    /// is: 1 for a wheel with its rest load at 16 m/s.
    pub pools: [AtomicU64; 2],
    pub slaps: [Number; 2],
    /// How often the body of the car hit something, how much speed the last hit took, in m/s,
    /// and from -1 at the left to 1 at the right where it was.
    pub met: AtomicU32,
    pub hit_speed: Number,
    pub hit_side: Number,
    /// Raised by one when the car is put back: hits that are still to come are forgotten.
    pub resets: AtomicU32,
}

/// The values of [`Now`] as they were last read.
#[derive(Debug, Clone, Copy, Default)]
struct Read {
    rpm: f32,
    torque: f32,
    cut: bool,
    speed: f32,
    wet_load: f32,
    slide: f32,
    /// How loud, how far and at which side.
    fall: [f32; 3],
    rock: f32,
    rock_delay: f32,
    paused: bool,
    dark: f32,
    inside: bool,
}

/// Makes the frames of the sound.
#[derive(Debug, Clone)]
pub struct Mixer {
    rate: f32,
    /// The frames given so far.
    frame: u64,
    read: Read,
    motor: Cylinders,
    hits: [Option<Hit>; 2],
    /// The hits of the game that were seen, and the resets.
    seen: [u64; 2],
    /// The splashes, three for each axle: the next pool comes before the last one is quiet.
    splashes: [Option<Splash>; 6],
    seen_pools: [u64; 2],
    splashed: usize,
    blows: Blows,
    resets: u32,
    /// Which frame the start of the game's time is, as the first of two hits set it.
    began: Option<f64>,
    echo: Echo,
    rock: Glide,
    rock_delay: Glide,
    rock_tone: [Low; 2],
    noise: Noise,
    wash: Glide,
    wash_tone: [Low; 2],
    wash_floor: Low,
    wind: Glide,
    wind_tone: [Low; 2],
    whistle: Whistle,
    ducked: Glide,
    drives: Glide,
    sliding: Sliding,
    falling: Falling,
    bed: Option<Playing>,
    inside: Glide,
    still: [Low; 2],
}

impl Mixer {
    /// A mixer for an output of `rate` frames a second. What `now` holds is the start.
    pub fn new(now: &Now, rate: u32) -> Self {
        let rate = rate as f32;
        Self {
            rate,
            frame: 0,
            read: Read::default(),
            motor: Cylinders::new(IDLE, rate),
            hits: [None, None],
            seen: [0, 1].map(|axle: usize| now.hits[axle].load(Ordering::Relaxed)),
            splashes: Default::default(),
            seen_pools: [0, 1].map(|axle: usize| now.pools[axle].load(Ordering::Relaxed)),
            splashed: 0,
            blows: Blows::new(now.met.load(Ordering::Acquire), rate),
            resets: now.resets.load(Ordering::Relaxed),
            began: None,
            echo: Echo::new(0.1, rate),
            rock: Glide::new(0.0, 0.05, rate),
            rock_delay: Glide::new(now.rock_delay.get(), 0.08, rate),
            rock_tone: [Low::default(); 2],
            noise: Noise(0x2545_f491),
            wash: Glide::new(0.0, 0.04, rate),
            wash_tone: [Low::default(); 2],
            wash_floor: Low::default(),
            wind: Glide::new(0.0, 0.1, rate),
            wind_tone: [Low::default(); 2],
            whistle: Whistle::new(rate),
            ducked: Glide::new(1.0, DUCKED.1 / 3.0, rate),
            // Two thirds of the way into a pause, and out of it, in 60 ms.
            drives: Glide::new(1.0, 0.06, rate),
            sliding: Sliding::new(rate),
            falling: Falling::new(rate),
            bed: None,
            // From one ear to the other in 80 ms.
            inside: Glide::new(0.0, 0.08 / 3.0, rate),
            still: [Low::default(); 2],
        }
    }

    /// With a recording that is heard under everything else.
    #[must_use]
    pub fn over(mut self, bed: Option<Arc<Bed>>) -> Self {
        self.bed = bed.map(|bed| Playing::new(bed, self.rate));
        self
    }

    /// Takes over what the game wrote.
    fn read(&mut self, now: &Now) {
        self.read = Read {
            rpm: now.rpm.get().clamp(300.0, 9000.0),
            torque: now.torque.get().clamp(0.0, 1.0),
            cut: now.cut.load(Ordering::Relaxed),
            speed: now.speed.get().abs(),
            wet_load: now.wet_load.get().clamp(0.0, 1.5),
            slide: now.slide.get().clamp(0.0, 1.0),
            fall: [
                now.fall.get().clamp(0.0, 2.0),
                now.fall_away.get().max(0.0),
                now.fall_side.get().clamp(-1.0, 1.0),
            ],
            rock: now.rock.get().clamp(0.0, 1.0),
            rock_delay: now.rock_delay.get().clamp(0.012, 0.085),
            paused: now.paused.load(Ordering::Relaxed),
            dark: now.dark.get().clamp(0.0, 1.0),
            inside: now.inside.load(Ordering::Relaxed),
        };
        let met = now.met.load(Ordering::Acquire);
        self.blows
            .read(met, now.hit_speed.get(), now.hit_side.get());
        let resets = now.resets.load(Ordering::Relaxed);
        if resets != self.resets {
            self.resets = resets;
            self.began = None;
            // What rings goes on; what was still to come does not.
            let hits = self.hits.iter_mut();
            hits.for_each(|hit| *hit = hit.take().filter(Hit::has_begun));
            let splashes = self.splashes.iter_mut();
            splashes.for_each(|splash| *splash = splash.take().filter(Splash::has_begun));
        }
        for axle in 0..2 {
            let at = now.hits[axle].load(Ordering::Relaxed);
            if at != std::mem::replace(&mut self.seen[axle], at) && at != 0 {
                self.hits[axle] = Some(Hit::new(axle == 1, self.wait_for(at), self.rate));
            }
            let at = now.pools[axle].load(Ordering::Relaxed);
            if at != std::mem::replace(&mut self.seen_pools[axle], at) && at != 0 {
                let wait = self.wait_for(at);
                let strength = now.slaps[axle].get().clamp(0.0, 2.0);
                self.splashes[self.splashed % 6] = Some(Splash::new(strength, wait, self.rate));
                self.splashed += 1;
            }
        }
    }

    /// The frames until what an axle did at `at` microseconds of the game is heard. The
    /// second of two is as far from the first as the axles were in the game, whenever its
    /// news came.
    fn wait_for(&mut self, at: u64) -> u64 {
        let at = at as f64 / 1.0e6 * f64::from(self.rate);
        let soon = self.frame as f64 + f64::from(HIT_DELAY * self.rate);
        let planned = self.began.map(|began| began + at);
        let start = match planned {
            Some(start) if (soon - start).abs() < f64::from(HIT_DELAY * self.rate) => start,
            _ => soon,
        };
        self.began = Some(start - at);
        (start - self.frame as f64).round().max(0.0) as u64
    }

    /// The next frame: the left and the right sample.
    pub fn frame(&mut self, now: &Now) -> [f32; 2] {
        if self.frame.is_multiple_of(u64::from(READ_EVERY)) {
            self.read(now);
        }
        self.frame += 1;
        let read = self.read;
        let inside = self.inside.to(f32::from(u8::from(read.inside)));
        let of = |outside: f32, in_the_car: f32| outside + (in_the_car - outside) * inside;
        let motor = self.motor.next(read.rpm, read.torque, read.cut);
        let (tail, intake) = (of(1.0, 0.5), of(0.8, 1.13));
        let straight = motor.outlets.map(|x| x * tail);
        let middle = motor.intake * intake;
        let iron = self.iron();
        let rock = self.rock(motor.outlets[0] + motor.outlets[1] + motor.intake, read);
        let tyres = self.wash(read, inside);
        let wind = self.wind(read.speed, inside);
        let beside = of(1.0, 0.355);
        let [near, far] = [0, 1].map(|side| tyres[side] * beside + wind[side]);
        let water = self.water() * beside;
        let slide = self.sliding.next(read.slide, self.rate) * beside;
        let [loud, away, side] = read.fall;
        let fall = self.falling.next(loud, away, side, self.rate);
        // The windows keep more of it out than of what the wheels bring into the body.
        let bed = self.bed.as_mut().map_or([0.0; 2], Playing::next);
        let around = [0, 1].map(|side| fall[side] * beside + bed[side] * of(1.0, 0.25));
        let iron = iron * of(1.0, 0.8);
        // The two outlets are a little apart, and the rock is at the left.
        let left = straight[0] + straight[1] * 0.75 + middle + iron + rock * beside + near;
        // The pools are at the right.
        let left = left + water * 0.5 + slide;
        let right =
            straight[1] + straight[0] * 0.75 + middle + iron + rock * 0.35 * beside + far + water;
        let right = right + slide;
        let drives = self
            .drives
            .to(if read.paused { 0.0 } else { 1.0 - read.dark });
        let (blow, hit) = self.blows.next(inside);
        // The rest of the car steps back for a hit, and further where the engine is louder.
        let under = 1.0 - of(0.7, 0.5) * hit;
        let [left, right] = [left * under + blow[0], right * under + blow[1]];
        let mut frame = [left * drives + around[0], right * drives + around[1]];
        for (sample, still) in frame.iter_mut().zip(&mut self.still) {
            // The pulses push one way only. What does not move is not heard, and would take
            // room from what is.
            *sample -= still.next(*sample, 28.0, self.rate);
            *sample = held(*sample * LEVEL);
        }
        frame
    }

    /// The hits that sound now.
    fn iron(&mut self) -> f32 {
        let mut sum = 0.0;
        let mut is_struck = false;
        for hit in &mut self.hits {
            let Some(sounding) = hit else {
                continue;
            };
            match sounding.next() {
                Some(sample) => sum += sample,
                None => *hit = None,
            }
            is_struck |= hit.as_ref().is_some_and(Hit::has_begun);
        }
        if is_struck {
            self.ducked.now = decibels(DUCKED.0);
        }
        sum
    }

    /// The splashes that sound now.
    fn water(&mut self) -> f32 {
        let mut sum = 0.0;
        for splash in &mut self.splashes {
            match splash.as_mut().and_then(Splash::next) {
                Some(sample) => sum += sample,
                None => *splash = None,
            }
        }
        sum
    }

    /// The engine from the rock at the left: later, duller and 14 dB lower.
    fn rock(&mut self, engine: f32, read: Read) -> f32 {
        let delay = self.rock_delay.to(read.rock_delay);
        let late = self.echo.next(engine * 0.5, delay * self.rate);
        let once = self.rock_tone[0].next(late, 3000.0, self.rate);
        let dull = self.rock_tone[1].next(once, 3000.0, self.rate);
        dull * self.rock.to(read.rock) * decibels(-14.0)
    }

    /// The tyres on the wet road, brighter the faster the car goes.
    fn wash(&mut self, read: Read, inside: f32) -> [f32; 2] {
        let rolling = ((read.speed - 0.5) / 4.5).clamp(0.0, 1.0);
        let fast = (read.speed / 25.0).min(1.0);
        let level = self.wash.to(rolling * (0.45 + 0.55 * fast) * read.wet_load);
        let ducked = self.ducked.to(1.0);
        let bright = 1500.0 + 6500.0 * fast;
        let top = bright + (bright.min(2400.0) - bright) * inside;
        let mut sides = [0.0; 2];
        for (side, tone) in self.wash_tone.iter_mut().enumerate() {
            let hiss = tone.next(self.noise.next(), top, self.rate);
            sides[side] = hiss * level * ducked * WASH;
        }
        // Without the rumble at the bottom it is water, not wind.
        let floor = f32::midpoint(sides[0], sides[1]);
        let floor = self.wash_floor.next(floor, 380.0, self.rate);
        sides.map(|side| side - floor)
    }
}

impl Mixer {
    /// The wind, from 8 m/s on and in full at 38. In the car the broad part is 9 dB lower, and
    /// the pillar beside the driver whistles a little.
    fn wind(&mut self, speed: f32, inside: f32) -> [f32; 2] {
        let level = self.wind.to(((speed - 8.0) / 30.0).clamp(0.0, 1.0)) * WIND;
        let whistle = self.whistle.next(speed, self.rate) * inside;
        let broad = 1.0 - 0.645 * inside;
        let mut sides = [0.0; 2];
        for (side, tone) in sides.iter_mut().zip(&mut self.wind_tone) {
            *side = (tone.next(self.noise.next(), 650.0, self.rate) * broad + whistle) * level;
        }
        sides
    }
}

/// The level of the whole.
const LEVEL: f32 = 0.34;
/// The level of the tyres.
const WASH: f32 = 0.3;
/// The level of the wind at its loudest.
const WIND: f32 = 1.6;
/// The highest sample: 3 dB below the top.
const TOP: f32 = 0.707;

/// Keeps a sample below the top. Up to half of it nothing changes, and from there on it
/// comes nearer and nearer to the top.
fn held(sample: f32) -> f32 {
    let half = TOP / 2.0;
    let over = sample.abs() - half;
    if over <= 0.0 {
        return sample;
    }
    (half + half * (over / half).tanh()).copysign(sample)
}
