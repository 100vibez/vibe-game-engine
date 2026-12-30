//! What a wheel does that stands on several grounds at once (REQ-PHYS-042, criterion 19).

use super::components::WheelState;

/// What the grounds of one wheel gave it so far, as they are gone through.
#[derive(Clone, Copy, Default)]
pub(super) struct Sum {
    /// The largest force with which one of them carries the wheel, in N.
    largest: f32,
    /// What the tyre uses of its grip on all of them, and the grip that it has there.
    used: f32,
    grip: f32,
}

impl Sum {
    /// Adds a ground to the state of the wheel: its forces to those of the grounds before.
    /// The rest of the state is that of the one ground that carries the wheel with the
    /// largest force, spring, damper and stop together: which ground it is, where it is
    /// touched, the travel, the slip and the speed there. `used` and `grip` are what the
    /// tyre uses of its grip on this ground, and all that it has there.
    pub fn add(&mut self, state: &mut WheelState, ground: WheelState, (used, grip): (f32, f32)) {
        let before = *state;
        if before.ground.is_none() || ground.load > self.largest {
            self.largest = ground.load;
            *state = ground;
        }
        state.load = before.load + ground.load;
        state.forward_force = before.forward_force + ground.forward_force;
        state.side_force = before.side_force + ground.side_force;
        self.used += used;
        self.grip += grip;
        state.grip_used = if self.grip > 0.0 {
            self.used / self.grip
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SurfaceKind;
    use vibe_core::World;

    /// The state of a wheel after grounds with these loads, in N, uses of the grip and
    /// grips, the kind of each being its place in the list.
    fn after(grounds: &[(f32, f32, f32)]) -> WheelState {
        let mut world = World::new();
        let mut state = WheelState::default();
        let mut sum = Sum::default();
        for (kind, &(load, used, grip)) in grounds.iter().enumerate() {
            let ground = WheelState {
                ground: Some(world.spawn(())),
                surface: SurfaceKind(kind as u8),
                travel: load / 10_000.0,
                load,
                forward_force: used,
                ..WheelState::default()
            };
            sum.add(&mut state, ground, (used, grip));
        }
        state
    }

    #[test]
    fn req_phys_042_the_ground_with_the_largest_force_is_named_among_three() {
        // The second gives the most by itself, and less than the first and the third
        // together, wherever it is in the list.
        for (loads, named) in [
            ([300.0, 500.0, 400.0], 1),
            ([500.0, 300.0, 400.0], 0),
            ([300.0, 400.0, 500.0], 2),
        ] {
            let state = after(&loads.map(|load| (load, 0.0, 1.0)));
            assert_eq!(state.surface, SurfaceKind(named), "{loads:?}");
            assert!((state.travel - 0.05).abs() < 1.0e-6, "{loads:?}");
            assert!((state.load - 1200.0).abs() < 1.0e-3, "{loads:?}");
        }
    }

    #[test]
    fn req_phys_042_a_ground_that_vanishes_takes_its_grip_along() {
        // On the road the tyre uses a tenth of its grip and on the bank all of it. With a
        // bank that carries next to nothing the wheel uses a tenth; where both grounds have
        // grip, what it uses on the two of what it has on the two.
        let next_to_nothing = after(&[(0.001, 0.001, 0.001), (466.0, 72.0, 720.0)]);
        assert!((next_to_nothing.grip_used - 0.1).abs() < 1.0e-4);
        let both = after(&[(400.0, 400.0, 700.0), (466.0, 68.0, 700.0)]);
        assert!((both.grip_used - 468.0 / 1400.0).abs() < 1.0e-4);
        assert!((both.forward_force - 468.0).abs() < 1.0e-3);
        let none = after(&[(466.0, 0.0, 0.0)]);
        assert!(none.grip_used.abs() < f32::EPSILON);
    }
}
