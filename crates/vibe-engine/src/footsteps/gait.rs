//! The cadence of a character's feet (REQ-AUDIO-025): from what the controller wrote in one
//! fixed step, the steps that the character takes in it. Nothing here depends on the frames.

/// The speed of a walk whose steps have force 1, in metres a second.
const WALK_OF_ONE: f32 = 1.4;
/// The downward speed of a landing whose steps have force 1, in metres a second.
const LANDING_OF_ONE: f32 = 3.0;
/// The least downward speed of a landing, in metres a second: a fall of about 5 cm. The
/// controller settles a character that was placed on the ground with one fixed step of
/// gravity, slower than this, which is not a landing.
const LANDING_FROM: f32 = 1.0;
/// The range of the base force of a step.
const BASE_FORCES: (f32, f32) = (0.5, 2.0);

/// One of the two feet of a character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Foot {
    /// The foot of the first step, whose force is not lowered.
    #[default]
    First,
    /// The other foot, whose force is 0.9 of the first.
    Second,
}

impl Foot {
    /// The other foot.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    /// What the force of this foot is multiplied by.
    #[must_use]
    pub fn weight(self) -> f32 {
        match self {
            Self::First => 1.0,
            Self::Second => 0.9,
        }
    }
}

/// What the controller wrote for a character in one fixed step, as the feet need it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seen {
    /// Whether it stands on ground that holds it: grounded and not sliding.
    pub on_ground: bool,
    /// The length of the horizontal part of its translation in this step, in metres.
    pub moved: f32,
    /// The speed of that translation, in metres a second.
    pub speed: f32,
    /// Its vertical speed, negative when it falls.
    pub vertical_speed: f32,
}

/// A step that the feet took in a fixed step, before its variation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Taken {
    pub landing: bool,
    pub foot: Foot,
    pub base_force: f32,
}

/// Where the feet of a character are: the distance walked since the last step, the foot of
/// the next step, and what the step before saw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gait {
    walked: f32,
    next: Foot,
    on_ground: bool,
    vertical_speed: f32,
}

impl Gait {
    /// The feet of a character that has just got its footsteps: half a stride from its first
    /// step, not on the ground, and not falling.
    pub(crate) fn new(stride: f32) -> Self {
        Self {
            walked: stride / 2.0,
            next: Foot::First,
            on_ground: false,
            vertical_speed: 0.0,
        }
    }

    /// The steps of the fixed step in which the controller saw `seen`, with a stride of
    /// `stride` metres: a landing on both feet when the character comes down after a fall,
    /// then a step each time the distance walked reaches the stride.
    pub(crate) fn advance(&mut self, seen: Seen, stride: f32) -> Vec<Taken> {
        let fell = self.vertical_speed;
        let was_on_ground = self.on_ground;
        self.on_ground = seen.on_ground;
        self.vertical_speed = seen.vertical_speed;
        let mut taken = Vec::new();
        if !seen.on_ground {
            return taken;
        }
        if !was_on_ground && fell <= -LANDING_FROM {
            let base_force = within(-fell / LANDING_OF_ONE);
            for foot in [self.next, self.next.other()] {
                taken.push(Taken {
                    landing: true,
                    foot,
                    base_force,
                });
            }
            self.walked = stride / 2.0;
        }
        self.walked += seen.moved;
        while stride > 0.0 && self.walked >= stride {
            self.walked -= stride;
            taken.push(Taken {
                landing: false,
                foot: self.next,
                base_force: within(seen.speed / WALK_OF_ONE),
            });
            self.next = self.next.other();
        }
        taken
    }
}

/// `force` kept within the range of a base force.
fn within(force: f32) -> f32 {
    force.clamp(BASE_FORCES.0, BASE_FORCES.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn walking(speed: f32) -> Seen {
        Seen {
            on_ground: true,
            moved: speed * STEP,
            speed,
            vertical_speed: 0.0,
        }
    }

    #[test]
    fn a_walk_steps_each_stride_from_half_a_stride_on_alternate_feet() {
        let mut gait = Gait::new(0.7);
        let mut steps = Vec::new();
        for step in 0_u32..600 {
            for taken in gait.advance(walking(1.4), 0.7) {
                steps.push((step, taken));
            }
        }
        assert_eq!(steps.len(), 20);
        assert!(steps.iter().all(|(_, taken)| taken.base_force == 1.0));
        let feet: Vec<Foot> = steps.iter().map(|(_, taken)| taken.foot).collect();
        assert!(feet.windows(2).all(|pair| pair[0] != pair[1]));
        // Half a stride at 1.4 m/s is 0.25 s, 15 steps of 1/60 s; one stride is 30.
        assert!(steps[0].0.abs_diff(14) <= 1, "{}", steps[0].0);
        assert!(steps[1].0.abs_diff(44) <= 1, "{}", steps[1].0);
    }

    #[test]
    fn a_landing_puts_down_the_next_foot_then_the_other() {
        let mut gait = Gait::new(0.7);
        let falling = Seen {
            on_ground: false,
            moved: 0.0,
            speed: 0.0,
            vertical_speed: -4.5,
        };
        assert!(gait.advance(falling, 0.7).is_empty());
        let landed = gait.advance(walking(0.0), 0.7);
        let feet: Vec<(bool, Foot, f32)> = (landed.iter())
            .map(|taken| (taken.landing, taken.foot, taken.base_force))
            .collect();
        assert_eq!(feet, [(true, Foot::First, 1.5), (true, Foot::Second, 1.5)]);
    }

    #[test]
    fn a_character_placed_on_the_ground_does_not_land() {
        let mut gait = Gait::new(0.7);
        let settling = Seen {
            on_ground: false,
            moved: 0.0,
            speed: 0.0,
            vertical_speed: -9.81 * STEP,
        };
        assert!(gait.advance(settling, 0.7).is_empty());
        assert!(gait.advance(walking(0.0), 0.7).is_empty());
    }
}
