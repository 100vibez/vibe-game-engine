//! Where the lens of the camera is focused from frame to frame (REQ-RND-099).

use vibe_core::ecs::Entity;
use vibe_renderer::LensSettings;

/// What the lens of the camera of a frame asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExtractedLens {
    pub camera: Entity,
    pub settings: LensSettings,
    /// The entity that it is focused on, if it is on one.
    pub on: Option<Entity>,
    /// How far that entity is along the view. `None` when it is gone or behind the camera.
    pub distance: Option<f32>,
    pub pull_seconds: f32,
}

/// What the renderer counts from frame to frame.
#[derive(Debug, Default)]
pub(super) struct OverTime {
    pub elapsed_seconds: f64,
    pub focus: FocusPull,
}

/// The focus, which takes its time to go to another thing.
#[derive(Debug, Default)]
pub(super) struct FocusPull(Option<Pull>);

/// The distances are 1 / distance: the blur grows with that, so the pull looks even.
#[derive(Clone, Copy, Debug)]
struct Pull {
    camera: Entity,
    on: Option<Entity>,
    from: f32,
    now: f32,
    seconds: f32,
    lost: bool,
}

impl FocusPull {
    /// The settings of `lens` with the focus of this frame, `seconds` after the last one.
    /// `None` forgets the focus.
    pub fn follow(&mut self, lens: Option<&ExtractedLens>, seconds: f32) -> Option<LensSettings> {
        let Some(lens) = lens else {
            self.0 = None;
            return None;
        };
        let own = lens.settings.focus_distance;
        let goal = match lens.on {
            Some(_) => lens.distance,
            None => Some(own),
        };
        let place = |distance: f32| distance.max(1e-3).recip();
        let kept = self.0.take().filter(|pull| pull.camera == lens.camera);
        // Another camera is a cut: its focus is there at once.
        let mut pull = kept.unwrap_or_else(|| Pull {
            camera: lens.camera,
            on: lens.on,
            from: place(goal.unwrap_or(own)),
            now: place(goal.unwrap_or(own)),
            seconds: f32::INFINITY,
            lost: false,
        });
        if pull.on != lens.on || (pull.lost && goal.is_some()) {
            pull = Pull {
                on: lens.on,
                from: pull.now,
                seconds: 0.0,
                ..pull
            };
        }
        pull.lost = goal.is_none();
        pull.seconds += seconds;
        if let Some(goal) = goal {
            pull.now = pull.at(place(goal), lens.pull_seconds);
        }
        self.0 = Some(pull);
        Some(LensSettings {
            focus_distance: pull.now.recip(),
            ..lens.settings
        })
    }
}

impl Pull {
    /// Where the focus is on its way to `goal`, which may move meanwhile.
    fn at(&self, goal: f32, pull_seconds: f32) -> f32 {
        if self.seconds < pull_seconds {
            let part = self.seconds / pull_seconds;
            let part = part * part * (3.0 - 2.0 * part);
            return self.from + (goal - self.from) * part;
        }
        goal
    }
}

impl super::RenderState {
    /// The light of the last frame, when it was seen through a lens: the passes after the lens
    /// work on a picture of their own.
    pub(in crate::render) fn picture_of_lens(&self) -> Option<std::sync::Arc<wgpu::TextureView>> {
        let shared = &self.graph_pipeline.frame_resources;
        let frame = shared.lock().expect("graph frame resources lock poisoned");
        let outputs = frame.outputs.borrow();
        outputs.lens.clone()
    }
}

#[cfg(test)]
mod tests;
