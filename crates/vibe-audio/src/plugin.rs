//! The plugin that adds sound to an app.

use vibe_core::ecs::SystemOrder;
use vibe_core::systems::propagate_transforms;
use vibe_core::{App, Phase, Plugin};

use crate::impacts::ImpactVoices;
use crate::output::AudioOutput;
use crate::step_voices::StepVoices;
use crate::systems::{
    despawn_ended, forget_sourceless, play_voices, start_sources, start_waiting, AudioSystems,
};
use crate::volumes::AudioVolumes;

/// Adds sound to an app: the resources [`AudioOutput`] and [`AudioVolumes`], and the systems
/// that play the [`AudioSource`](crate::AudioSource) of each entity.
///
/// The systems run in the phase `Derive`, after the world transforms of the frame are
/// computed, in the group [`AudioSystems`]. The output is opened when the first source
/// appears, so an app without sound never opens the sound device. An `AudioVolumes` that the
/// app has already is kept.
///
/// The plugin reads no file. A source plays once its sound is in the asset stores
/// `Assets<Sound>` or `Assets<StreamedSound>`, or its `.vsound` file in
/// `Assets<SoundDescription>`, which the `AssetPlugin` of `vibe-engine` fills on its loading
/// threads; `DefaultPlugins` has both plugins.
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
        app.world_mut().insert_resource(ImpactVoices::default());
        app.world_mut().insert_resource(StepVoices::default());
        app.before_input(hold_inactive);
        if !app.world().contains_resource::<AudioVolumes>() {
            app.world_mut().insert_resource(AudioVolumes::default());
        }
        app.add_system_in(
            Phase::Derive,
            (
                start_sources,
                despawn_ended,
                forget_sourceless,
                crate::weather::update_weather,
                crate::weather::placed::update_placed,
                start_waiting,
                play_voices,
            )
                .chain()
                .after(propagate_transforms)
                .in_group(AudioSystems),
        );
    }

    fn name(&self) -> &'static str {
        "AudioPlugin"
    }
}

/// The mixer can run between Input and Derive. Gate existing voices at the
/// boundary, but leave resumption to Derive after requests and gains are known.
fn hold_inactive(world: &mut vibe_core::World) {
    if world.activation_changes().is_empty() {
        return;
    }
    world.resource_scope::<AudioOutput, _>(|world, mut output| {
        for &entity in world.activation_changes() {
            if world.is_active(entity) {
                output.ends.returned(entity);
                continue;
            }
            output.weather.suspend(entity);
            if let Some(voice) = output.voices.get(&entity) {
                voice.controls.hold(true);
            }
        }
        for (entity, voice) in &output.fading {
            // A despawned entity is not active either. Let its tail finish.
            if world.contains(*entity) && !world.is_active(*entity) {
                voice.controls.hold(true);
            }
        }
    });
}
