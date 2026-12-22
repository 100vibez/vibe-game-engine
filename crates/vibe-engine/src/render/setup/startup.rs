//! Startup may wait for a drawable target. Once it fails the loop finishes this frame.
use std::sync::{Arc, OnceLock};
use vibe_core::{ecs::World, EndRequest};

/// Carries the diagnostic out of the game loop, past destruction of the window and world.
#[derive(Clone, Default)]
pub(crate) struct GraphicsFailure(pub(crate) Arc<OnceLock<String>>);
vibe_core::resource!(GraphicsFailure);

#[derive(Default)]
pub(super) enum Startup {
    #[default]
    Waiting,
    Ready,
    Failed,
}

impl Startup {
    pub(super) fn ready(
        &mut self,
        world: &mut World,
        start: impl FnOnce(&mut World) -> Result<bool, String>,
    ) -> bool {
        match self {
            Self::Ready => return true,
            Self::Failed => return false,
            Self::Waiting => {}
        }
        match start(world) {
            Ok(true) => *self = Self::Ready,
            Ok(false) => {}
            Err(reason) => {
                log::error!("Failed to initialize renderer: {reason}");
                let failure = world.resource::<GraphicsFailure>();
                let _ = failure.0.set(reason);
                world.resource_mut::<EndRequest>().ask();
                *self = Self::Failed;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::App;

    #[test]
    fn req_core_032_no_adapter_ends_once() {
        let mut app = App::new();
        app.insert_resource(GraphicsFailure::default());
        let mut startup = Startup::default();
        assert!(!startup.ready(app.world_mut(), |_| Err("no adapter".into())));
        assert!(app.end_asked());
        assert_eq!(
            app.world()
                .resource::<GraphicsFailure>()
                .0
                .get()
                .expect("failure"),
            "no adapter"
        );
        assert!(!startup.ready(app.world_mut(), |_| panic!("retried a final failure")));
    }

    #[test]
    fn req_core_032_waits_for_a_target_then_starts_once() {
        let mut app = App::new();
        let mut startup = Startup::default();
        assert!(!startup.ready(app.world_mut(), |_| Ok(false)));
        assert!(!app.end_asked());
        assert!(!startup.ready(app.world_mut(), |_| Ok(true)));
        assert!(startup.ready(app.world_mut(), |_| panic!("started twice")));
    }

    #[test]
    fn req_core_032_headless_updates_keep_running() {
        let mut app = App::new();
        super::super::setup_renderer(&mut app);
        for _ in 0..3 {
            app.update();
            assert!(!app.end_asked());
            assert!(app.world().resource::<GraphicsFailure>().0.get().is_none());
        }
    }
}
