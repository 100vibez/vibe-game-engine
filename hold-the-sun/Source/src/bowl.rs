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
            offset: Vec3::ZERO,
            open: false,
            aperture: 0.0,
        }
    }

    /// Take the bowl without moving its light sideways at the instant of pickup.
    pub fn take(&mut self, feet: Vec3) {
        self.on_pedestal = false;
        self.offset = (self.position - feet).with_y(0.0);
        self.follow(feet);
    }

    /// Rest on a pedestal and remember where a fall returns the player.
    pub fn place(&mut self, base: Vec3) {
        self.checkpoint = base;
        self.position = base + Vec3::Y * LIGHT_HEIGHT;
        self.on_pedestal = true;
    }

    /// Translation of the body carries the bowl. Camera rotation never enters this calculation.
    pub fn follow(&mut self, feet: Vec3) {
        if !self.on_pedestal {
            self.position = feet + self.offset + Vec3::Y * LIGHT_HEIGHT;
        }
    }

    /// A deliberate reach changes the horizontal offset, leaving the height fixed.
    pub fn reach(&mut self, displacement: Vec3, feet: Vec3) {
        if !self.on_pedestal {
            self.offset = (self.offset + displacement.with_y(0.0)).clamp_length_max(1.0);
            self.follow(feet);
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

    /// Diameter of the sun from a 4 mm ember to the open 5 cm sphere.
    pub fn diameter(&self) -> f32 {
        0.004 + 0.046 * self.aperture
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
