//! The world position of the light is independent of the player's view.
use glam::Vec3;

/// Height above the player's feet or the base of a pedestal.
pub const LIGHT_HEIGHT: f32 = 1.5;

/// Optical measurements of the pierced lid: angle (degrees), radius (mm),
/// relative surface brightness and fraction of the travel between the light sockets.
const SUN_CURVE: [(f32, f32, f32, f32); 6] = [
    (0.0, 0.25, 0.50, 0.0),
    (8.0, 0.5, 0.50, 0.0),
    (20.0, 3.0, 0.60, 0.08),
    (40.0, 13.0, 0.85, 0.50),
    (60.0, 25.0, 1.0, 1.0),
    (110.0, 25.0, 1.0, 1.0),
];

/// Visible diameter in metres, relative radiance and vertical socket interpolation.
pub struct Sun {
    pub diameter: f32,
    pub brightness: f32,
    pub height: f32,
}

const TRANSFER_SECONDS: f32 = 0.35;
const DEFAULT_REACH: f32 = 0.42;

#[derive(Clone, Debug)]
struct Transfer {
    from: Vec3,
    elapsed: f32,
    choose_heading: bool,
}

fn eased(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// The pierced bowl starts closed, resting at the waking place.
#[derive(Clone, Debug)]
pub struct Bowl {
    on_pedestal: bool,
    position: Vec3,
    transfer: Option<Transfer>,
    travel: f32,
    first_open: bool,
    duration: f32,
    checkpoint: Vec3,
    reach: f32,
    desired_reach: f32,
    last_feet: Vec3,
    facing: Vec3,
    open: bool,
    aperture: f32,
}

impl Bowl {
    /// The checkpoint is a floor position from the scene.
    pub fn new(checkpoint: Vec3) -> Self {
        Self {
            on_pedestal: true,
            position: checkpoint + Vec3::Y * LIGHT_HEIGHT,
            checkpoint,
            reach: DEFAULT_REACH,
            desired_reach: DEFAULT_REACH,
            last_feet: checkpoint,
            facing: Vec3::NEG_Z,
            transfer: None,
            travel: 0.0,
            first_open: true,
            duration: 1.75,
            open: false,
            aperture: 0.0,
        }
    }

    /// Take the bowl without moving its light sideways at the instant of pickup.
    pub fn take(&mut self, feet: Vec3) {
        self.on_pedestal = false;
        self.transfer = Some(Transfer {
            from: self.position,
            elapsed: 0.0,
            choose_heading: true,
        });
        self.last_feet = feet;
        self.reach = DEFAULT_REACH;
        self.desired_reach = DEFAULT_REACH;
    }

    /// Move to the pedestal over a short arc and remember the landing.
    pub fn place(&mut self, base: Vec3) {
        self.checkpoint = base;
        self.on_pedestal = true;
        self.transfer = Some(Transfer {
            from: self.position,
            elapsed: 0.0,
            choose_heading: false,
        });
    }

    /// A pickup establishes a body heading. Only walking can turn it afterwards.
    pub fn follow(&mut self, feet: Vec3, forward: Vec3, seconds: f32) {
        let seconds = seconds.max(0.0);
        let target = forward.with_y(0.0).try_normalize().unwrap_or(self.facing);
        if self.transfer.as_ref().is_some_and(|t| t.choose_heading) {
            self.facing = target;
            self.transfer.as_mut().expect("pickup arc").choose_heading = false;
        }
        // Contact correction while standing still must not turn a head movement into a step.
        let displacement = (feet - self.last_feet).with_y(0.0);
        if !self.on_pedestal && displacement.length_squared() > (0.05 * seconds).powi(2) {
            let angle = self.facing.cross(target).y.atan2(self.facing.dot(target));
            self.facing = glam::Quat::from_rotation_y(angle.clamp(-4.0 * seconds, 4.0 * seconds))
                * self.facing;
        }
        self.last_feet = feet;
        self.reach += (self.desired_reach - self.reach).clamp(-1.6 * seconds, 1.6 * seconds);
        let base = if self.on_pedestal {
            self.checkpoint
        } else {
            feet + self.facing * self.reach + self.facing.cross(Vec3::Y) * 0.20
        };
        let destination = base + Vec3::Y * LIGHT_HEIGHT;
        let Some(arc) = self.transfer.as_mut() else {
            self.position = destination;
            return;
        };
        arc.elapsed = (arc.elapsed + seconds).min(TRANSFER_SECONDS);
        let t = arc.elapsed / TRANSFER_SECONDS;
        let progress = eased(t);
        self.position =
            arc.from.lerp(destination, progress) + Vec3::Y * (0.24 * progress * (1.0 - progress));
        if t >= 1.0 {
            self.transfer = None;
        }
    }

    /// Change the desired horizontal reach. The next updates ease toward it.
    pub fn reach(&mut self, metres: f32) {
        if !self.on_pedestal {
            self.desired_reach = (self.desired_reach + metres).clamp(0.35, 1.0);
        }
    }

    /// Return the bowl to its last pedestal and give the caller the checkpoint.
    pub fn recover(&mut self) -> Vec3 {
        let first = self.first_open;
        *self = Self::new(self.checkpoint);
        self.first_open = first;
        self.checkpoint
    }

    /// Toggle the lid. Shadow retention responds immediately to this intent.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.duration = if self.open && self.first_open {
            1.75
        } else {
            0.50
        };
        self.first_open = false;
    }

    /// Advance through the clasp, opening and final two-degree hinge settle.
    pub fn animate(&mut self, seconds: f32) {
        let step = seconds.max(0.0) / self.duration;
        self.travel = (self.travel + if self.open { step } else { -step }).clamp(0.0, 1.0);
        let t = ((self.travel - 0.10) / 0.90).clamp(0.0, 1.0);
        self.aperture = if t < 0.88 {
            eased(t / 0.88)
        } else {
            1.0 - (2.0 / 110.0) * (std::f32::consts::PI * (t - 0.88) / 0.12).sin().powi(2)
        };
    }

    /// Optical measurements at a given fraction of the full hinge angle.
    pub fn optics(aperture: f32) -> Sun {
        let angle = aperture.clamp(0.0, 1.0) * 110.0;
        let upper = SUN_CURVE
            .partition_point(|row| row.0 < angle)
            .clamp(1, SUN_CURVE.len() - 1);
        let (a, r, v, h) = SUN_CURVE[upper - 1];
        let (b, s, w, k) = SUN_CURVE[upper];
        let t = (angle - a) / (b - a);
        Sun {
            diameter: (r + (s - r) * t) * 0.002,
            brightness: v + (w - v) * t,
            height: h + (k - h) * t,
        }
    }

    /// Optical measurements at the current hinge angle.
    pub fn sun(&self) -> Sun {
        Self::optics(self.aperture)
    }

    /// Fraction of full lid travel for visuals and light output.
    pub fn aperture(&self) -> f32 {
        self.aperture
    }
    /// Whether the lid was opened.
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Whether the bowl rests on a pedestal.
    pub fn resting(&self) -> bool {
        self.on_pedestal
    }
    /// Whether the bowl is travelling between its grip and pedestal.
    pub fn in_transfer(&self) -> bool {
        self.transfer.is_some()
    }
    /// Centre of the light in world space.
    pub fn position(&self) -> Vec3 {
        self.position
    }
}
