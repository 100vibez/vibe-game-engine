//! The forces of the tyres of one vehicle in one step (REQ-PHYS-042, ADR-0214).
//!
//! Each tyre asks for an impulse that stops its contact from moving to the side, and one
//! along the wheel for the drive and the brake. All wheels push one body, so what one does
//! changes what the others need: the impulses are found in rounds, each wheel in its turn
//! with the speed that the others left (Catto 2006, "Fast and Simple Physics using
//! Sequential Impulses", Game Developers Conference).

use crate::rapier::dynamics::RigidBody;
use crate::rapier::parry::utils::SdpMatrix3;
use glam::Vec3;

use super::components::GripSharing;

/// The rounds of the search. Four wheels agree to a thousandth after four.
const ROUNDS: usize = 8;

/// The body of a vehicle while the impulses of its wheels are found: its speed changes
/// here, and is written to the body once at the end.
pub(super) struct Moving {
    /// The centre of mass, in the world.
    centre: Vec3,
    /// The speed of the centre of mass, in m/s.
    pub linear: Vec3,
    /// The turning, in rad/s.
    pub angular: Vec3,
    /// One over the mass, for each axis of the world: zero for an axis that is locked.
    inverse_mass: Vec3,
    /// The inverse of the inertia, in the world.
    inverse_inertia: SdpMatrix3<f32>,
}

impl Moving {
    /// The body as it is now.
    pub fn of(body: &RigidBody) -> Self {
        let mass = body.mass_properties();
        Self {
            centre: body.center_of_mass(),
            linear: body.linvel(),
            angular: body.angvel(),
            inverse_mass: mass.effective_inv_mass,
            inverse_inertia: mass.effective_world_inv_inertia,
        }
    }

    /// How fast a point of the body moves, in the world.
    pub fn speed_at(&self, point: Vec3) -> Vec3 {
        self.linear + self.angular.cross(point - self.centre)
    }

    /// Pushes the body with an impulse at a point of the world.
    pub fn push(&mut self, impulse: Vec3, point: Vec3) {
        self.linear += impulse * self.inverse_mass;
        self.angular += self.inverse_inertia * (point - self.centre).cross(impulse);
    }

    /// How much of a pull that acts on its mass moves it along each axis of the world: one,
    /// or zero for an axis that is locked.
    pub fn freedom(&self, mass: f32) -> Vec3 {
        self.inverse_mass * mass
    }

    /// The mass that a push along `direction` at `point` has to move: the impulse for a
    /// change of speed of one at that point.
    fn mass_along(&self, direction: Vec3, point: Vec3) -> f32 {
        let arm = (point - self.centre).cross(direction);
        let give =
            direction.dot(direction * self.inverse_mass) + arm.dot(self.inverse_inertia * arm);
        if give > 0.0 {
            1.0 / give
        } else {
            0.0
        }
    }
}

/// The contact of one tyre with the ground in this step, and the impulses found for it.
pub(super) struct Patch {
    /// Where the tyre touches the ground, in the world.
    pub point: Vec3,
    /// The normal of the ground, out of it.
    pub normal: Vec3,
    /// Where the wheel points, along the ground.
    pub forward: Vec3,
    /// The right of the wheel, along the ground.
    pub side: Vec3,
    /// How fast the ground moves at the point.
    pub ground_speed: Vec3,
    /// The approach to the ground, in m/s, at which the wheel reaches the end of its bump
    /// in this step.
    pub fastest_approach: f32,
    /// What part of its load the wheel has on this ground: one, and less on ground that
    /// fades before the steepest and on the ground under such.
    pub weight: f32,
    /// The impulse of the spring and the damper that the wheel does not give in this step
    /// because this ground carries only a part of its load.
    pub eased: f32,
    /// The most impulse of the tyre in any direction along the ground: its grip.
    pub grip: f32,
    /// The most impulse of the tyre to its side. Less than the grip at a small slip angle.
    pub side_grip: f32,
    /// The impulse of the drive along the wheel.
    pub drive: f32,
    /// The most impulse of the brake.
    pub brake: f32,
    /// Found: the impulse of the end of the bump, along the normal.
    pub stop: f32,
    /// Found: the impulse that the brake asks for, before the grip limits it.
    pub braked: f32,
    /// Found: the impulse of the tyre along the wheel.
    pub along: f32,
    /// Found: the impulse of the tyre to the side of the wheel.
    pub across: f32,
}

impl Patch {
    /// How fast the body moves over the ground at the contact.
    pub fn slide(&self, body: &Moving) -> Vec3 {
        body.speed_at(self.point) - self.ground_speed
    }

    /// Stops the wheel at the end of its bump, without a bounce: the body comes no nearer
    /// to the ground in this step than the wheel has travel left.
    ///
    /// On ground that carries only a part of the load of the wheel the stop gives that
    /// part of what it would give on ground that carries all of it, where the spring had
    /// taken `eased` more of the approach before it. It gives way as a soft constraint
    /// does, the more the less the ground carries, and gives nothing on ground that
    /// carries nothing: so the stop fades as the spring does (Catto 2011, "Soft
    /// Constraints", Game Developers Conference).
    fn stop_at_bump(&mut self, body: &mut Moving) {
        let approach = -self.slide(body).dot(self.normal);
        let mass = body.mass_along(self.normal, self.point);
        let wanted = (approach - self.fastest_approach) * mass;
        let more = if self.weight < 1.0 {
            let give = (1.0 - self.weight) / self.weight;
            (wanted - self.eased - give * self.stop) / (1.0 + give)
        } else {
            wanted
        };
        let stop = (self.stop + more).max(0.0);
        body.push(self.normal * (stop - self.stop), self.point);
        self.stop = stop;
    }

    /// The impulses of the tyre: against its motion to the side, and along the wheel for
    /// the drive and the brake, both within the grip.
    fn hold(&mut self, body: &mut Moving, sharing: GripSharing) {
        let slide = self.slide(body);
        let side_mass = body.mass_along(self.side, self.point);
        let across = self.across - slide.dot(self.side) * side_mass;
        let across = across.clamp(-self.side_grip, self.side_grip);
        let forward_mass = body.mass_along(self.forward, self.point);
        let braked = self.braked - slide.dot(self.forward) * forward_mass;
        self.braked = braked.clamp(-self.brake, self.brake);
        let asked = self.drive + self.braked;
        let (along, across) = shared(sharing, (asked, across), self.grip, self.drive != 0.0);
        let change = self.forward * (along - self.along) + self.side * (across - self.across);
        body.push(change, self.point);
        self.along = along;
        self.across = across;
    }

    /// The whole impulse of the tyre on the body in this step, without that of the spring.
    pub fn impulse(&self) -> Vec3 {
        self.normal * self.stop + self.forward * self.along + self.side * self.across
    }
}

/// The impulses along and across a tyre that its grip allows, of those asked for.
fn shared(
    sharing: GripSharing,
    (along, across): (f32, f32),
    grip: f32,
    drives: bool,
) -> (f32, f32) {
    match sharing {
        GripSharing::InProportion => {
            let asked = (along * along + across * across).sqrt();
            if asked <= grip {
                return (along, across);
            }
            let part = grip / asked;
            (along * part, across * part)
        }
        GripSharing::SideFirst { margin } => {
            let across = across.clamp(-grip, grip);
            let left = (grip * grip - across * across).max(0.0).sqrt();
            let left = if drives { left * margin } else { left };
            (along.clamp(-left, left), across)
        }
    }
}

/// Finds the impulses of all tyres of one vehicle, and gives the body the speed that they
/// leave it.
pub(super) fn solve(body: &mut Moving, patches: &mut [Patch], sharing: GripSharing) {
    for _ in 0..ROUNDS {
        for patch in patches.iter_mut() {
            patch.stop_at_bump(body);
            patch.hold(body, sharing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tyre_gives_all_that_is_asked_within_its_grip() {
        let both = shared(GripSharing::InProportion, (3.0, -4.0), 5.0, true);
        assert_eq!(both, (3.0, -4.0));
        let first = GripSharing::SideFirst { margin: 0.94 };
        assert_eq!(shared(first, (1.0, -4.0), 5.0, false), (1.0, -4.0));
    }

    #[test]
    fn in_proportion_both_give_way_by_the_same_part() {
        let (along, across) = shared(GripSharing::InProportion, (6.0, -8.0), 5.0, true);
        assert!((along - 3.0).abs() < 1.0e-6 && (across + 4.0).abs() < 1.0e-6);
    }

    #[test]
    fn side_first_leaves_the_drive_what_turning_does_not_use() {
        let first = GripSharing::SideFirst { margin: 0.5 };
        // Turning takes 4 of 5; 3 are left, and the drive gets half of them.
        assert_eq!(shared(first, (9.0, 4.0), 5.0, true), (1.5, 4.0));
        // A brake gets all that is left.
        assert_eq!(shared(first, (-9.0, 4.0), 5.0, false), (-3.0, 4.0));
        // Turning never gets more than the grip, and then nothing is left.
        assert_eq!(shared(first, (9.0, -7.0), 5.0, true), (0.0, -5.0));
    }
}
