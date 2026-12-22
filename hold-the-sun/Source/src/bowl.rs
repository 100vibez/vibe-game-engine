//! The world position of the light is independent of the player's view.
use glam::Vec3;

/// Height above the player's feet or the base of a pedestal.
pub const LIGHT_HEIGHT: f32 = 1.5;

/// The pierced bowl starts closed, resting at the waking place.
#[derive(Clone, Debug)]
pub struct Bowl {
    on_pedestal: bool,
    position: Vec3,
    offset: Vec3,
    checkpoint: Vec3,
    reach: f32,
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
            reach: 0.6,
            last_feet: checkpoint,
            facing: Vec3::NEG_Z,
            offset: Vec3::ZERO,
            open: false,
            aperture: 0.0,
        }
    }

    /// Take the bowl without moving its light sideways at the instant of pickup.
    pub fn take(&mut self, feet: Vec3) {
        self.on_pedestal = false;
        self.offset = (self.position - feet).with_y(0.0);
        self.last_feet = feet;
        self.facing = self.offset.try_normalize().unwrap_or(Vec3::NEG_Z);
        self.reach = self.offset.length().clamp(0.35, 1.0);
    }

    /// Rest on a pedestal and remember where a fall returns the player.
    pub fn place(&mut self, base: Vec3) {
        self.checkpoint = base;
        self.position = base + Vec3::Y * LIGHT_HEIGHT;
        self.on_pedestal = true;
    }

    /// Walking updates the desired bearing. A head turn at rest leaves the last bearing alone.
    /// Offset changes, including an overlong pickup, converge at a bounded speed.
    pub fn follow(&mut self, feet: Vec3, forward: Vec3, seconds: f32) {
        if self.on_pedestal {
            return;
        }
        let seconds = seconds.max(0.0);
        if (feet - self.last_feet).with_y(0.0).length_squared() > 1e-10 {
            let target = forward.with_y(0.0).try_normalize().unwrap_or(self.facing);
            let angle = self.facing.cross(target).y.atan2(self.facing.dot(target));
            self.facing = glam::Quat::from_rotation_y(angle.clamp(-4.0 * seconds, 4.0 * seconds))
                * self.facing;
        }
        let radius = self.offset.length();
        self.offset =
            self.facing * (radius + (self.reach - radius).clamp(-1.6 * seconds, 1.6 * seconds));
        self.position = feet + self.offset + Vec3::Y * LIGHT_HEIGHT;
        self.last_feet = feet;
    }

    /// Change the desired horizontal reach. The next updates ease toward it.
    pub fn reach(&mut self, metres: f32) {
        if !self.on_pedestal {
            self.reach = (self.reach + metres).clamp(0.35, 1.0);
        }
    }

    /// Return the bowl to its last pedestal and give the caller the checkpoint.
    pub fn recover(&mut self) -> Vec3 {
        *self = Self::new(self.checkpoint);
        self.checkpoint
    }

    /// Toggle the lid. Shadow retention responds immediately to this intent.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Advance the hinge and sun growth together through a quarter-second opening.
    pub fn animate(&mut self, seconds: f32) {
        let travel = seconds.max(0.0) * 4.0;
        self.aperture = (self.aperture + if self.open { travel } else { -travel }).clamp(0.0, 1.0);
    }

    /// Diameter of the sun from a 1 mm ember to the open 5 cm sphere.
    pub fn diameter(&self) -> f32 {
        0.001 + 0.049 * self.aperture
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
    /// Centre of the light in world space.
    pub fn position(&self) -> Vec3 {
        self.position
    }
}
