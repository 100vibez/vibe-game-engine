//! Test proposed steps against the union of both landings and the walkable shadow.
use super::{Play, Transform, Vec3};

pub(super) struct Banks {
    floors: Vec<Transform>,
    near: Transform,
    far: Transform,
}

impl Banks {
    pub(super) fn new(near: Transform, far: Transform, floors: Vec<Transform>) -> Self {
        Self { floors, near, far }
    }
    pub(super) fn near_lip(&self) -> f32 {
        self.near.position.z - self.near.scale.z * 0.5
    }
    pub(super) fn far_lip(&self) -> f32 {
        self.far.position.z + self.far.scale.z * 0.5
    }
    fn safe(&self, point: Vec3, play: &Play) -> bool {
        let lip = self.near_lip();
        let far = self.far_lip();
        let on_floor = self.floors.iter().any(|floor| {
            let offset = (point - floor.position).abs();
            offset.x <= floor.scale.x * 0.5 + 0.001 && offset.z <= floor.scale.z * 0.5 + 0.001
        });
        if on_floor || play.supports(point) {
            return true;
        }
        if point.z >= lip || point.z <= far || play.shadow.surfaces().next().is_none() {
            return false;
        }
        // At a landing the capsule can straddle two surfaces or go round the
        // physical post. Follow its supported sole up to the join. Keep the
        // centre on the polygon at every exposed edge away from the join.
        let seam = (lip - point.z).min(point.z - far);
        if seam > 0.8 {
            return false;
        }
        if seam < 0.22 && point.x.abs() <= self.near.scale.x * 0.5 {
            return true;
        }
        let overlap = 0.24 * (1.0 - (seam - 0.22) / 0.58);
        [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .iter()
            .any(|dir| play.supports(point + *dir * overlap))
    }
    pub(super) fn velocity(&self, play: &Play, feet: Vec3, velocity: Vec3, dt: f32) -> Vec3 {
        if velocity == Vec3::ZERO || feet.y < -0.10 || play.shadow.is_patch() {
            return velocity;
        }
        // Physics can take multiple fixed steps before the next game update. Look far
        // enough ahead to stop on the supported side, including at a slant.
        let step = velocity * dt.max(1.0 / 30.0);
        if self.safe(feet + step, play) {
            return velocity;
        }
        for slide in [
            Vec3::new(velocity.x, 0.0, 0.0),
            Vec3::new(0.0, 0.0, velocity.z),
        ] {
            if slide != Vec3::ZERO && self.safe(feet + slide * dt.max(1.0 / 30.0), play) {
                return slide;
            }
        }
        Vec3::ZERO
    }
}
