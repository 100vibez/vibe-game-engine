//! The gearbox and the speed of the engine: what the dial, the screen and the sound read.
//!
//! The car speeds up by the table of its build sheet, whatever the gear. The gearbox says
//! which of its seven ratios would be engaged at that speed and how fast the engine turns
//! with it, and it takes the drive away for the 90 ms of a change. At full throttle it
//! changes up at 8,000 turns, as the sheet has it. With less throttle it changes earlier,
//! which the sheet does not say: at 75 km/h with the throttle released the car is in
//! third at 3,900 turns and not in first at 7,500.

use crate::car::TYRES;

/// The seven ratios, and the ratio of the final drive. The final drive is that of the build
/// sheet, 4.25 for a rear tyre of 0.35 m, made shorter for the tyre of 0.406 m that the body
/// has: the engine turns as fast at every speed as the sheet has it.
pub const RATIOS: ([f32; 7], f32) = ([3.10, 2.14, 1.62, 1.28, 1.05, 0.89, 0.78], 4.93);
/// The speeds of the engine, in turns a minute: where it idles, where the gearbox changes
/// up, and what it does not pass.
pub const TURNS: (f32, f32, f32) = (950.0, 8000.0, 8400.0);
/// The seconds without drive in a change.
pub const CUT: f32 = 0.09;
/// With the throttle released the gearbox changes up at this speed of the engine. With
/// more throttle it waits longer, to 8,000 at full throttle.
const UP_RELEASED: f32 = 4800.0;
/// The gearbox changes down when the engine would turn slower than this in the lower gear:
/// with the throttle released, and at full throttle, where it gives the lower gear at once.
const DOWN_UNDER: (f32, f32) = (3000.0, 4800.0);
/// The seconds that the gearbox keeps a gear after a change, under 8,000 turns.
const KEEPS: f32 = 0.6;
/// The seconds in which the engine follows the wheels: its own weight.
const FOLLOWS: f32 = 0.06;

/// What is engaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gear {
    /// One of the seven ratios, from 1.
    Forward(u8),
    /// The car goes backwards.
    Reverse,
}

impl Default for Gear {
    fn default() -> Self {
        Self::Forward(1)
    }
}

impl Gear {
    /// What the screen shows for it.
    #[must_use]
    pub fn shown(self) -> String {
        match self {
            Self::Forward(gear) => gear.to_string(),
            Self::Reverse => "R".to_owned(),
        }
    }
}

/// How fast the engine turns with a ratio engaged at a speed of the car in m/s, in turns a
/// minute.
#[must_use]
pub fn turns(gear: u8, speed: f32) -> f32 {
    let ratio = RATIOS.0[usize::from(gear.clamp(1, 7)) - 1] * RATIOS.1;
    speed.abs() / TYRES.1 * ratio * 60.0 / std::f32::consts::TAU
}

/// The gearbox.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gearbox {
    /// What is engaged. In a change it is still the gear that is left.
    pub gear: Gear,
    /// The seconds that are left of a change, and the gear that comes.
    pub change: Option<(f32, u8)>,
    /// How fast the engine turns, in turns a minute.
    pub rpm: f32,
    /// The seconds since the last change.
    since: f32,
}

impl Default for Gearbox {
    fn default() -> Self {
        Self {
            gear: Gear::Forward(1),
            change: None,
            rpm: TURNS.0,
            since: KEEPS,
        }
    }
}

impl Gearbox {
    /// One step. `speed` is along the nose in m/s, `backwards` says that the driver drives
    /// backwards. Returns whether the engine drives the wheels in this step.
    pub fn step(&mut self, speed: f32, throttle: f32, backwards: bool, step: f32) -> bool {
        if backwards || speed < -0.5 {
            self.gear = Gear::Reverse;
            self.change = None;
        } else if self.gear == Gear::Reverse {
            self.gear = Gear::Forward(1);
        }
        let Gear::Forward(gear) = self.gear else {
            self.follow(turns(1, speed), throttle, step);
            return true;
        };
        if let Some((left, next)) = self.change {
            // In the change the engine falls or rises to where the gear that comes has it.
            self.follow(turns(next, speed), 0.0, step);
            self.change = Some((left - step, next));
            if left - step <= 0.0 {
                self.gear = Gear::Forward(next);
                self.change = None;
                self.since = 0.0;
            }
            return false;
        }
        self.since += step;
        let now = turns(gear, speed);
        let pedal = throttle.clamp(0.0, 1.0);
        let up = UP_RELEASED + (TURNS.1 - UP_RELEASED) * pedal;
        let down = DOWN_UNDER.0 + (DOWN_UNDER.1 - DOWN_UNDER.0) * pedal;
        let may = self.since >= KEEPS;
        if gear < 7 && (now >= TURNS.1 || (may && now >= up)) {
            self.change = Some((CUT, gear + 1));
        } else if gear > 1 && may && turns(gear - 1, speed) < down {
            self.change = Some((CUT, gear - 1));
        }
        self.follow(now, throttle, step);
        true
    }

    /// Moves the speed of the engine towards that of the wheels. At a standstill the clutch
    /// slips: the engine idles, and rises a little with the throttle.
    fn follow(&mut self, wheels: f32, throttle: f32, step: f32) {
        let slipping = TURNS.0 + 1600.0 * throttle.clamp(0.0, 1.0);
        let wanted = wheels.max(slipping).min(TURNS.2);
        self.rpm += (wanted - self.rpm) * (1.0 - (-step / FOLLOWS).exp());
    }
}

/// Where the needle of the dial is for a speed of the engine, in degrees: clockwise from
/// twelve, as the driver sees it.
#[must_use]
pub fn needle(rpm: f32) -> f32 {
    -132.0 + 264.0 * (rpm / TURNS.2).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dial_reads_the_four_bench_states_of_its_sheet() {
        // The sheet of the drive screen: idle; 12 m/s in first; 96 km/h in third; and
        // 310 km/h in seventh.
        assert!((needle(950.0) + 102.1).abs() < 0.05);
        let iron = turns(1, 12.0);
        assert!(
            (iron - 4314.0).abs() < 1.5 && (needle(iron) - 3.6).abs() < 0.05,
            "{iron}"
        );
        let third = turns(3, 96.0 / 3.6);
        assert!(
            (third - 5009.0).abs() < 3.0 && (needle(third) - 25.4).abs() < 0.1,
            "{third}"
        );
        let top = turns(7, 86.0);
        assert!(
            (top - 7778.0).abs() < 1.5 && (needle(top) - 112.5).abs() < 0.05,
            "{top}"
        );
        // Red begins at 7,600: tick 38 of 42.
        assert!((needle(7600.0) - 106.86).abs() < 0.01);
    }

    #[test]
    fn it_changes_up_at_8000_and_holds_the_old_number_for_90_ms() {
        let mut gearbox = Gearbox::default();
        let step = 1.0 / 60.0;
        // First gear reaches 8,000 turns at 22.3 m/s.
        assert!(gearbox.step(22.0, 1.0, false, step));
        assert_eq!((gearbox.gear, gearbox.change), (Gear::Forward(1), None));
        assert!(gearbox.step(22.4, 1.0, false, step));
        let mut without_drive = 0;
        while gearbox.gear == Gear::Forward(1) {
            assert!(!gearbox.step(22.4, 1.0, false, step));
            without_drive += 1;
        }
        // 90 ms are six steps of a sixtieth, the last of them a part.
        assert_eq!((without_drive, gearbox.gear), (6, Gear::Forward(2)));
        // It does not change back at once: second has 5,560 turns there.
        assert!(gearbox.step(22.4, 1.0, false, step));
        assert_eq!(gearbox.change, None);
    }

    #[test]
    fn with_little_throttle_it_changes_up_early_and_full_throttle_gives_the_lower_gear() {
        let mut gearbox = Gearbox::default();
        let step = 1.0 / 60.0;
        let hold = |gearbox: &mut Gearbox, speed: f32, throttle: f32, steps: u32| {
            for _ in 0..steps {
                gearbox.step(speed, throttle, false, step);
            }
        };
        // 12 m/s steady is first gear: 4,314 turns, as the sheet of the dial has it.
        hold(&mut gearbox, 12.0, 0.1, 120);
        assert_eq!(gearbox.gear, Gear::Forward(1));
        // 21 m/s with the throttle released: second would turn 5,212, so it is third,
        // at 3,945 turns.
        hold(&mut gearbox, 21.0, 0.0, 240);
        assert_eq!(gearbox.gear, Gear::Forward(3));
        assert!((gearbox.rpm - 3945.0).abs() < 30.0, "{}", gearbox.rpm);
        // Slower, still released: second would turn 4,467, which is over 3,000: it stays.
        hold(&mut gearbox, 18.0, 0.0, 120);
        assert_eq!(gearbox.gear, Gear::Forward(3));
        // Full throttle there gives second.
        hold(&mut gearbox, 18.0, 1.0, 60);
        assert_eq!(gearbox.gear, Gear::Forward(2));
    }

    #[test]
    fn it_goes_through_all_seven_and_back_and_shows_reverse() {
        let mut gearbox = Gearbox::default();
        let step = 1.0 / 60.0;
        let drive_to = |gearbox: &mut Gearbox, from: f32, to: f32| {
            for part in 0..=600 {
                let speed = from + (to - from) * part as f32 / 600.0;
                gearbox.step(speed, 1.0, false, step);
            }
        };
        drive_to(&mut gearbox, 0.0, 86.0);
        drive_to(&mut gearbox, 86.0, 86.0);
        assert_eq!(gearbox.gear, Gear::Forward(7));
        assert!((gearbox.rpm - 7778.0).abs() < 30.0, "{}", gearbox.rpm);
        drive_to(&mut gearbox, 86.0, 0.0);
        assert_eq!(gearbox.gear, Gear::Forward(1));
        gearbox.step(0.0, 0.0, true, step);
        assert_eq!(gearbox.gear.shown(), "R");
        gearbox.step(0.0, 1.0, false, step);
        assert_eq!(gearbox.gear.shown(), "1");
    }
}
