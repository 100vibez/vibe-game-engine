//! Turn the authored hinge beside the sight line from the player to the sun.
use vibe_engine::prelude::*;

pub(super) struct Hinge {
    local: Vec3,
    side: Vec3,
}

impl Hinge {
    pub(super) fn new(local: Vec3) -> Self {
        Self {
            local: local.with_y(0.0).normalize(),
            side: Vec3::X,
        }
    }

    pub(super) fn face_right(&mut self, bowl: Vec3, feet: Vec3) {
        self.side = (bowl - feet).cross(Vec3::Y).normalize_or_zero();
    }

    pub(super) fn aim(&mut self, bowl: Vec3, feet: Vec3, post: Vec3) {
        let sight = (bowl - feet).with_y(0.0);
        let Some(right) = sight.cross(Vec3::Y).try_normalize() else {
            return;
        };
        let toward_post = (post - bowl).with_y(0.0).normalize_or_zero();
        let facing = right.dot(toward_post);
        // When the post lies on the sight line, both sides clear it. Keep the
        // previous side through small sideways movements on that line.
        let flip = if facing.abs() < 0.05 {
            self.side.dot(right) < 0.0
        } else {
            facing > 0.0
        };
        self.side = if flip { -right } else { right };
    }

    /// The seat keeps the carried bearing. Walking aligns the hinge laterally. The overlook presents the outer side.
    pub(super) fn turn(&mut self, bowl: Vec3, feet: Vec3, outer: bool, seconds: f32) {
        let sight = (bowl - feet).with_y(0.0);
        let Some(right) = sight.cross(Vec3::Y).try_normalize() else {
            return;
        };
        let target = if outer || self.side.dot(right) >= 0.0 {
            right
        } else {
            -right
        };
        let angle = self.side.cross(target).y.atan2(self.side.dot(target));
        let limit = 4.0 * seconds;
        self.side = Quat::from_rotation_y(angle.clamp(-limit, limit)) * self.side;
    }

    /// Tilt in the vertical plane through the hinge, keeping its horizontal bearing.
    pub(super) fn carried_rotation(&self, sway: f32) -> Quat {
        self.rotation() * Quat::from_axis_angle(self.local.cross(Vec3::Y), sway)
    }

    pub(super) fn rotation(&self) -> Quat {
        let angle = self
            .local
            .cross(self.side)
            .y
            .atan2(self.local.dot(self.side));
        Quat::from_rotation_y(angle)
    }
}
