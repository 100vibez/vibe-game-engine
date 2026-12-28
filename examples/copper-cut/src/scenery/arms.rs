//! The arms of the driver: the shoulder stays, the wrist goes with the steering wheel, and
//! the elbow follows from the lengths of the two bones.

use vibe_engine::prelude::*;

/// One arm at rest, with the steering wheel that its hand is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arm {
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    /// The middle of the steering wheel, and its axis, which points at the driver.
    pub hub: Vec3,
    pub axis: Vec3,
}

impl Arm {
    /// The upper arm and the forearm when the steering wheel is turned by `turn` radians,
    /// positive to the left. The origin of the first is the shoulder, of the second the
    /// elbow.
    #[must_use]
    pub fn turned(&self, turn: f32) -> [Transform; 2] {
        let (upper, fore) = (self.elbow - self.shoulder, self.wrist - self.elbow);
        let spin = Quat::from_axis_angle(self.axis.normalize_or(Vec3::NEG_Z), turn);
        let wrist = self.hub + spin * (self.wrist - self.hub);
        // The triangle of the shoulder, the elbow and the wrist. An arm is never quite straight.
        let (long, short) = (upper.length(), fore.length());
        let to = wrist - self.shoulder;
        let far = to.length().min((long + short) * 0.999);
        let along = to.normalize_or(Vec3::Z);
        let foot = (far * far + long * long - short * short) / (2.0 * far);
        let height = (long * long - foot * foot).max(0.0).sqrt();
        // The elbow keeps the side that it has at rest.
        let was = (self.wrist - self.shoulder).normalize_or(Vec3::Z);
        let side = Quat::from_rotation_arc(was, along) * upper.reject_from_normalized(was);
        let side = side.reject_from_normalized(along).normalize_or(Vec3::NEG_Y);
        let elbow = self.shoulder + along * foot + side * height;
        let turned = |from: Vec3, to: Vec3| {
            Quat::from_rotation_arc(from.normalize_or(Vec3::Z), to.normalize_or(Vec3::Z))
        };
        [
            Transform::from_position(self.shoulder)
                .with_rotation(turned(upper, elbow - self.shoulder)),
            Transform::from_position(elbow).with_rotation(turned(fore, wrist - elbow)),
        ]
    }
}
