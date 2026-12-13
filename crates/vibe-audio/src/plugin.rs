//! The plugin that adds sound to an app.

use vibe_core::ecs::SystemOrder;
use vibe_core::systems::propagate_transforms;
use vibe_core::{App, Phase, Plugin};

use crate::output::AudioOutput;
use crate::systems::{play_voices, start_sources};
use crate::volumes::AudioVolumes;

/// Adds sound to an app: the resources [`AudioOutput`] and [`AudioVolumes`], and the systems
/// that play the [`AudioSource`](crate::AudioSource) of each entity.
///
/// The systems run in the phase `Derive`, after the world transforms of the frame are
/// computed. The output is opened when the first source appears, so an app without sound
/// never opens the sound device. An `AudioVolumes` that the app has already is kept.
///
/// ```
/// use vibe_audio::AudioPlugin;
/// use vibe_core::App;
///
/// let mut app = App::new();
/// app.add_plugin(AudioPlugin);
/// ```
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<AudioOutput>() {
            return;
        }
        app.world_mut().insert_resource(AudioOutput::default());
        if !app.world().contains_resource::<AudioVolumes>() {
            app.world_mut().insert_resource(AudioVolumes::default());
        }
        app.add_system_in(
            Phase::Derive,
            (start_sources, play_voices)
                .chain()
                .after(propagate_transforms),
        );
    }

    fn name(&self) -> &'static str {
        "AudioPlugin"
    }
}
