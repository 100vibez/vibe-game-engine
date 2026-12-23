//! Fade the player's view before moving the body back to the checkpoint.
use vibe_engine::{prelude::*, renderer::CameraExposure};

#[derive(Default)]
pub(super) struct Fall {
    elapsed: Option<f32>,
    exposure: f32,
}
impl Fall {
    pub(super) fn advance(
        &mut self,
        world: &mut World,
        camera: Entity,
        falling: bool,
        dt: f32,
    ) -> bool {
        let Some(mut eye) = world.get_mut::<CameraExposure>(camera) else {
            return falling;
        };
        if self.elapsed.is_none() && falling {
            self.elapsed = Some(0.0);
            self.exposure = eye.ev100;
        }
        let Some(previous) = self.elapsed else {
            return false;
        };
        let elapsed = previous + dt;
        let reset = previous < 0.25 && elapsed >= 0.25;
        let t = if elapsed < 0.25 {
            elapsed / 0.25
        } else {
            1.0 - (elapsed - 0.25) / 0.45
        };
        let t = t.clamp(0.0, 1.0);
        eye.ev100 = self.exposure + 24.0 * t * t * (3.0 - 2.0 * t);
        self.elapsed = (elapsed < 0.70).then_some(elapsed);
        reset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_the_body_only_at_black_and_restore_the_authored_exposure() {
        let mut world = World::new();
        let camera = world.spawn(CameraExposure::new(0.25));
        let mut fade = Fall::default();
        for _ in 0..14 {
            assert!(!fade.advance(&mut world, camera, true, 1.0 / 60.0));
        }
        assert!(fade.advance(&mut world, camera, true, 1.0 / 60.0));
        assert!(world.get::<CameraExposure>(camera).expect("camera").ev100 > 24.0);
        for _ in 0..30 {
            assert!(!fade.advance(&mut world, camera, false, 1.0 / 60.0));
        }
        assert_eq!(
            world.get::<CameraExposure>(camera).expect("camera").ev100,
            0.25
        );
    }
}
